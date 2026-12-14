// SPDX-License-Identifier: GPL-3.0-only
// Derived from ChairPlay (io/github/numberonebot/chairplay/input/TouchMapper.kt).

use cars_session::TouchPoint;
use parking_lot::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

impl Size {
    pub const fn new(width: u32, height: u32) -> Self {
        Size { width, height }
    }
}

/// A mouse sample in pixels; `down` is whether the left button is held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerEvent {
    pub x: f64,
    pub y: f64,
    pub down: bool,
}

impl PointerEvent {
    pub const fn new(x: f64, y: f64, down: bool) -> Self {
        PointerEvent { x, y, down }
    }

    /// The cursor is reported in window units but the picture is laid out in framebuffer pixels; the two
    /// differ on a scaled display. Everything downstream works in framebuffer pixels.
    pub fn to_framebuffer(self, window: Size, framebuffer: Size) -> PointerEvent {
        if window.width == 0 || window.height == 0 {
            self
        } else {
            PointerEvent {
                x: self.x * framebuffer.width as f64 / window.width as f64,
                y: self.y * framebuffer.height as f64 / window.height as f64,
                down: self.down,
            }
        }
    }
}

/// Maps a pixel position in `window` to a 0..1 point of the `video` picture, which is letterboxed the way the
/// window draws it (same integer rounding). None on the bars, or clamped to the nearest edge when `clamp`.
/// The phone scales to the screen size itself, so no pixel size is applied here.
pub fn map_touch(event: PointerEvent, window: Size, video: Size, clamp: bool) -> Option<TouchPoint> {
    if video.width == 0 || video.height == 0 || window.width == 0 || window.height == 0 {
        return None;
    }
    let scale = (window.width as f64 / video.width as f64).min(window.height as f64 / video.height as f64);
    let width = (video.width as f64 * scale) as i64;
    let height = (video.height as f64 * scale) as i64;
    if width == 0 || height == 0 {
        return None;
    }
    let x = (event.x - ((window.width as i64 - width) / 2) as f64) / width as f64;
    let y = (event.y - ((window.height as i64 - height) / 2) as f64) / height as f64;
    if !clamp && (!(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y)) {
        return None;
    }
    Some(TouchPoint {
        id: 0,
        x: x.clamp(0.0, 1.0),
        y: y.clamp(0.0, 1.0),
        down: event.down,
    })
}

#[derive(Default)]
struct TrackerState {
    last: Option<TouchPoint>,
    ignoring: bool,
    button_down: bool,
}

/// Turns the stream of mouse samples into the single touch contact: a press starting on the picture begins a
/// gesture, moves while held follow it (clamped to the picture's edge once the cursor leaves), and the release
/// lifts the contact where it last was. Hovering and presses that start on the bars produce nothing.
/// Every sample must reach it, session or not, so its idea of the button never goes stale; `reset` drops the
/// gesture when the session changes. Samples arrive on the window's thread and resets on the session's.
#[derive(Default)]
pub struct TouchTracker {
    state: Mutex<TrackerState>,
}

impl TouchTracker {
    pub fn new() -> Self {
        TouchTracker::default()
    }

    pub fn handle(&self, event: PointerEvent, window: Size, video: Size) -> Option<TouchPoint> {
        let mut state = self.state.lock();
        state.button_down = event.down;
        let held = state.last;
        if !event.down {
            state.last = None;
            state.ignoring = false;
            return held.map(|point| TouchPoint { down: false, ..point });
        }
        if state.ignoring {
            return None;
        }
        let contact = map_touch(event, window, video, held.is_some());
        if contact.is_none() {
            state.ignoring = true;
        }
        state.last = contact;
        contact
    }

    /// A button already held when the session changes has no press to start from: nothing is sent until the
    /// next one.
    pub fn reset(&self) {
        let mut state = self.state.lock();
        state.last = None;
        state.ignoring = state.button_down;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::touch_queue::TouchQueue;

    const BARS: Size = Size::new(1600, 720);
    const VIDEO: Size = Size::new(1280, 720);

    fn pointer(x: f64, y: f64, down: bool) -> PointerEvent {
        PointerEvent::new(x, y, down)
    }

    fn point(x: f64, y: f64, down: bool) -> TouchPoint {
        TouchPoint { id: 0, x, y, down }
    }

    fn assert_close(expected: f64, actual: f64) {
        assert!((expected - actual).abs() < 1e-9, "{expected} vs {actual}");
    }

    #[test]
    fn centre_maps_to_centre() {
        let contact = map_touch(pointer(640.0, 360.0, true), Size::new(1280, 720), VIDEO, false).unwrap();
        assert_close(0.5, contact.x);
        assert_close(0.5, contact.y);
    }

    #[test]
    fn letterbox_bars_ignored() {
        assert!(map_touch(pointer(100.0, 360.0, true), BARS, VIDEO, false).is_none());
        assert!(map_touch(pointer(1500.0, 360.0, true), BARS, VIDEO, false).is_none());
    }

    #[test]
    fn letterbox_offset_removed() {
        let contact = map_touch(pointer(160.0, 0.0, true), BARS, VIDEO, false).unwrap();
        assert_close(0.0, contact.x);
        assert_close(0.0, contact.y);
    }

    #[test]
    fn release_keeps_down_false_and_id_0() {
        let contact = map_touch(pointer(800.0, 360.0, false), BARS, VIDEO, false).unwrap();
        assert_eq!(point(0.5, 0.5, false), contact);
    }

    #[test]
    fn bars_above_and_below_are_ignored() {
        let tall = Size::new(1280, 1000);
        assert!(map_touch(pointer(640.0, 100.0, true), tall, VIDEO, false).is_none());
        assert_close(0.0, map_touch(pointer(0.0, 140.0, true), tall, VIDEO, false).unwrap().y);
    }

    #[test]
    fn clamped_mapping_pins_an_outside_point_to_the_edge() {
        let contact = map_touch(pointer(50.0, 800.0, true), BARS, VIDEO, true).unwrap();
        assert_close(0.0, contact.x);
        assert_close(1.0, contact.y);
    }

    #[test]
    fn scaled_display_gives_the_same_point_as_an_unscaled_one() {
        let scaled = pointer(320.0, 90.0, true).to_framebuffer(Size::new(1280, 720), Size::new(2560, 1440));
        let via_framebuffer = map_touch(scaled, Size::new(2560, 1440), VIDEO, false).unwrap();
        let direct = map_touch(pointer(320.0, 90.0, true), Size::new(1280, 720), VIDEO, false).unwrap();
        assert_close(direct.x, via_framebuffer.x);
        assert_close(direct.y, via_framebuffer.y);
        assert_close(0.25, via_framebuffer.x);
    }

    #[test]
    fn scaled_display_with_letterbox_bars() {
        let fb = Size::new(3200, 1440);
        let p = pointer(800.0, 360.0, true).to_framebuffer(Size::new(1600, 720), fb);
        assert_close(0.5, map_touch(p, fb, VIDEO, false).unwrap().x);
        let bar = pointer(100.0, 360.0, true).to_framebuffer(Size::new(1600, 720), fb);
        assert!(map_touch(bar, fb, VIDEO, false).is_none());
    }

    #[test]
    fn press_move_release_sends_a_drag_and_ignores_hover() {
        let tracker = TouchTracker::new();
        assert!(tracker.handle(pointer(800.0, 360.0, false), BARS, VIDEO).is_none());
        assert_eq!(
            Some(point(0.5, 0.5, true)),
            tracker.handle(pointer(800.0, 360.0, true), BARS, VIDEO)
        );
        assert_eq!(
            Some(point(0.75, 0.5, true)),
            tracker.handle(pointer(1120.0, 360.0, true), BARS, VIDEO)
        );
        assert_eq!(
            Some(point(0.75, 0.5, false)),
            tracker.handle(pointer(1120.0, 360.0, false), BARS, VIDEO)
        );
        assert!(tracker.handle(pointer(900.0, 360.0, false), BARS, VIDEO).is_none());
    }

    #[test]
    fn press_on_the_bars_sends_nothing_for_the_whole_gesture() {
        let tracker = TouchTracker::new();
        assert!(tracker.handle(pointer(100.0, 360.0, true), BARS, VIDEO).is_none());
        assert!(tracker.handle(pointer(800.0, 360.0, true), BARS, VIDEO).is_none());
        assert!(tracker.handle(pointer(800.0, 360.0, false), BARS, VIDEO).is_none());
    }

    #[test]
    fn drag_leaving_the_video_clamps_to_the_edge_and_release_stays_there() {
        let tracker = TouchTracker::new();
        tracker.handle(pointer(800.0, 360.0, true), BARS, VIDEO);
        assert_eq!(
            Some(point(1.0, 0.5, true)),
            tracker.handle(pointer(1590.0, 360.0, true), BARS, VIDEO)
        );
        assert_eq!(
            Some(point(1.0, 0.5, false)),
            tracker.handle(pointer(1590.0, 360.0, false), BARS, VIDEO)
        );
    }

    #[test]
    fn no_video_yet_means_no_touch() {
        assert!(map_touch(pointer(10.0, 10.0, true), Size::new(1280, 720), Size::new(0, 0), false).is_none());
    }

    #[test]
    fn session_ending_mid_drag_does_not_leak_into_the_next_tap() {
        let tracker = TouchTracker::new();
        tracker.handle(pointer(800.0, 360.0, true), BARS, VIDEO);
        tracker.handle(pointer(1000.0, 360.0, true), BARS, VIDEO);
        tracker.reset();
        assert!(tracker.handle(pointer(1000.0, 360.0, false), BARS, VIDEO).is_none());
        assert_eq!(
            Some(point(0.5, 0.5, true)),
            tracker.handle(pointer(800.0, 360.0, true), BARS, VIDEO)
        );
        assert_eq!(
            Some(point(0.5, 0.5, false)),
            tracker.handle(pointer(800.0, 360.0, false), BARS, VIDEO)
        );
    }

    #[test]
    fn press_on_bars_then_session_change_then_tap_on_picture_is_sent() {
        let tracker = TouchTracker::new();
        assert!(tracker.handle(pointer(100.0, 360.0, true), BARS, VIDEO).is_none());
        tracker.reset();
        assert!(tracker.handle(pointer(100.0, 360.0, false), BARS, VIDEO).is_none());
        assert_eq!(
            Some(point(0.5, 0.5, true)),
            tracker.handle(pointer(800.0, 360.0, true), BARS, VIDEO)
        );
    }

    #[test]
    fn button_held_at_session_start_sends_nothing_until_the_next_press() {
        let tracker = TouchTracker::new();
        tracker.handle(pointer(800.0, 360.0, true), BARS, VIDEO);
        tracker.reset();
        assert!(tracker.handle(pointer(900.0, 360.0, true), BARS, VIDEO).is_none());
        assert!(tracker.handle(pointer(900.0, 360.0, false), BARS, VIDEO).is_none());
        assert!(tracker.handle(pointer(900.0, 360.0, true), BARS, VIDEO).unwrap().down);
    }

    #[test]
    fn queue_keeps_press_the_latest_move_and_release_in_order() {
        let queue = TouchQueue::new();
        queue.offer(point(0.1, 0.1, true));
        for i in 1..=1000 {
            queue.offer(point(0.1 + i as f64 / 10000.0, 0.1, true));
        }
        queue.offer(point(0.2, 0.1, false));
        assert_eq!(Some(point(0.1, 0.1, true)), queue.poll());
        assert_close(0.2, queue.poll().unwrap().x);
        assert_eq!(Some(point(0.2, 0.1, false)), queue.poll());
        assert!(queue.poll().is_none());
    }

    #[test]
    fn queue_never_merges_a_press_into_a_previous_release_or_move() {
        let queue = TouchQueue::new();
        queue.offer(point(0.1, 0.1, true));
        queue.offer(point(0.1, 0.1, false));
        queue.offer(point(0.3, 0.3, true));
        let downs: Vec<bool> = std::iter::from_fn(|| queue.poll()).map(|p| p.down).collect();
        assert_eq!(vec![true, false, true], downs);
    }
}
