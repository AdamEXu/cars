// SPDX-License-Identifier: GPL-3.0-only
// Derived from ChairPlay (io/github/numberonebot/chairplay/media/VideoWindow.kt, io/github/numberonebot/chairplay/media/WindowLoop.kt, io/github/numberonebot/chairplay/media/WindowInput.kt).

#![allow(dead_code)]

pub mod demo;
pub mod input;
pub mod renderer;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::time::Duration;

use cars_media::{ScreenKind, VideoFrame, VideoOutput};
use cars_session::data::bus::PhoneDataBus;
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

use crate::hud::window::HudWindow;

const HUD_TICK: Duration = Duration::from_secs(1);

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

enum UserEvent {
    Wake,
    Title(String),
    Close,
    OpenHud(Arc<PhoneDataBus>),
    RefreshHud,
}

struct Shared {
    latest: Mutex<Option<VideoFrame>>,
    clear: AtomicBool,
    wake_pending: AtomicBool,
    hud_pending: AtomicBool,
    proxy: Mutex<EventLoopProxy<UserEvent>>,
}

impl Shared {
    fn send(&self, event: UserEvent) {
        let _ = self.proxy.lock().send_event(event);
    }

    fn wake(&self) {
        if !self.wake_pending.swap(true, Ordering::AcqRel) {
            self.send(UserEvent::Wake);
        }
    }

    fn refresh_hud(&self) -> bool {
        if self.hud_pending.swap(true, Ordering::AcqRel) {
            return true;
        }
        let sent = self.proxy.lock().send_event(UserEvent::RefreshHud).is_ok();
        if !sent {
            self.hud_pending.store(false, Ordering::Release);
        }
        sent
    }
}

/// The window as any thread sees it. Frames replace each other until the event loop draws: the newest
/// wins and nothing queues, so latency stays one frame.
#[derive(Clone)]
pub struct WindowOutput {
    shared: Arc<Shared>,
}

impl WindowOutput {
    pub fn set_title(&self, title: impl Into<String>) {
        self.shared.send(UserEvent::Title(title.into()));
    }

    /// Closes the window; the event loop then returns.
    pub fn close(&self) {
        self.shared.send(UserEvent::Close);
    }

    /// Opens the HUD beside the main window, drawn from `bus` at each change and every second, as the next
    /// maneuver ages.
    pub fn show_hud(&self, bus: Arc<PhoneDataBus>) {
        let shared = Arc::downgrade(&self.shared);
        let _ = bus.add_listener(move |_| {
            if let Some(shared) = shared.upgrade() {
                shared.refresh_hud();
            }
        });
        self.shared.send(UserEvent::OpenHud(bus));
        let shared: Weak<Shared> = Arc::downgrade(&self.shared);
        let ticker = std::thread::Builder::new().name("hud-tick".to_owned()).spawn(move || {
            loop {
                std::thread::sleep(HUD_TICK);
                if !shared.upgrade().is_some_and(|shared| shared.refresh_hud()) {
                    return;
                }
            }
        });
        if let Err(error) = ticker {
            tracing::warn!("the HUD only redraws when the phone's data changes: {error}");
        }
    }

    /// Drops the picture shown, back to the placeholder until the next frame.
    pub fn clear_picture(&self) {
        self.shared.latest.lock().take();
        self.shared.clear.store(true, Ordering::Release);
        self.shared.wake();
    }
}

impl VideoOutput for WindowOutput {
    fn present(&self, screen: ScreenKind, frame: VideoFrame) {
        if screen != ScreenKind::Main {
            return;
        }
        *self.shared.latest.lock() = Some(frame);
        self.shared.wake();
    }

    fn active(&self, screen: ScreenKind, active: bool) {
        if screen == ScreenKind::Main && !active {
            self.clear_picture();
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
/// session's threads and the loop itself, to run on this thread; it returns once the window has closed.
pub fn run_window(
    config: WindowConfig,
    events_tx: Sender<InputEvent>,
) -> anyhow::Result<(WindowOutput, impl FnOnce() -> anyhow::Result<()>)> {
    let event_loop = EventLoop::<UserEvent>::with_user_event().build()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let shared = Arc::new(Shared {
        latest: Mutex::new(None),
        clear: AtomicBool::new(false),
        wake_pending: AtomicBool::new(false),
        hud_pending: AtomicBool::new(false),
        proxy: Mutex::new(event_loop.create_proxy()),
    });
    let output = WindowOutput { shared: shared.clone() };
    let run = move || {
        let mut app = App::new(config, events_tx, shared);
        event_loop.run_app(&mut app)?;
        match app.error.take() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    };
    Ok((output, run))
}

struct App {
    config: WindowConfig,
    events: Sender<InputEvent>,
    shared: Arc<Shared>,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    pointers: PointerTracker,
    wheel: WheelAccumulator,
    cursor: Option<PhysicalPosition<f64>>,
    upload_failed: bool,
    hud: Option<HudWindow>,
    hud_bus: Option<Arc<PhoneDataBus>>,
    error: Option<anyhow::Error>,
}

impl App {
    fn new(config: WindowConfig, events: Sender<InputEvent>, shared: Arc<Shared>) -> Self {
        Self {
            config,
            events,
            shared,
            window: None,
            renderer: None,
            pointers: PointerTracker::default(),
            wheel: WheelAccumulator::default(),
            cursor: None,
            upload_failed: false,
            hud: None,
            hud_bus: None,
            error: None,
        }
    }

    fn emit(&self, event: InputEvent) {
        let _ = self.events.send(event);
    }

    fn open(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        let monitor = event_loop
            .primary_monitor()
            .or_else(|| event_loop.available_monitors().next())
            .map(|monitor| {
                let size = monitor.size().to_logical::<f64>(monitor.scale_factor());
                (size.width, size.height)
            });
        let attributes = Window::default_attributes()
            .with_title(self.config.title.clone())
            .with_inner_size(fit_window((self.config.width, self.config.height), monitor))
            .with_min_inner_size(LogicalSize::new(160, 96))
            .with_resizable(true)
            .with_fullscreen(self.config.fullscreen.then_some(Fullscreen::Borderless(None)));
        let window = Arc::new(event_loop.create_window(attributes)?);
        self.renderer = Some(Renderer::new(window.clone())?);
        window.request_redraw();
        self.window = Some(window);
        Ok(())
    }

    fn open_hud(&mut self, event_loop: &ActiveEventLoop) {
        if self.hud.is_some() || self.window.is_none() {
            return;
        }
        let Some(bus) = self.hud_bus.take() else {
            return;
        };
        match HudWindow::open(event_loop, bus) {
            Ok(hud) => self.hud = Some(hud),
            Err(error) => tracing::warn!("the HUD did not open: {error:#}"),
        }
    }

    fn surface_and_picture(&self) -> Option<((u32, u32), (u32, u32))> {
        let renderer = self.renderer.as_ref()?;
        let picture = renderer
            .picture_size()
            .unwrap_or((self.config.width, self.config.height));
        Some((renderer.surface_size(), picture))
    }

    fn redraw(&mut self) {
        self.shared.wake_pending.store(false, Ordering::Release);
        let Some(renderer) = self.renderer.as_mut() else {
            return;
        };
        if self.shared.clear.swap(false, Ordering::AcqRel) {
            renderer.clear_picture();
        }
        let fresh = self.shared.latest.lock().take();
        if let Some(frame) = fresh {
            match renderer.upload(&frame) {
                Ok(()) => self.upload_failed = false,
                Err(error) => {
                    if !self.upload_failed {
                        tracing::warn!("window dropped a frame: {error:#}");
                    }
                    self.upload_failed = true;
                }
            }
        }
        renderer.render((self.config.width, self.config.height));
    }

    fn toggle_fullscreen(&self) {
        if let Some(window) = &self.window {
            let next = match window.fullscreen() {
                Some(_) => None,
                None => Some(Fullscreen::Borderless(None)),
            };
            window.set_fullscreen(next);
        }
    }

    fn pointer(&mut self, source: PointerSource, phase: TouchPhase, position: PhysicalPosition<f64>) {
        let Some((surface, picture)) = self.surface_and_picture() else {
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
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        if let Err(error) = self.open(event_loop) {
            self.error = Some(error);
            event_loop.exit();
            return;
        }
        self.open_hud(event_loop);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Wake => match &self.window {
                Some(window) => window.request_redraw(),
                None => self.shared.wake_pending.store(false, Ordering::Release),
            },
            UserEvent::Title(title) => {
                if let Some(window) = &self.window {
                    window.set_title(&title);
                }
            }
            UserEvent::Close => event_loop.exit(),
            UserEvent::OpenHud(bus) => {
                self.hud_bus = Some(bus);
                self.open_hud(event_loop);
            }
            UserEvent::RefreshHud => {
                self.shared.hud_pending.store(false, Ordering::Release);
                if let Some(hud) = self.hud.as_mut() {
                    hud.refresh();
                }
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if let Some(hud) = self.hud.as_mut()
            && hud.id() == id
        {
            if !hud.window_event(&event) {
                self.hud = None;
            }
            return;
        }
        match event {
            WindowEvent::CloseRequested => {
                self.emit(InputEvent::CloseRequested);
                event_loop.exit();
            }
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::Resized(size) => {
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.resize(size.width, size.height);
                }
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::Focused(focused) => self.emit(InputEvent::Focus(focused)),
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
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } => {
                let pressed = event.state == ElementState::Pressed;
                if event.logical_key == Key::Named(NamedKey::F11) {
                    if pressed && !event.repeat {
                        self.toggle_fullscreen();
                    }
                    return;
                }
                self.emit(InputEvent::Key {
                    key: event.logical_key,
                    pressed,
                    repeat: event.repeat,
                });
            }
            _ => {}
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.hud = None;
        self.renderer = None;
        self.window = None;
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
