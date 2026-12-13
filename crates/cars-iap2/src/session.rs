// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/iap2/session/Iap2Session.kt).

use std::sync::Arc;

use cars_core::{Diag, DuplexStream};

use crate::{ArtworkSink, CsmSession, Iap2Error, Iap2Frame};

/// The protocol-facing iAP2 session over a CSM channel, with frame tracing.
pub struct Iap2Session {
    _private: (),
}

impl Iap2Session {
    /// Wired (carkit): we initiate the link.
    pub fn open(
        underlying: Arc<dyn DuplexStream>,
        trace_context: &str,
        on_trace: Diag,
        on_artwork: ArtworkSink,
    ) -> Arc<Self> {
        let _ = (underlying, trace_context, on_trace, on_artwork);
        unimplemented!()
    }

    /// Bluetooth RFCOMM: the phone initiates and acknowledgements are on.
    pub fn open_wireless(
        underlying: Arc<dyn DuplexStream>,
        trace_context: &str,
        on_trace: Diag,
        on_artwork: ArtworkSink,
    ) -> Arc<Self> {
        let _ = (underlying, trace_context, on_trace, on_artwork);
        unimplemented!()
    }

    /// The AirPlay type-130 tunnel.
    pub fn open_tunnel(
        underlying: Arc<dyn DuplexStream>,
        trace_context: &str,
        on_trace: Diag,
        on_artwork: ArtworkSink,
    ) -> Arc<Self> {
        let _ = (underlying, trace_context, on_trace, on_artwork);
        unimplemented!()
    }
}

impl CsmSession for Iap2Session {
    fn await_ready(&self, timeout_millis: u64) -> bool {
        let _ = timeout_millis;
        unimplemented!()
    }

    fn send(&self, frame: &Iap2Frame, timeout_millis: u64) -> Result<(), Iap2Error> {
        let _ = (frame, timeout_millis);
        unimplemented!()
    }

    fn recv(&self, timeout_millis: u64) -> Result<Option<Iap2Frame>, Iap2Error> {
        let _ = timeout_millis;
        unimplemented!()
    }

    fn is_closed(&self) -> bool {
        unimplemented!()
    }

    fn close(&self) {
        unimplemented!()
    }
}
