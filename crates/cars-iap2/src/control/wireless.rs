// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/transport/Iap2WirelessControlClient.kt).

use std::sync::Arc;

use cars_core::Diag;

use crate::{
    CsmSession, Iap2Error, Iap2Frame, Iap2IdentificationConfig, Iap2LocationProvider, Iap2MfiAuthenticationClient,
    VehicleStatusProvider,
};

/// Wireless 0x5703 security values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Iap2WirelessSecurity {
    None,
    Wep,
    WpaWpa2,
    Wpa3Transition,
    Wpa3Only,
}

impl Iap2WirelessSecurity {
    pub fn wire_value(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Wep => 1,
            Self::WpaWpa2 => 2,
            Self::Wpa3Transition => 3,
            Self::Wpa3Only => 4,
        }
    }
}

/// Wireless hotspot and AirPlay endpoint sent in 0x5703 and 0x4301.
#[derive(Clone, PartialEq, Eq)]
pub struct Iap2WirelessCarPlayEndpoint {
    pub ssid: String,
    pub passphrase: String,
    pub channel: u8,
    pub security: Iap2WirelessSecurity,
    pub ip_addresses: Vec<String>,
    pub air_play_port: u16,
    pub device_identifier: String,
    pub public_key: String,
    pub source_version: String,
    pub access_point_bssid: Option<[u8; 6]>,
}

impl std::fmt::Debug for Iap2WirelessCarPlayEndpoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Iap2WirelessCarPlayEndpoint")
            .field("ssid", &self.ssid)
            .field("passphrase", &"<redacted>")
            .field("channel", &self.channel)
            .field("security", &self.security)
            .field("ip_addresses", &self.ip_addresses)
            .field("air_play_port", &self.air_play_port)
            .field("device_identifier", &self.device_identifier)
            .field("public_key", &self.public_key)
            .field("source_version", &self.source_version)
            .field("access_point_bssid", &self.access_point_bssid)
            .finish()
    }
}

pub struct WirelessControlArgs {
    pub identification: Iap2IdentificationConfig,
    pub endpoint: Iap2WirelessCarPlayEndpoint,
    pub timeout_millis: u64,
    pub location_provider: Option<Arc<dyn Iap2LocationProvider>>,
    pub vehicle_status_provider: Option<Arc<dyn VehicleStatusProvider>>,
    pub on_ready: Arc<dyn Fn() + Send + Sync>,
    /// Evaluated only in the authenticated control loop when its original deadline expires; the caller must
    /// prove that the current CarPlay session is usable before keeping it alive.
    pub keep_alive_after_deadline: Arc<dyn Fn() -> bool + Send + Sync>,
    pub on_incoming: Arc<dyn Fn(&Iap2Frame) + Send + Sync>,
    pub on_progress: Diag,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Iap2WirelessControlStage {
    Identified,
    Authenticated,
    Subscribed,
    WifiConfigSent,
    CarplayStartSent,
    TransportNotified,
    PostTransportWifiConfigSent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Iap2WirelessControlTerminal {
    ChannelClosed,
    TimedOut,
}

/// End state of the control loop only; it is not evidence of a live Wi-Fi or AirPlay session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Iap2WirelessControlResult {
    pub terminal: Iap2WirelessControlTerminal,
    pub stage: Iap2WirelessControlStage,
    pub forwarded_frames: usize,
    pub wifi_configurations_sent: usize,
    pub car_play_start_sessions_sent: usize,
    pub transport_notification_seen: bool,
    pub post_transport_wifi_configurations_sent: usize,
    pub wireless_car_play_available_seen: bool,
}

/// Produced only after StartSession was sent successfully.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Iap2StartSessionSent {
    pub sent_at_nanos: u64,
}

pub struct Iap2WirelessControlClient {
    session: Arc<dyn CsmSession>,
    mfi: Iap2MfiAuthenticationClient,
}

impl Iap2WirelessControlClient {
    pub const NO_TIMEOUT_MILLIS: u64 = u64::MAX;
    pub const DEFAULT_TIMEOUT_MILLIS: u64 = 60_000;

    pub fn new(session: Arc<dyn CsmSession>, mfi: Iap2MfiAuthenticationClient) -> Self {
        Self { session, mfi }
    }

    pub fn run(&self, args: WirelessControlArgs) -> Result<Iap2WirelessControlResult, Iap2Error> {
        let _ = (&self.session, &self.mfi, args);
        unimplemented!()
    }
}
