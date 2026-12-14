// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/airplay/AirPlaySession.kt).

mod cluster;
mod events;

use std::net::IpAddr;
use std::sync::Arc;

use cars_core::DuplexStream;
use cars_core::net::{NetStack, ScopedAddress, TcpConn};
use cars_crypto::RandomSource;
use cars_mfi::MfiAuthenticator;
use cars_plist::Dict;

use crate::{
    AirPlayConfig, AirPlayContact, AirPlayIdentity, AirPlayKnobState, AirPlayTcpAccepted, PairingStore, SessionId,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AirPlayDeviceInfo {
    pub name: String,
    pub device_id: String,
    pub wifi_mac: String,
    pub model: String,
}

/// The part of a session the media engine uses; lets the engine be tested with a fake.
pub trait SessionHandle: Send + Sync {
    fn id(&self) -> SessionId;
    fn is_closed(&self) -> bool;
    fn close(&self);
    fn net(&self) -> Arc<dyn NetStack>;
    fn remote_address(&self) -> Option<IpAddr>;
    /// The control connection's peer with its IPv6 zone: the OS stack cannot reach a link-local peer without it.
    fn remote_scoped_address(&self) -> Option<ScopedAddress> {
        self.remote_address().map(ScopedAddress::unscoped)
    }
    fn local_address(&self) -> Option<IpAddr>;
    fn shared_secret(&self) -> Option<Vec<u8>>;
    fn video_in_car(&self) -> bool;
    /// Unsigned NTP 32.32.
    fn synced_ntp(&self) -> u64;
    fn send_command(&self, command: &Dict) -> bool;
    fn send_iap_message(&self, data: &[u8], timeout_millis: u64) -> bool;
    fn video_frame_rendered(&self);
    fn log_debug(&self, message: &str);
    fn log_trace(&self, message: &str);
}

pub type Session = Arc<dyn SessionHandle>;

pub type IapTunnelHandler = Arc<dyn Fn(Arc<dyn DuplexStream>) -> bool + Send + Sync>;

/// Stream transport seam; media decode and render come from a later layer. Every method has the Kotlin default.
pub trait AirPlayMediaHandler: Send + Sync {
    fn on_screen(&self, session: &Session, stream_type: i32, stream: &Dict) -> Option<u16> {
        let _ = (session, stream_type, stream);
        None
    }

    fn on_audio(&self, session: &Session, stream_type: i32, stream: &Dict) -> Option<Dict> {
        let _ = (session, stream_type, stream);
        None
    }

    fn on_data_stream(&self, session: &Session, stream: &Dict) -> Option<Dict> {
        let _ = (session, stream);
        None
    }

    /// CarPlay's main buffered audio (type 103): the SETUP response, or None to decline it.
    fn on_buffered_audio(&self, session: &Session, stream: &Dict) -> Option<Dict> {
        let _ = (session, stream);
        None
    }

    /// SETRATE, SETRATEANCHORTIME, GETANCHOR and FLUSHBUFFERED for the buffered stream: the response plist
    /// (the anchor), or None for an empty 200.
    fn on_buffered_audio_control(&self, session: &Session, method: &str, body: &Dict) -> Option<Dict> {
        let _ = (session, method, body);
        None
    }

    fn on_feedback(&self, session: &Session) -> Option<Dict> {
        let _ = session;
        None
    }

    fn on_teardown(&self, session: &Session, stream_type: i32) {
        let _ = (session, stream_type);
    }

    fn on_session_closed(&self, session: &Session) {
        let _ = session;
    }

    fn set_iap_tunnel_handler(&self, handler: Option<IapTunnelHandler>) {
        let _ = handler;
    }

    fn on_setup_response_sent(&self, session: &Session) {
        let _ = session;
    }

    /// duckAudio (true) and unduckAudio (false): the start and end of a navigation prompt.
    fn on_audio_duck(&self, session: &Session, ducked: bool, params: &Dict) {
        let _ = (session, ducked, params);
    }
}

/// Session lifecycle and command callbacks for the driver and UI layer. Every method has the Kotlin default.
pub trait AirPlaySessionListener: Send + Sync {
    fn on_tcp_accepted(&self, event: &AirPlayTcpAccepted) {
        let _ = event;
    }

    fn on_session_active(&self, session: &Arc<AirPlaySession>) {
        let _ = session;
    }

    fn on_session_ended(&self, session: &Arc<AirPlaySession>) {
        let _ = session;
    }

    fn on_video_frame_rendered(&self, session: &Arc<AirPlaySession>) {
        let _ = session;
    }

    /// A validated copy of the iPhone's top-left grayscale coverage PNG.
    fn on_corner_mask(&self, session: &Arc<AirPlaySession>, png: &[u8], display_width: u32) {
        let _ = (session, png, display_width);
    }

    fn on_transport_error(&self, message: &str) {
        let _ = message;
    }

    fn on_device_info(&self, session: &Arc<AirPlaySession>, info: &AirPlayDeviceInfo) {
        let _ = (session, info);
    }

    fn on_host_ui_requested(&self, session: &Arc<AirPlaySession>) {
        let _ = session;
    }

    fn on_command(&self, session: &Arc<AirPlaySession>, command_type: &str, params: &Dict) {
        let _ = (session, command_type, params);
    }

    /// ChairPlay: a plist body for the command's response, or None for an empty 200.
    fn on_command_response(&self, session: &Arc<AirPlaySession>, command_type: &str, params: &Dict) -> Option<Dict> {
        let _ = (session, command_type, params);
        None
    }

    /// Video in car: a playback message on a remote control session (X-Apple-StreamID).
    fn on_remote_control_message(&self, session: &Arc<AirPlaySession>, stream_id: i64, message: &Dict) {
        let _ = (session, stream_id, message);
    }

    /// Video in car: requestUI "videoplayback:", the iPhone asks the car to show its video player.
    fn on_video_playback_ui_requested(&self, session: &Arc<AirPlaySession>) {
        let _ = session;
    }

    /// False when this listener drops "TRACE " lines: the session then skips building their hex dumps.
    fn wants_trace(&self) -> bool {
        true
    }

    fn on_debug_log(&self, message: &str) {
        let _ = message;
    }
}

/// One CarPlay AirPlay control connection: RTSP framing, pairing, auth and info routing, the encrypted
/// event channel for HID input, stream SETUP and TEARDOWN, NTP timing and the keep-alive socket.
pub struct AirPlaySession {
    _private: (),
}

impl AirPlaySession {
    pub fn new(
        conn: Box<dyn TcpConn>,
        net: Arc<dyn NetStack>,
        config: AirPlayConfig,
        identity: AirPlayIdentity,
        pairings: Arc<PairingStore>,
        mfi: Option<Arc<dyn MfiAuthenticator>>,
        listener: Arc<dyn AirPlaySessionListener>,
        media: Arc<dyn AirPlayMediaHandler>,
        rng: Arc<dyn RandomSource>,
    ) -> Arc<Self> {
        let _ = (conn, net, config, identity, pairings, mfi, listener, media, rng);
        unimplemented!()
    }

    pub fn start(self: &Arc<Self>) {
        unimplemented!()
    }

    pub fn host(&self) -> String {
        unimplemented!()
    }

    pub fn controller_id(&self) -> Option<String> {
        unimplemented!()
    }

    pub fn has_rendered_main_frame(&self) -> bool {
        unimplemented!()
    }

    pub fn keyboard_input_enabled(&self) -> bool {
        unimplemented!()
    }

    /// Counts the iPhone's cluster stream setups; 0 while no cluster stream is up.
    pub fn cluster_stream(&self) -> u32 {
        unimplemented!()
    }

    /// An empty `contacts` releases every finger.
    pub fn send_touch(&self, contacts: &[AirPlayContact]) -> bool {
        let _ = contacts;
        unimplemented!()
    }

    pub fn send_knob(&self, state: &AirPlayKnobState, momentary: bool) {
        let _ = (state, momentary);
        unimplemented!()
    }

    pub fn send_knob_select(&self, down: bool) -> bool {
        let _ = down;
        unimplemented!()
    }

    pub fn send_media(&self, index: u8) {
        let _ = index;
        unimplemented!()
    }

    pub fn send_telephony(&self, index: u8) {
        let _ = index;
        unimplemented!()
    }

    pub fn invoke_siri(&self) {
        unimplemented!()
    }

    pub fn set_night_mode(&self, night: bool) -> bool {
        let _ = night;
        unimplemented!()
    }

    pub fn show_view_area(&self, index: usize) -> bool {
        let _ = index;
        unimplemented!()
    }

    pub fn cluster_url(&self) -> Option<String> {
        unimplemented!()
    }

    pub fn set_cluster_url(&self, url: &str, send: bool) -> bool {
        let _ = (url, send);
        unimplemented!()
    }

    pub fn set_cluster_ui_shown(&self, shown: bool) -> bool {
        let _ = shown;
        unimplemented!()
    }

    pub fn change_map_zoom_level(&self, zoom_in: bool) -> bool {
        let _ = zoom_in;
        unimplemented!()
    }

    pub fn send_remote_control_message(&self, stream_id: i64, message: &Dict) -> bool {
        let _ = (stream_id, message);
        unimplemented!()
    }
}

impl SessionHandle for AirPlaySession {
    fn id(&self) -> SessionId {
        unimplemented!()
    }

    fn is_closed(&self) -> bool {
        unimplemented!()
    }

    fn close(&self) {
        unimplemented!()
    }

    fn net(&self) -> Arc<dyn NetStack> {
        unimplemented!()
    }

    fn remote_address(&self) -> Option<IpAddr> {
        unimplemented!()
    }

    fn local_address(&self) -> Option<IpAddr> {
        unimplemented!()
    }

    fn shared_secret(&self) -> Option<Vec<u8>> {
        unimplemented!()
    }

    fn video_in_car(&self) -> bool {
        unimplemented!()
    }

    fn synced_ntp(&self) -> u64 {
        unimplemented!()
    }

    fn send_command(&self, command: &Dict) -> bool {
        let _ = command;
        unimplemented!()
    }

    fn send_iap_message(&self, data: &[u8], timeout_millis: u64) -> bool {
        let _ = (data, timeout_millis);
        unimplemented!()
    }

    fn video_frame_rendered(&self) {
        unimplemented!()
    }

    fn log_debug(&self, message: &str) {
        let _ = message;
        unimplemented!()
    }

    fn log_trace(&self, message: &str) {
        let _ = message;
        unimplemented!()
    }
}
