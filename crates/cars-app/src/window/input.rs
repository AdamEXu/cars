// SPDX-License-Identifier: GPL-3.0-only
// Derived from ChairPlay (io/github/numberonebot/chairplay/media/WindowInput.kt, io/github/numberonebot/chairplay/input/TouchMapper.kt).

use std::collections::HashMap;
use std::time::{Duration, Instant};

use winit::keyboard::Key;

const PIXELS_PER_WHEEL_STEP: f64 = 40.0;
const SCROLL_LINE_SHARE: f64 = 0.1;
const SCROLL_SLOP_SHARE: f64 = 0.04;
pub const SCROLL_IDLE: Duration = Duration::from_millis(120);

#[derive(Clone, Debug, PartialEq)]
pub enum InputEvent {
    Pointer(PointerContact),
    Key { key: Key, pressed: bool, repeat: bool },
    Wheel { steps: i32 },
    Focus(bool),
    CloseRequested,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PointerSource {
    Mouse,
    Touch(u64),
    Scroll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerPhase {
    Down,
    Move,
    Up,
}

/// One sample of a contact, at a 0..1 point of the picture (x right, y down).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerContact {
    pub source: PointerSource,
    pub phase: PointerPhase,
    pub x: f64,
    pub y: f64,
}

/// Where the picture lies in the surface, in surface pixels from the top left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PictureRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// The part of the surface the picture is fitted into: all of it but a band of `top` pixels across its top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContentArea {
    pub top: u32,
    pub size: (u32, u32),
}

impl ContentArea {
    pub fn in_band(&self, position: (f64, f64)) -> bool {
        position.1 < f64::from(self.top)
    }

    /// A surface pixel position in the area's own coordinates.
    pub fn local(&self, position: (f64, f64)) -> (f64, f64) {
        (position.0, position.1 - f64::from(self.top))
    }
}

pub fn content_area(surface: (u32, u32), top: u32) -> ContentArea {
    let top = top.min(surface.1);
    ContentArea {
        top,
        size: (surface.0, surface.1 - top),
    }
}

/// Fits a `picture` sized picture inside a `surface` sized area at its own aspect ratio, centred. The
/// renderer and the pointer mapping share it, so the integer rounding of both agrees.
pub fn letterbox(surface: (u32, u32), picture: (u32, u32)) -> Option<PictureRect> {
    let (fw, fh) = surface;
    let (pw, ph) = picture;
    if fw == 0 || fh == 0 || pw == 0 || ph == 0 {
        return None;
    }
    let scale = (f64::from(fw) / f64::from(pw)).min(f64::from(fh) / f64::from(ph));
    let width = (f64::from(pw) * scale) as u32;
    let height = (f64::from(ph) * scale) as u32;
    if width == 0 || height == 0 {
        return None;
    }
    Some(PictureRect {
        x: fw.saturating_sub(width) / 2,
        y: fh.saturating_sub(height) / 2,
        width,
        height,
    })
}

/// Maps a surface pixel position to a 0..1 point of the letterboxed picture. Outside the picture it is
/// `None`, or the nearest point on its edge when `clamp`.
pub fn map_pointer(position: (f64, f64), surface: (u32, u32), picture: (u32, u32), clamp: bool) -> Option<(f64, f64)> {
    let rect = letterbox(surface, picture)?;
    let x = (position.0 - f64::from(rect.x)) / f64::from(rect.width);
    let y = (position.1 - f64::from(rect.y)) / f64::from(rect.height);
    let inside = (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y);
    if !inside && !clamp {
        return None;
    }
    Some((x.clamp(0.0, 1.0), y.clamp(0.0, 1.0)))
}

/// Turns raw presses, moves and releases into contacts: a press on the picture starts one, moves while
/// held follow it (held at the picture's edge once outside), and the release lifts it where it last was.
/// Presses on the bars, and everything until their release, produce nothing.
#[derive(Debug, Default)]
pub struct PointerTracker {
    held: HashMap<PointerSource, (f64, f64)>,
}

impl PointerTracker {
    pub fn press(
        &mut self,
        source: PointerSource,
        position: (f64, f64),
        surface: (u32, u32),
        picture: (u32, u32),
    ) -> Option<PointerContact> {
        self.held.remove(&source);
        let (x, y) = map_pointer(position, surface, picture, false)?;
        self.held.insert(source, (x, y));
        Some(PointerContact {
            source,
            phase: PointerPhase::Down,
            x,
            y,
        })
    }

    pub fn moved(
        &mut self,
        source: PointerSource,
        position: (f64, f64),
        surface: (u32, u32),
        picture: (u32, u32),
    ) -> Option<PointerContact> {
        let last = self.held.get_mut(&source)?;
        let (x, y) = map_pointer(position, surface, picture, true)?;
        if *last == (x, y) {
            return None;
        }
        *last = (x, y);
        Some(PointerContact {
            source,
            phase: PointerPhase::Move,
            x,
            y,
        })
    }

    pub fn release(&mut self, source: PointerSource) -> Option<PointerContact> {
        let (x, y) = self.held.remove(&source)?;
        Some(PointerContact {
            source,
            phase: PointerPhase::Up,
            x,
            y,
        })
    }

    pub fn is_held(&self, source: PointerSource) -> bool {
        self.held.contains_key(&source)
    }

    pub fn any_held(&self) -> bool {
        !self.held.is_empty()
    }
}

/// Collects wheel deltas into whole steps, positive away from the user, keeping the remainder.
#[derive(Debug, Default)]
pub struct WheelAccumulator {
    pending: f64,
}

impl WheelAccumulator {
    pub fn lines(&mut self, lines: f64) -> Option<i32> {
        self.add(lines)
    }

    pub fn pixels(&mut self, pixels: f64) -> Option<i32> {
        self.add(pixels / PIXELS_PER_WHEEL_STEP)
    }

    fn add(&mut self, steps: f64) -> Option<i32> {
        if !steps.is_finite() {
            return None;
        }
        self.pending += steps;
        let whole = self.pending.trunc();
        if whole == 0.0 {
            return None;
        }
        self.pending -= whole;
        Some(whole.clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32)
    }
}

/// A wheel or trackpad scroll as the window reports it: lines from a notched wheel, surface pixels from a
/// trackpad or a precise wheel. Positive moves the content right and down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScrollDelta {
    Lines(f64, f64),
    Pixels(f64, f64),
}

/// Scrolls the picture as a finger would: a drag that presses where the pointer is once the scroll has gone
/// past a tap's reach, follows every delta, and lifts after `SCROLL_IDLE` without one or at the picture's edge.
/// A line moves a tenth of the picture's height, about a row of a CarPlay list.
#[derive(Debug, Default)]
pub struct ScrollDrag {
    invert: bool,
    drag: Option<Drag>,
}

#[derive(Debug)]
struct Drag {
    start: (f64, f64),
    at: (f64, f64),
    pressed: bool,
    last: Instant,
}

impl ScrollDrag {
    pub fn new(invert: bool) -> Self {
        ScrollDrag { invert, drag: None }
    }

    pub fn scroll(
        &mut self,
        delta: ScrollDelta,
        cursor: (f64, f64),
        surface: (u32, u32),
        picture: (u32, u32),
        now: Instant,
    ) -> Vec<PointerContact> {
        let Some(rect) = letterbox(surface, picture) else {
            return Vec::new();
        };
        let (width, height) = (f64::from(picture.0), f64::from(picture.1));
        let (dx, dy) = match delta {
            ScrollDelta::Lines(x, y) => (x * SCROLL_LINE_SHARE * height / width, y * SCROLL_LINE_SHARE),
            ScrollDelta::Pixels(x, y) => (x / f64::from(rect.width), y / f64::from(rect.height)),
        };
        if !dx.is_finite() || !dy.is_finite() {
            return Vec::new();
        }
        let sign = if self.invert { -1.0 } else { 1.0 };
        let mut drag = match self.drag.take() {
            Some(drag) => drag,
            None => {
                let Some(start) = map_pointer(cursor, surface, picture, false) else {
                    return Vec::new();
                };
                Drag {
                    start,
                    at: start,
                    pressed: false,
                    last: now,
                }
            }
        };
        drag.last = now;
        let target = (drag.at.0 + sign * dx, drag.at.1 + sign * dy);
        let inside = (0.0..=1.0).contains(&target.0) && (0.0..=1.0).contains(&target.1);
        let reached = (target.0.clamp(0.0, 1.0), target.1.clamp(0.0, 1.0));
        let mut contacts = Vec::new();
        if !drag.pressed {
            let reach = ((reached.0 - drag.start.0) * width).hypot((reached.1 - drag.start.1) * height);
            if reach < SCROLL_SLOP_SHARE * height {
                if inside {
                    drag.at = target;
                    self.drag = Some(drag);
                }
                return contacts;
            }
            drag.pressed = true;
            contacts.push(scroll_contact(PointerPhase::Down, drag.start));
        }
        drag.at = reached;
        contacts.push(scroll_contact(PointerPhase::Move, reached));
        if inside {
            self.drag = Some(drag);
        } else {
            contacts.push(scroll_contact(PointerPhase::Up, reached));
        }
        contacts
    }

    /// Lifts the drag once the scrolling has paused for `SCROLL_IDLE`.
    pub fn expire(&mut self, now: Instant) -> Option<PointerContact> {
        if self.deadline().is_some_and(|deadline| now >= deadline) {
            self.cancel()
        } else {
            None
        }
    }

    pub fn cancel(&mut self) -> Option<PointerContact> {
        let drag = self.drag.take()?;
        drag.pressed.then(|| scroll_contact(PointerPhase::Up, drag.at))
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.drag.as_ref().map(|drag| drag.last + SCROLL_IDLE)
    }
}

fn scroll_contact(phase: PointerPhase, (x, y): (f64, f64)) -> PointerContact {
    PointerContact {
        source: PointerSource::Scroll,
        phase,
        x,
        y,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOUSE: PointerSource = PointerSource::Mouse;

    #[test]
    fn letterbox_fills_matching_aspect() {
        assert_eq!(
            letterbox((1600, 900), (800, 450)),
            Some(PictureRect {
                x: 0,
                y: 0,
                width: 1600,
                height: 900
            })
        );
    }

    #[test]
    fn letterbox_bars_left_and_right_for_a_wide_window() {
        assert_eq!(
            letterbox((1000, 480), (800, 480)),
            Some(PictureRect {
                x: 100,
                y: 0,
                width: 800,
                height: 480
            })
        );
    }

    #[test]
    fn letterbox_bars_top_and_bottom_for_a_tall_window() {
        assert_eq!(
            letterbox((800, 800), (800, 480)),
            Some(PictureRect {
                x: 0,
                y: 160,
                width: 800,
                height: 480
            })
        );
    }

    #[test]
    fn letterbox_rounds_down_and_centres_with_integer_offsets() {
        assert_eq!(
            letterbox((1001, 333), (320, 240)),
            Some(PictureRect {
                x: 278,
                y: 0,
                width: 444,
                height: 333
            })
        );
    }

    #[test]
    fn letterbox_of_nothing_is_none() {
        assert_eq!(letterbox((0, 600), (800, 480)), None);
        assert_eq!(letterbox((800, 600), (0, 480)), None);
        assert_eq!(letterbox((1, 1), (10_000, 10)), None);
    }

    #[test]
    fn map_pointer_corners_and_centre_of_letterboxed_picture() {
        let surface = (1000, 480);
        let picture = (800, 480);
        assert_eq!(map_pointer((100.0, 0.0), surface, picture, false), Some((0.0, 0.0)));
        assert_eq!(map_pointer((900.0, 480.0), surface, picture, false), Some((1.0, 1.0)));
        assert_eq!(map_pointer((500.0, 240.0), surface, picture, false), Some((0.5, 0.5)));
        assert_eq!(map_pointer((300.0, 120.0), surface, picture, false), Some((0.25, 0.25)));
    }

    #[test]
    fn map_pointer_ignores_the_bars() {
        let surface = (1000, 480);
        let picture = (800, 480);
        assert_eq!(map_pointer((99.0, 240.0), surface, picture, false), None);
        assert_eq!(map_pointer((901.0, 240.0), surface, picture, false), None);
        let tall = (800, 800);
        assert_eq!(map_pointer((400.0, 100.0), tall, picture, false), None);
        assert_eq!(map_pointer((400.0, 700.0), tall, picture, false), None);
        assert_eq!(map_pointer((400.0, 400.0), tall, picture, false), Some((0.5, 0.5)));
    }

    #[test]
    fn the_picture_fills_the_area_below_the_band() {
        let picture = (1280, 720);
        let area = content_area((2560, 1504), 64);
        assert_eq!(area.size, (2560, 1440));
        assert_eq!(
            letterbox(area.size, picture),
            Some(PictureRect {
                x: 0,
                y: 0,
                width: 2560,
                height: 1440
            })
        );
        assert!(area.in_band((100.0, 63.5)));
        assert!(!area.in_band((100.0, 64.0)));
        assert_eq!(
            map_pointer(area.local((0.0, 64.0)), area.size, picture, false),
            Some((0.0, 0.0))
        );
        assert_eq!(
            map_pointer(area.local((1280.0, 784.0)), area.size, picture, false),
            Some((0.5, 0.5))
        );
        assert_eq!(map_pointer(area.local((1280.0, 10.0)), area.size, picture, false), None);
        assert_eq!(
            map_pointer(area.local((1280.0, 10.0)), area.size, picture, true),
            Some((0.5, 0.0))
        );
        assert_eq!(
            content_area((100, 40), 64),
            ContentArea {
                top: 40,
                size: (100, 0)
            }
        );
    }

    #[test]
    fn map_pointer_clamps_to_the_edge_when_asked() {
        let surface = (1000, 480);
        let picture = (800, 480);
        assert_eq!(map_pointer((0.0, -50.0), surface, picture, true), Some((0.0, 0.0)));
        assert_eq!(map_pointer((2000.0, 240.0), surface, picture, true), Some((1.0, 0.5)));
    }

    #[test]
    fn map_pointer_without_a_picture_is_none() {
        assert_eq!(map_pointer((10.0, 10.0), (800, 480), (0, 0), true), None);
    }

    #[test]
    fn press_drag_release_on_the_picture() {
        let mut tracker = PointerTracker::default();
        let surface = (1000, 480);
        let picture = (800, 480);
        let down = tracker.press(MOUSE, (500.0, 240.0), surface, picture).unwrap();
        assert_eq!(
            down,
            PointerContact {
                source: MOUSE,
                phase: PointerPhase::Down,
                x: 0.5,
                y: 0.5
            }
        );
        let moved = tracker.moved(MOUSE, (300.0, 120.0), surface, picture).unwrap();
        assert_eq!(
            moved,
            PointerContact {
                source: MOUSE,
                phase: PointerPhase::Move,
                x: 0.25,
                y: 0.25
            }
        );
        let up = tracker.release(MOUSE).unwrap();
        assert_eq!(
            up,
            PointerContact {
                source: MOUSE,
                phase: PointerPhase::Up,
                x: 0.25,
                y: 0.25
            }
        );
        assert!(!tracker.is_held(MOUSE));
    }

    #[test]
    fn a_click_that_does_not_move_is_a_press_and_a_release() {
        let mut tracker = PointerTracker::default();
        let surface = (1000, 480);
        let picture = (800, 480);
        tracker.press(MOUSE, (500.0, 240.0), surface, picture).unwrap();
        assert_eq!(tracker.moved(MOUSE, (500.0, 240.0), surface, picture), None);
        let up = tracker.release(MOUSE).unwrap();
        assert_eq!((up.phase, up.x, up.y), (PointerPhase::Up, 0.5, 0.5));
    }

    #[test]
    fn press_on_the_bars_is_ignored_until_release() {
        let mut tracker = PointerTracker::default();
        let surface = (1000, 480);
        let picture = (800, 480);
        assert_eq!(tracker.press(MOUSE, (50.0, 240.0), surface, picture), None);
        assert_eq!(tracker.moved(MOUSE, (500.0, 240.0), surface, picture), None);
        assert_eq!(tracker.release(MOUSE), None);
    }

    #[test]
    fn hover_without_press_is_ignored() {
        let mut tracker = PointerTracker::default();
        assert_eq!(tracker.moved(MOUSE, (500.0, 240.0), (1000, 480), (800, 480)), None);
        assert_eq!(tracker.release(MOUSE), None);
    }

    #[test]
    fn drag_off_the_picture_holds_at_the_edge() {
        let mut tracker = PointerTracker::default();
        let surface = (1000, 480);
        let picture = (800, 480);
        tracker.press(MOUSE, (500.0, 240.0), surface, picture).unwrap();
        let moved = tracker.moved(MOUSE, (20.0, 240.0), surface, picture).unwrap();
        assert_eq!((moved.x, moved.y), (0.0, 0.5));
        let up = tracker.release(MOUSE).unwrap();
        assert_eq!((up.x, up.y), (0.0, 0.5));
    }

    #[test]
    fn touches_are_tracked_apart() {
        let mut tracker = PointerTracker::default();
        let surface = (800, 480);
        let picture = (800, 480);
        let a = PointerSource::Touch(1);
        let b = PointerSource::Touch(2);
        tracker.press(a, (0.0, 0.0), surface, picture).unwrap();
        tracker.press(b, (800.0, 480.0), surface, picture).unwrap();
        let up = tracker.release(a).unwrap();
        assert_eq!((up.source, up.x, up.y), (a, 0.0, 0.0));
        assert!(tracker.is_held(b));
    }

    #[test]
    fn wheel_lines_are_whole_steps() {
        let mut wheel = WheelAccumulator::default();
        assert_eq!(wheel.lines(1.0), Some(1));
        assert_eq!(wheel.lines(-3.0), Some(-3));
    }

    #[test]
    fn wheel_pixels_accumulate_into_steps() {
        let mut wheel = WheelAccumulator::default();
        assert_eq!(wheel.pixels(25.0), None);
        assert_eq!(wheel.pixels(25.0), Some(1));
        assert_eq!(wheel.pixels(-30.0), None);
        assert_eq!(wheel.pixels(-50.0), Some(-1));
        assert_eq!(wheel.pixels(f64::NAN), None);
    }

    const SURFACE: (u32, u32) = (800, 480);
    const PICTURE: (u32, u32) = (800, 480);

    fn phases(contacts: &[PointerContact]) -> Vec<(PointerPhase, f64, f64)> {
        contacts
            .iter()
            .map(|contact| {
                assert_eq!(contact.source, PointerSource::Scroll);
                (contact.phase, round(contact.x), round(contact.y))
            })
            .collect()
    }

    fn round(value: f64) -> f64 {
        (value * 1000.0).round() / 1000.0
    }

    #[test]
    fn a_wheel_notch_drags_the_list_a_row_from_the_pointer_and_lifts_when_it_stops() {
        let mut scroll = ScrollDrag::default();
        let now = Instant::now();
        let notch = scroll.scroll(ScrollDelta::Lines(0.0, -1.0), (400.0, 240.0), SURFACE, PICTURE, now);
        assert_eq!(
            phases(&notch),
            [(PointerPhase::Down, 0.5, 0.5), (PointerPhase::Move, 0.5, 0.4)]
        );
        assert_eq!(scroll.deadline(), Some(now + SCROLL_IDLE));
        assert_eq!(scroll.expire(now + SCROLL_IDLE / 2), None);
        let lift = scroll.expire(now + SCROLL_IDLE).unwrap();
        assert_eq!(phases(&[lift]), [(PointerPhase::Up, 0.5, 0.4)]);
        assert_eq!(scroll.deadline(), None);
    }

    #[test]
    fn a_trackpad_scroll_presses_only_past_a_taps_reach_so_it_never_taps() {
        let mut scroll = ScrollDrag::default();
        let now = Instant::now();
        let cursor = (200.0, 240.0);
        assert!(
            scroll
                .scroll(ScrollDelta::Pixels(0.0, -8.0), cursor, SURFACE, PICTURE, now)
                .is_empty()
        );
        assert!(
            scroll
                .scroll(ScrollDelta::Pixels(0.0, -8.0), cursor, SURFACE, PICTURE, now)
                .is_empty()
        );
        let pressed = scroll.scroll(ScrollDelta::Pixels(0.0, -8.0), cursor, SURFACE, PICTURE, now);
        assert_eq!(
            phases(&pressed),
            [(PointerPhase::Down, 0.25, 0.5), (PointerPhase::Move, 0.25, 0.45)]
        );
        let sideways = scroll.scroll(ScrollDelta::Pixels(80.0, 0.0), cursor, SURFACE, PICTURE, now);
        assert_eq!(phases(&sideways), [(PointerPhase::Move, 0.35, 0.45)]);

        let mut short = ScrollDrag::default();
        assert!(
            short
                .scroll(ScrollDelta::Pixels(0.0, 5.0), cursor, SURFACE, PICTURE, now)
                .is_empty()
        );
        assert_eq!(short.expire(now + SCROLL_IDLE), None);
        assert_eq!(short.deadline(), None);
    }

    #[test]
    fn the_drag_lifts_at_the_pictures_edge_and_the_next_scroll_starts_over_at_the_pointer() {
        let mut scroll = ScrollDrag::default();
        let now = Instant::now();
        let cursor = (400.0, 72.0);
        let edge = scroll.scroll(ScrollDelta::Lines(0.0, -3.0), cursor, SURFACE, PICTURE, now);
        assert_eq!(
            phases(&edge),
            [
                (PointerPhase::Down, 0.5, 0.15),
                (PointerPhase::Move, 0.5, 0.0),
                (PointerPhase::Up, 0.5, 0.0)
            ]
        );
        assert_eq!(scroll.deadline(), None);
        let again = scroll.scroll(ScrollDelta::Lines(0.0, -1.0), cursor, SURFACE, PICTURE, now);
        assert_eq!(phases(&again)[0], (PointerPhase::Down, 0.5, 0.15));
    }

    #[test]
    fn scrolling_follows_the_letterbox_and_ignores_the_bars() {
        let mut scroll = ScrollDrag::default();
        let now = Instant::now();
        let wide = (1600, 480);
        assert!(
            scroll
                .scroll(ScrollDelta::Lines(0.0, -1.0), (100.0, 240.0), wide, PICTURE, now)
                .is_empty()
        );
        assert_eq!(scroll.deadline(), None);
        let moved = scroll.scroll(ScrollDelta::Pixels(0.0, 48.0), (800.0, 240.0), wide, PICTURE, now);
        assert_eq!(
            phases(&moved),
            [(PointerPhase::Down, 0.5, 0.5), (PointerPhase::Move, 0.5, 0.6)]
        );
    }

    #[test]
    fn an_inverted_scroll_drags_the_other_way_and_cancel_lifts_a_pressed_drag() {
        let mut scroll = ScrollDrag::new(true);
        let now = Instant::now();
        let notch = scroll.scroll(ScrollDelta::Lines(0.0, -1.0), (400.0, 240.0), SURFACE, PICTURE, now);
        assert_eq!(phases(&notch)[1], (PointerPhase::Move, 0.5, 0.6));
        assert_eq!(phases(&[scroll.cancel().unwrap()]), [(PointerPhase::Up, 0.5, 0.6)]);
        assert_eq!(scroll.cancel(), None);
        assert!(
            scroll
                .scroll(
                    ScrollDelta::Pixels(f64::NAN, 0.0),
                    (400.0, 240.0),
                    SURFACE,
                    PICTURE,
                    now
                )
                .is_empty()
        );
    }
}
