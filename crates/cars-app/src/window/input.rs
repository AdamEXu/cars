// SPDX-License-Identifier: GPL-3.0-only
// Derived from ChairPlay (io/github/numberonebot/chairplay/media/WindowInput.kt, io/github/numberonebot/chairplay/input/TouchMapper.kt).

use std::collections::HashMap;

use winit::keyboard::Key;

const PIXELS_PER_WHEEL_STEP: f64 = 40.0;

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
}
