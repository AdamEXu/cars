// SPDX-License-Identifier: GPL-3.0-only
// Derived from ChairPlay (io/github/numberonebot/chairplay/session/WirelessParts.kt).

use std::net::IpAddr;
use std::sync::Arc;

use cars_airplay::{AirPlayConfig, AirPlayIdentity, AirPlayMediaHandler, MediaSink};
use cars_core::{Closeable, DuplexStream};
use cars_iap2::{CsmSession, Iap2WirelessControlResult, WirelessControlArgs};
use cars_mfi::MfiAuthenticator;

use crate::{SessionConfig, SessionError, WirelessHotspotManager};

/// What a wireless bring-up takes from the machine; tests substitute fakes.
pub trait WirelessParts: Send + Sync {
    fn mfi(&self) -> Option<Arc<dyn MfiAuthenticator>>;
    /// The network this bring-up's reading of the settings (`now`) names.
    fn network(&self, now: &SessionConfig) -> Result<Box<dyn WirelessHotspotManager>, SessionError>;
    fn radio_address(&self) -> Result<String, SessionError>;
    fn media(&self, sink: Arc<dyn MediaSink>, microphone_enabled: bool) -> Arc<dyn AirPlayMediaHandler>;
    /// Returns the started advertisement.
    fn advertise(
        &self,
        config: &AirPlayConfig,
        identity: &AirPlayIdentity,
        addresses: &[IpAddr],
    ) -> Result<Box<dyn Closeable>, SessionError>;
    fn connect_iphone(&self) -> Result<Arc<dyn DuplexStream>, SessionError>;
    fn control(
        &self,
        session: Arc<dyn CsmSession>,
        args: WirelessControlArgs,
    ) -> Result<Iap2WirelessControlResult, SessionError>;
}
