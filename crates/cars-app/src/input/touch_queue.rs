// SPDX-License-Identifier: GPL-3.0-only
// Derived from ChairPlay (io/github/numberonebot/chairplay/input/TouchQueue.kt).

use std::collections::VecDeque;

use cars_session::TouchPoint;
use parking_lot::Mutex;

struct Entry {
    contact: TouchPoint,
    moved: bool,
}

#[derive(Default)]
struct State {
    entries: VecDeque<Entry>,
    in_gesture: bool,
}

/// Contacts waiting for the socket. A mouse reports far more often than a slow socket drains, so a move that
/// finds another move at the tail replaces it: only the latest position matters. A press is never merged
/// (the first down of a gesture) and a release is never dropped, so their order around the moves is kept.
#[derive(Default)]
pub struct TouchQueue {
    state: Mutex<State>,
}

impl TouchQueue {
    pub fn new() -> Self {
        TouchQueue::default()
    }

    pub fn offer(&self, contact: TouchPoint) {
        let mut state = self.state.lock();
        let moved = contact.down && state.in_gesture;
        state.in_gesture = contact.down;
        if moved && state.entries.back().is_some_and(|entry| entry.moved) {
            state.entries.pop_back();
        }
        state.entries.push_back(Entry { contact, moved });
    }

    pub fn poll(&self) -> Option<TouchPoint> {
        self.state.lock().entries.pop_front().map(|e| e.contact)
    }

    /// Drops what has not been sent; the next gesture starts clean.
    pub fn clear(&self) {
        let mut state = self.state.lock();
        state.entries.clear();
        state.in_gesture = false;
    }
}
