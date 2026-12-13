// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/network/WirelessHotspotManager.kt).

use std::net::IpAddr;

use cars_iap2::Iap2WirelessSecurity;

use crate::SessionError;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WirelessHotspotBackend {
    WifiP2p,
    LocalOnlyHotspot,
    ManualHotspot,
    ExistingWifi,
}

impl WirelessHotspotBackend {
    pub fn label(self) -> &'static str {
        match self {
            Self::WifiP2p => "Wi-Fi P2P",
            Self::LocalOnlyHotspot => "LocalOnlyHotspot",
            Self::ManualHotspot => "Manual hotspot",
            Self::ExistingWifi => "Existing Wi-Fi / Same LAN",
        }
    }
}

/// The live Wi-Fi credentials and interface details for a wireless CarPlay network.
#[derive(Clone, PartialEq, Eq)]
pub struct WirelessHotspotInfo {
    pub ssid: String,
    pub passphrase: String,
    pub security: Iap2WirelessSecurity,
    pub channel: u8,
    pub frequency_mhz: Option<u32>,
    pub bssid: Option<String>,
    pub interface_name: Option<String>,
    pub host_address: Option<IpAddr>,
    pub band_label: String,
    pub backend: WirelessHotspotBackend,
    /// Addresses on the selected interface that discovery and TCP must both serve.
    pub host_addresses: Vec<IpAddr>,
    /// Wi-Fi AP hint for 0x5703; independent of the receiver's AirPlay identity in `bssid`.
    pub access_point_bssid: Option<[u8; 6]>,
}

impl std::fmt::Debug for WirelessHotspotInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "WirelessHotspotInfo(backend={}, ssid='{}', passphrase=<redacted>, security={:?}, channel={}, \
             frequencyMHz={:?}, bssid='{:?}', interfaceName={:?}, hostAddress={:?}, bandLabel='{}')",
            self.backend.label(),
            self.ssid,
            self.security,
            self.channel,
            self.frequency_mhz,
            self.bssid,
            self.interface_name,
            self.host_address,
            self.band_label,
        )
    }
}

/// Prepares a wireless network and owns only the resources acquired by this manager.
pub trait WirelessHotspotManager: Send + Sync {
    /// Creates or attaches to a wireless network and waits up to `timeout_millis` for its live configuration
    /// and interface.
    fn start(&self, timeout_millis: u64) -> Result<WirelessHotspotInfo, SessionError>;

    /// Before publishing, confirms the interface and addresses chosen for this round are still usable.
    fn validate_ready(&self) -> Result<(), SessionError> {
        Ok(())
    }

    /// The authenticated wireless session has rendered CarPlay; creating the network alone is not enough.
    fn on_car_play_confirmed(&self) {}

    /// Counts reported by the system, when available; never contains station identities.
    fn connection_diagnostic_snapshot(&self) -> String {
        "association=not_exposed".to_owned()
    }

    fn close(&self);
}
