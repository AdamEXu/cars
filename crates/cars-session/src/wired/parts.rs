// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/orchestration/CarPlayController.kt).

use std::sync::Arc;

use cars_airplay::{AirPlayMediaHandler, MediaSink};
use cars_core::Diag;
use cars_mfi::MfiAuthenticator;
use cars_usb::WiredAttachment;

use crate::SessionError;

/// What a wired bring-up takes from the machine; tests substitute fakes.
pub trait WiredParts: Send + Sync {
    fn mfi(&self) -> Option<Arc<dyn MfiAuthenticator>>;
    /// Blocks until an iPhone is attached and its transport is open, or fails.
    fn attach(&self, on_progress: &Diag) -> Result<WiredAttachment, SessionError>;
    fn media(&self, sink: Arc<dyn MediaSink>, microphone_enabled: bool) -> Arc<dyn AirPlayMediaHandler>;
}
