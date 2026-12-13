// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/transport/Iap2WiredControlClient.kt).

use std::sync::Arc;

use cars_core::Diag;

use crate::{
    CsmSession, Iap2Error, Iap2Frame, Iap2IdentificationConfig, Iap2LocationProvider, Iap2MfiAuthenticationClient,
    VehicleStatusProvider,
};

/// A configured wired AirPlay endpoint; configuration does not claim that either service is live.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Iap2WiredCarPlayEndpoint {
    pub ipv6_addresses: Vec<String>,
    pub air_play_port: u16,
    pub public_key: String,
    pub source_version: String,
    pub device_identifier: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StartAgain {
    Wait,
    Send,
    Done,
}

pub struct WiredControlArgs {
    pub identification: Iap2IdentificationConfig,
    pub endpoint: Iap2WiredCarPlayEndpoint,
    pub available_current_milli_amps: u16,
    pub timeout_millis: u64,
    pub location_provider: Option<Arc<dyn Iap2LocationProvider>>,
    pub vehicle_status_provider: Option<Arc<dyn VehicleStatusProvider>>,
    pub on_incoming: Arc<dyn Fn(&Iap2Frame) + Send + Sync>,
    pub on_progress: Diag,
    pub start_session_again: Arc<dyn Fn() -> StartAgain + Send + Sync>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Iap2WiredControlStage {
    Identified,
    Authenticated,
    Subscribed,
    CarplayStartSent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Iap2WiredControlTerminal {
    ChannelClosed,
    TimedOut,
}

/// End state of the control loop only; it is not evidence of NCM or AirPlay availability.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Iap2WiredControlResult {
    pub terminal: Iap2WiredControlTerminal,
    pub stage: Iap2WiredControlStage,
    pub forwarded_frames: usize,
    pub car_play_start_sessions_sent: usize,
}

pub struct Iap2WiredControlClient {
    session: Arc<dyn CsmSession>,
    mfi: Iap2MfiAuthenticationClient,
}

impl Iap2WiredControlClient {
    pub const NO_TIMEOUT_MILLIS: u64 = u64::MAX;
    pub const DEFAULT_TIMEOUT_MILLIS: u64 = 60_000;

    pub fn new(session: Arc<dyn CsmSession>, mfi: Iap2MfiAuthenticationClient) -> Self {
        Self { session, mfi }
    }

    pub fn run(&self, args: WiredControlArgs) -> Result<Iap2WiredControlResult, Iap2Error> {
        let _ = (&self.session, &self.mfi, args);
        unimplemented!()
    }
}
