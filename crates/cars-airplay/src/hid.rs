// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/airplay/AirPlayHid.kt).

/// One normalized touch contact (0..1 coordinates).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AirPlayContact {
    pub id: i32,
    pub x: f64,
    pub y: f64,
    pub down: bool,
}

/// Momentary knob and button state for the head-unit rotary controller.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct AirPlayKnobState {
    pub select: bool,
    pub home: bool,
    pub back: bool,
    pub x: i8,
    pub y: i8,
    pub wheel: i8,
}
