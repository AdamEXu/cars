// SPDX-License-Identifier: GPL-3.0-only
// Derived from ChairPlay (io/github/numberonebot/chairplay/session/WirelessBootstrap.kt).

use std::sync::Arc;

use cars_airplay::{AirPlaySessionListener, MediaSink};
use cars_core::Closeable;

use crate::{LinkStatus, PhoneConnection, PhoneLink, SessionConfig, SessionError, WirelessParts};

/// The wireless bring-up: Bluetooth bootstrap, Wi-Fi handoff and the AirPlay session, retried until stopped.
pub struct WirelessBootstrap {
    _private: (),
}

impl WirelessBootstrap {
    pub fn new(
        config: SessionConfig,
        sink: Arc<dyn MediaSink>,
        listener: Arc<dyn AirPlaySessionListener>,
        retry_millis: u64,
        new_parts: Arc<dyn Fn() -> Result<Arc<dyn WirelessParts>, SessionError> + Send + Sync>,
    ) -> Arc<Self> {
        let _ = (config, sink, listener, retry_millis, new_parts);
        unimplemented!()
    }
}

impl Closeable for WirelessBootstrap {
    fn close(&self) {
        unimplemented!()
    }
}

impl PhoneConnection for WirelessBootstrap {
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
