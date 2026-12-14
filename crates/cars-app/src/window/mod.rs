// SPDX-License-Identifier: GPL-3.0-only
// Derived from ChairPlay (io/github/numberonebot/chairplay/media/VideoWindow.kt, io/github/numberonebot/chairplay/media/WindowLoop.kt, io/github/numberonebot/chairplay/media/WindowInput.kt).

#![allow(dead_code)]

pub mod demo;
pub mod input;
pub mod renderer;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use cars_media::{ScreenKind, VideoFrame, VideoOutput};
use crossbeam_channel::Sender;
use parking_lot::Mutex;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Fullscreen, Window, WindowId};

use input::{InputEvent, PointerSource, PointerTracker, WheelAccumulator};
use renderer::Renderer;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowConfig {
    pub title: String,
    /// The window's opening size in logical pixels, and the placeholder's shape before any picture.
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            title: "cars".to_owned(),
            width: 800,
            height: 480,
            fullscreen: false,
        }
    }
}

#[derive(Debug)]
enum UserEvent {
    Wake(ScreenKind),
    Title(String),
    Close,
}

/// One window's picture as any thread sees it.
struct Picture {
    latest: Mutex<Option<VideoFrame>>,
    clear: AtomicBool,
    wake_pending: AtomicBool,
    /// False once the window is gone: pictures for it are dropped.
    open: AtomicBool,
}

impl Picture {
    fn new() -> Self {
        Self {
            latest: Mutex::new(None),
            clear: AtomicBool::new(false),
            wake_pending: AtomicBool::new(false),
            open: AtomicBool::new(true),
        }
    }
}

struct Shared {
    main: Picture,
    cluster: Option<Picture>,
    proxy: Mutex<EventLoopProxy<UserEvent>>,
}

impl Shared {
    fn send(&self, event: UserEvent) {
        let _ = self.proxy.lock().send_event(event);
    }

    fn picture(&self, screen: ScreenKind) -> Option<&Picture> {
        match screen {
            ScreenKind::Main => Some(&self.main),
            ScreenKind::Cluster => self.cluster.as_ref(),
        }
        .filter(|picture| picture.open.load(Ordering::Acquire))
    }

    fn wake(&self, screen: ScreenKind) {
        if let Some(picture) = self.picture(screen)
            && !picture.wake_pending.swap(true, Ordering::AcqRel)
        {
            self.send(UserEvent::Wake(screen));
        }
    }

    fn present(&self, screen: ScreenKind, frame: VideoFrame) {
        if let Some(picture) = self.picture(screen) {
            *picture.latest.lock() = Some(frame);
            self.wake(screen);
        }
    }

    fn clear(&self, screen: ScreenKind) {
        if let Some(picture) = self.picture(screen) {
            picture.latest.lock().take();
            picture.clear.store(true, Ordering::Release);
            self.wake(screen);
        }
    }
}

/// The windows as any thread sees them. Frames replace each other until the event loop draws: the newest
/// wins and nothing queues, so latency stays one frame.
#[derive(Clone)]
pub struct WindowOutput {
    shared: Arc<Shared>,
}

impl WindowOutput {
    /// The main window's title.
    pub fn set_title(&self, title: impl Into<String>) {
        self.shared.send(UserEvent::Title(title.into()));
    }

    /// Closes the windows; the event loop then returns.
    pub fn close(&self) {
        self.shared.send(UserEvent::Close);
    }

    /// Drops the main window's picture, back to the placeholder until the next frame.
    pub fn clear_picture(&self) {
        self.shared.clear(ScreenKind::Main);
    }

    /// Whether the cluster has a window that is still open.
    pub fn cluster_open(&self) -> bool {
        self.shared.picture(ScreenKind::Cluster).is_some()
    }
}

impl VideoOutput for WindowOutput {
    fn present(&self, screen: ScreenKind, frame: VideoFrame) {
        self.shared.present(screen, frame);
    }

    fn active(&self, screen: ScreenKind, active: bool) {
        if !active {
            self.shared.clear(screen);
        }
    }
}

/// Loads the system fonts on a thread of their own. On macOS the first window's title bar otherwise loads them on the
/// main thread, which can take seconds; started early, the loading overlaps the rest of start-up.
pub fn preload_fonts() {
    #[cfg(target_os = "macos")]
    if let Err(error) = std::thread::Builder::new()
        .name("fonts".to_owned())
        .spawn(macos_fonts::load_system_font)
    {
        tracing::debug!("the fonts are not preloaded: {error}");
    }
}

#[cfg(target_os = "macos")]
mod macos_fonts {
    use std::ffi::c_void;

    const UI_FONT_SYSTEM: u32 = 2;

    #[link(name = "CoreText", kind = "framework")]
    unsafe extern "C" {
        fn CTFontCreateUIFontForLanguage(ui_type: u32, size: f64, language: *const c_void) -> *const c_void;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(object: *const c_void);
    }

    pub(super) fn load_system_font() {
        unsafe {
            let font = CTFontCreateUIFontForLanguage(UI_FONT_SYSTEM, 0.0, std::ptr::null());
            if !font.is_null() {
                CFRelease(font);
            }
        }
    }
}

/// Builds the event loop on this thread, which must be the main one. Returns the window's output for the
/// Builds the event loop on this thread, which must be the main one. Returns the window's output for the
/// session's threads and the loop itself, to run on this thread; it returns once the window has closed.
pub fn run_window(
    config: WindowConfig,
    events_tx: Sender<InputEvent>,
) -> anyhow::Result<(WindowOutput, impl FnOnce() -> anyhow::Result<()>)> {
    run_windows(config, None, events_tx)
}

/// [run_window] with a second window for the instrument cluster's picture when `cluster` is given. The cluster
/// window takes no pointer input, and closing it leaves the main window and the loop running.
pub fn run_windows(
    main: WindowConfig,
    cluster: Option<WindowConfig>,
    events_tx: Sender<InputEvent>,
) -> anyhow::Result<(WindowOutput, impl FnOnce() -> anyhow::Result<()>)> {
    let event_loop = EventLoop::<UserEvent>::with_user_event().build()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let shared = Arc::new(Shared {
        main: Picture::new(),
        cluster: cluster.as_ref().map(|_| Picture::new()),
        proxy: Mutex::new(event_loop.create_proxy()),
    });
    let output = WindowOutput { shared: shared.clone() };
    let run = move || {
        let mut app = App::new(main, cluster, events_tx, shared);
        event_loop.run_app(&mut app)?;
        match app.error.take() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    };
    Ok((output, run))
}

struct Surface {
    config: WindowConfig,
    window: Arc<Window>,
    renderer: Renderer,
    upload_failed: bool,
}

impl Surface {
    fn open(event_loop: &ActiveEventLoop, config: WindowConfig, below: Option<&Window>) -> anyhow::Result<Self> {
        let monitor = event_loop
            .primary_monitor()
            .or_else(|| event_loop.available_monitors().next())
            .map(|monitor| {
                let size = monitor.size().to_logical::<f64>(monitor.scale_factor());
                (size.width, size.height)
            });
        let mut attributes = Window::default_attributes()
            .with_title(config.title.clone())
            .with_inner_size(fit_window((config.width, config.height), monitor))
            .with_min_inner_size(LogicalSize::new(160, 96))
            .with_resizable(true)
            .with_fullscreen(config.fullscreen.then_some(Fullscreen::Borderless(None)));
        if let Some(above) = below
            && let Ok(position) = above.outer_position()
        {
            let height = above.outer_size().height;
            let y = position.y.saturating_add(i32::try_from(height).unwrap_or(i32::MAX));
            attributes = attributes.with_position(PhysicalPosition::new(position.x, y));
        }
        let window = Arc::new(event_loop.create_window(attributes)?);
        let renderer = Renderer::new(window.clone())?;
        window.request_redraw();
        Ok(Self {
            config,
            window,
            renderer,
            upload_failed: false,
        })
    }

    fn redraw(&mut self, picture: &Picture) {
        picture.wake_pending.store(false, Ordering::Release);
        if picture.clear.swap(false, Ordering::AcqRel) {
            self.renderer.clear_picture();
        }
        let fresh = picture.latest.lock().take();
        if let Some(frame) = fresh {
            match self.renderer.upload(&frame) {
                Ok(()) => self.upload_failed = false,
                Err(error) => {
                    if !self.upload_failed {
                        tracing::warn!("{} dropped a frame: {error:#}", self.config.title);
                    }
                    self.upload_failed = true;
                }
            }
        }
        self.renderer.render((self.config.width, self.config.height));
    }

    fn toggle_fullscreen(&self) {
        let next = match self.window.fullscreen() {
            Some(_) => None,
            None => Some(Fullscreen::Borderless(None)),
        };
        self.window.set_fullscreen(next);
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.renderer.resize(width, height);
        self.window.request_redraw();
    }

    fn surface_and_picture(&self) -> ((u32, u32), (u32, u32)) {
        let picture = self
            .renderer
            .picture_size()
            .unwrap_or((self.config.width, self.config.height));
        (self.renderer.surface_size(), picture)
    }
}

struct App {
    main_config: Option<WindowConfig>,
    cluster_config: Option<WindowConfig>,
    events: Sender<InputEvent>,
    shared: Arc<Shared>,
    main: Option<Surface>,
    cluster: Option<Surface>,
    pointers: PointerTracker,
    wheel: WheelAccumulator,
    cursor: Option<PhysicalPosition<f64>>,
    error: Option<anyhow::Error>,
}

impl App {
    fn new(main: WindowConfig, cluster: Option<WindowConfig>, events: Sender<InputEvent>, shared: Arc<Shared>) -> Self {
        Self {
            main_config: Some(main),
            cluster_config: cluster,
            events,
            shared,
            main: None,
            cluster: None,
            pointers: PointerTracker::default(),
            wheel: WheelAccumulator::default(),
            cursor: None,
            error: None,
        }
    }

    fn emit(&self, event: InputEvent) {
        let _ = self.events.send(event);
    }

    fn open(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        if let Some(config) = self.main_config.take() {
            self.main = Some(Surface::open(event_loop, config, None)?);
        }
        if let Some(config) = self.cluster_config.take() {
            let below = self.main.as_ref().map(|main| main.window.as_ref());
            match Surface::open(event_loop, config, below) {
                Ok(surface) => self.cluster = Some(surface),
                Err(error) => {
                    tracing::warn!("the cluster window did not open: {error:#}");
                    self.close_cluster();
                }
            }
        }
        Ok(())
    }

    fn close_cluster(&mut self) {
        self.cluster = None;
        if let Some(picture) = &self.shared.cluster
            && picture.open.swap(false, Ordering::AcqRel)
        {
            picture.latest.lock().take();
            self.emit(InputEvent::ClusterClosed);
        }
    }

    fn screen_of(&self, id: WindowId) -> Option<ScreenKind> {
        if self.main.as_ref().is_some_and(|main| main.window.id() == id) {
            Some(ScreenKind::Main)
        } else if self.cluster.as_ref().is_some_and(|cluster| cluster.window.id() == id) {
            Some(ScreenKind::Cluster)
        } else {
            None
        }
    }

    fn surface(&mut self, screen: ScreenKind) -> Option<&mut Surface> {
        match screen {
            ScreenKind::Main => self.main.as_mut(),
            ScreenKind::Cluster => self.cluster.as_mut(),
        }
    }

    fn redraw(&mut self, screen: ScreenKind) {
        let shared = self.shared.clone();
        let picture = match screen {
            ScreenKind::Main => Some(&shared.main),
            ScreenKind::Cluster => shared.cluster.as_ref(),
        };
        if let (Some(surface), Some(picture)) = (self.surface(screen), picture) {
            surface.redraw(picture);
        }
    }

    fn pointer(&mut self, source: PointerSource, phase: TouchPhase, position: PhysicalPosition<f64>) {
        let Some((surface, picture)) = self.main.as_ref().map(Surface::surface_and_picture) else {
            return;
        };
        let at = (position.x, position.y);
        let contact = match phase {
            TouchPhase::Started => self.pointers.press(source, at, surface, picture),
            TouchPhase::Moved => self.pointers.moved(source, at, surface, picture),
            TouchPhase::Ended | TouchPhase::Cancelled => self.pointers.release(source),
        };
        if let Some(contact) = contact {
            self.emit(InputEvent::Pointer(contact));
        }
    }

    fn main_window_event(&mut self, event_loop: &ActiveEventLoop, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                self.emit(InputEvent::CloseRequested);
                event_loop.exit();
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = Some(position);
                if self.pointers.is_held(PointerSource::Mouse) {
                    self.pointer(PointerSource::Mouse, TouchPhase::Moved, position);
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => match (state, self.cursor) {
                (ElementState::Pressed, Some(position)) => {
                    self.pointer(PointerSource::Mouse, TouchPhase::Started, position);
                }
                (ElementState::Pressed, None) => {}
                (ElementState::Released, position) => {
                    self.pointer(PointerSource::Mouse, TouchPhase::Ended, position.unwrap_or_default());
                }
            },
            WindowEvent::Touch(touch) => {
                self.pointer(PointerSource::Touch(touch.id), touch.phase, touch.location);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let steps = match delta {
                    MouseScrollDelta::LineDelta(_, y) => self.wheel.lines(f64::from(y)),
                    MouseScrollDelta::PixelDelta(position) => self.wheel.pixels(position.y),
                };
                if let Some(steps) = steps {
                    self.emit(InputEvent::Wheel { steps });
                }
            }
            _ => {}
        }
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.main.is_some() {
            return;
        }
        if let Err(error) = self.open(event_loop) {
            self.error = Some(error);
            event_loop.exit();
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Wake(screen) => match self.surface(screen) {
                Some(surface) => surface.window.request_redraw(),
                None => {
                    if let Some(picture) = self.shared.picture(screen) {
                        picture.wake_pending.store(false, Ordering::Release);
                    }
                }
            },
            UserEvent::Title(title) => {
                if let Some(main) = &self.main {
                    main.window.set_title(&title);
                }
            }
            UserEvent::Close => event_loop.exit(),
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(screen) = self.screen_of(id) else {
            return;
        };
        match event {
            WindowEvent::CloseRequested if screen == ScreenKind::Cluster => self.close_cluster(),
            WindowEvent::RedrawRequested => self.redraw(screen),
            WindowEvent::Resized(size) => {
                if let Some(surface) = self.surface(screen) {
                    surface.resize(size.width, size.height);
                }
            }
            WindowEvent::Focused(focused) => self.emit(InputEvent::Focus(focused)),
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } => {
                let pressed = event.state == ElementState::Pressed;
                if event.logical_key == Key::Named(NamedKey::F11) {
                    if pressed
                        && !event.repeat
                        && let Some(surface) = self.surface(screen)
                    {
                        surface.toggle_fullscreen();
                    }
                    return;
                }
                self.emit(InputEvent::Key {
                    key: event.logical_key,
                    pressed,
                    repeat: event.repeat,
                });
            }
            event if screen == ScreenKind::Main => self.main_window_event(event_loop, event),
            _ => {}
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.cluster = None;
        self.main = None;
    }
}

const MONITOR_SHARE: f64 = 0.9;

/// The picture's size, shrunk to keep its aspect ratio when it would not fit on the monitor beside the menu bar,
/// title bar and dock.
fn fit_window(picture: (u32, u32), monitor: Option<(f64, f64)>) -> LogicalSize<f64> {
    let (width, height) = (f64::from(picture.0.max(1)), f64::from(picture.1.max(1)));
    let scale = monitor
        .filter(|(bound_width, bound_height)| *bound_width > 0.0 && *bound_height > 0.0)
        .map_or(1.0, |(bound_width, bound_height)| {
            (bound_width * MONITOR_SHARE / width)
                .min(bound_height * MONITOR_SHARE / height)
                .min(1.0)
        });
    LogicalSize::new((width * scale).round(), (height * scale).round())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_fits_the_monitor_at_the_pictures_aspect_ratio() {
        assert_eq!(
            fit_window((1280, 720), Some((1728.0, 1117.0))),
            LogicalSize::new(1280.0, 720.0)
        );
        assert_eq!(fit_window((1280, 720), None), LogicalSize::new(1280.0, 720.0));
        let tall = fit_window((720, 1920), Some((1728.0, 1117.0)));
        assert_eq!(tall.height, (1117.0_f64 * 0.9).round());
        assert!((tall.width / tall.height - 720.0 / 1920.0).abs() < 0.001, "{tall:?}");
        let wide = fit_window((3840, 720), Some((1728.0, 1117.0)));
        assert_eq!(wide.width, (1728.0_f64 * 0.9).round());
        assert_eq!(fit_window((800, 480), Some((0.0, 0.0))), LogicalSize::new(800.0, 480.0));
    }
}
