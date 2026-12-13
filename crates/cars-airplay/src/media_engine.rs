// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/airplay/CarPlayMediaEngine.kt).

use std::sync::Arc;

use cars_plist::Dict;

use crate::{AirPlayMediaHandler, IapTunnelHandler, MediaSink, Session};

/// The AirPlayMediaHandler that binds the screen, audio and iAP2 DataStream ports, decrypts their payloads
/// and hands media to a MediaSink.
pub struct CarPlayMediaEngine {
    _private: (),
}

impl CarPlayMediaEngine {
    pub fn new(sink: Arc<dyn MediaSink>, microphone_enabled: bool) -> Arc<Self> {
        let _ = (sink, microphone_enabled);
        unimplemented!()
    }
}

impl AirPlayMediaHandler for CarPlayMediaEngine {
    fn on_screen(&self, session: &Session, stream_type: i32, stream: &Dict) -> Option<u16> {
        let _ = (session, stream_type, stream);
        unimplemented!()
    }

    fn on_audio(&self, session: &Session, stream_type: i32, stream: &Dict) -> Option<Dict> {
        let _ = (session, stream_type, stream);
        unimplemented!()
    }

    fn on_data_stream(&self, session: &Session, stream: &Dict) -> Option<Dict> {
        let _ = (session, stream);
        unimplemented!()
    }

    fn on_buffered_audio(&self, session: &Session, stream: &Dict) -> Option<Dict> {
        let _ = (session, stream);
        unimplemented!()
    }

    fn on_buffered_audio_control(&self, session: &Session, method: &str, body: &Dict) -> Option<Dict> {
        let _ = (session, method, body);
        unimplemented!()
    }

    fn on_feedback(&self, session: &Session) -> Option<Dict> {
        let _ = session;
        unimplemented!()
    }

    fn on_teardown(&self, session: &Session, stream_type: i32) {
        let _ = (session, stream_type);
        unimplemented!()
    }

    fn on_session_closed(&self, session: &Session) {
        let _ = session;
        unimplemented!()
    }

    fn set_iap_tunnel_handler(&self, handler: Option<IapTunnelHandler>) {
        let _ = handler;
        unimplemented!()
    }

    fn on_setup_response_sent(&self, session: &Session) {
        let _ = session;
        unimplemented!()
    }

    fn on_audio_duck(&self, session: &Session, ducked: bool, params: &Dict) {
        let _ = (session, ducked, params);
        unimplemented!()
    }
}
