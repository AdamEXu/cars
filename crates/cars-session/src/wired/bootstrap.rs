// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/orchestration/CarPlayController.kt).

use std::sync::Arc;

use cars_airplay::{AirPlaySessionListener, MediaSink};
use cars_core::Closeable;

use crate::{LinkStatus, PhoneConnection, PhoneLink, SessionConfig, WiredParts};

/// The wired bring-up: attach, Lockdown pairing, carkit iAP2 and the AirPlay session, retried until stopped.
pub struct WiredBootstrap {
    _private: (),
}

impl WiredBootstrap {
    pub fn new(
        config: SessionConfig,
        sink: Arc<dyn MediaSink>,
        listener: Arc<dyn AirPlaySessionListener>,
        retry_millis: u64,
        parts: Arc<dyn WiredParts>,
    ) -> Arc<Self> {
        let _ = (config, sink, listener, retry_millis, parts);
        unimplemented!()
    }
}

impl Closeable for WiredBootstrap {
    fn close(&self) {
        unimplemented!()
    }
}

impl PhoneConnection for WiredBootstrap {
    fn start(&self) {
        unimplemented!()
    }

    fn restart(&self) {
        unimplemented!()
    }

    fn stop(&self) {
        unimplemented!()
    }

    fn set_on_status(&self, f: Arc<dyn Fn(LinkStatus) + Send + Sync>) {
        let _ = f;
        unimplemented!()
    }

    fn set_on_link(&self, f: Arc<dyn Fn(Option<Arc<dyn PhoneLink>>) + Send + Sync>) {
        let _ = f;
        unimplemented!()
    }
}
