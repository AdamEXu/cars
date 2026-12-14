// SPDX-License-Identifier: GPL-3.0-only
// Derived from ChairPlay (io/github/numberonebot/chairplay/network/DesktopNetwork.kt, io/github/numberonebot/chairplay/network/SameLanNetwork.kt).

use std::net::IpAddr;
use std::sync::Arc;

use cars_platform::{NicSnapshot, PcNetwork};
use parking_lot::Mutex;

use super::address_policy::{HotspotAddressPolicy, is_link_local};
use super::hotspot::{WirelessHotspotBackend, WirelessHotspotInfo, WirelessHotspotManager};
use crate::{SessionError, WifiConfig};

/// There is no per-OS Wi-Fi API here, so this always takes ChairPlay's Ethernet path: the credentials come
/// from the configuration, the channel is 0 and there is no BSSID.
pub struct DesktopNetwork {
    saved: WifiConfig,
    pc_network: Arc<dyn PcNetwork>,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    published: Option<WirelessHotspotInfo>,
    closed: bool,
}

fn illegal_state(message: &str) -> SessionError {
    SessionError::IllegalState(message.to_owned())
}

fn host_addresses_of(nic: &NicSnapshot) -> Vec<IpAddr> {
    nic.addresses
        .iter()
        .copied()
        .filter(|address| !address.is_loopback() && (address.is_ipv4() || is_link_local(address)))
        .collect()
}

fn is_usable(nic: &NicSnapshot) -> bool {
    nic.up && HotspotAddressPolicy::select(&host_addresses_of(nic)).is_some()
}

/// The interface named by `selected`, or else the first that is up, not loopback and has a usable address.
/// A configured name never falls back to another interface.
pub fn select_interface<'a>(nics: &'a [NicSnapshot], selected: Option<&str>) -> Option<&'a NicSnapshot> {
    let mut usable = nics.iter().filter(|nic| is_usable(nic));
    match selected.filter(|name| !name.trim().is_empty()) {
        Some(name) => usable.find(|nic| nic.name == name),
        None => usable.next(),
    }
}

impl DesktopNetwork {
    pub fn new(saved: WifiConfig, pc_network: Arc<dyn PcNetwork>) -> Self {
        Self {
            saved,
            pc_network,
            state: Mutex::new(State::default()),
        }
    }

    fn describe(&self) -> Result<WirelessHotspotInfo, SessionError> {
        let nics = self.pc_network.interfaces()?;
        let nic = select_interface(&nics, self.saved.interface.as_deref()).ok_or_else(|| {
            if nics.iter().any(is_usable) {
                illegal_state("Select an available Ethernet adapter in Connection settings")
            } else {
                illegal_state("No Ethernet address is available; connect a network cable")
            }
        })?;
        let addresses = host_addresses_of(nic);
        let host_address = HotspotAddressPolicy::select(&addresses);
        Ok(WirelessHotspotInfo {
            ssid: self.saved.ssid.clone(),
            passphrase: self.saved.passphrase.clone(),
            security: self.saved.security,
            channel: 0,
            frequency_mhz: None,
            bssid: None,
            interface_name: Some(nic.name.clone()),
            host_address,
            band_label: "Auto".to_owned(),
            backend: WirelessHotspotBackend::ExistingWifi,
            host_addresses: addresses,
            access_point_bssid: None,
        })
    }
}

impl WirelessHotspotManager for DesktopNetwork {
    fn start(&self, _timeout_millis: u64) -> Result<WirelessHotspotInfo, SessionError> {
        let mut state = self.state.lock();
        if state.closed || state.published.is_some() {
            return Err(illegal_state("Network already started or closed"));
        }
        let info = self.describe()?;
        state.published = Some(info.clone());
        Ok(info)
    }

    fn validate_ready(&self) -> Result<(), SessionError> {
        let state = self.state.lock();
        if state.closed {
            return Err(illegal_state("Network is closed"));
        }
        let before = state
            .published
            .as_ref()
            .ok_or_else(|| illegal_state("Network is not started"))?;
        let after = self.describe()?;
        if before.interface_name == after.interface_name
            && before.host_addresses == after.host_addresses
            && before.ssid == after.ssid
            && before.channel == after.channel
            && before.access_point_bssid == after.access_point_bssid
        {
            Ok(())
        } else {
            Err(illegal_state("The network changed during startup; reconnect"))
        }
    }

    fn close(&self) {
        self.state.lock().closed = true;
    }
}

#[cfg(test)]
mod tests {
    use cars_iap2::Iap2WirelessSecurity;

    use super::*;

    struct FakeNetwork(Mutex<Vec<NicSnapshot>>);

    impl FakeNetwork {
        fn new(nics: Vec<NicSnapshot>) -> Arc<Self> {
            Arc::new(Self(Mutex::new(nics)))
        }

        fn set(&self, nics: Vec<NicSnapshot>) {
            *self.0.lock() = nics;
        }
    }

    impl PcNetwork for FakeNetwork {
        fn interfaces(&self) -> std::io::Result<Vec<NicSnapshot>> {
            Ok(self.0.lock().clone())
        }
    }

    fn saved(interface: Option<&str>) -> WifiConfig {
        WifiConfig {
            ssid: "Router".to_owned(),
            passphrase: "test-password".to_owned(),
            security: Iap2WirelessSecurity::WpaWpa2,
            interface: interface.map(str::to_owned),
        }
    }

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    fn nic(name: &str, addresses: &[&str], up: bool) -> NicSnapshot {
        NicSnapshot {
            name: name.to_owned(),
            display_name: name.to_owned(),
            addresses: addresses.iter().map(|text| ip(text)).collect(),
            mac: None,
            index: 3,
            up,
        }
    }

    fn adapter(id: &str, address: &str) -> NicSnapshot {
        nic(id, &[address], true)
    }

    fn start(network: &DesktopNetwork) -> WirelessHotspotInfo {
        network.start(1000).unwrap()
    }

    #[test]
    fn a_configured_name_selects_its_interface_and_without_one_the_first_usable_wins() {
        let first = adapter("a", "192.168.1.20");
        let second = adapter("b", "10.0.0.2");
        let both = [first.clone(), second.clone()];
        assert_eq!(select_interface(&both, None), Some(&first));
        assert_eq!(select_interface(&both, Some("")), Some(&first));
        assert_eq!(select_interface(&both, Some("b")), Some(&second));
        assert_eq!(select_interface(&both, Some("missing")), None);
        assert_eq!(select_interface(&[], None), None);
    }

    #[test]
    fn adapter_identity_survives_dhcp_and_does_not_fall_back_to_another_adapter() {
        let pc = FakeNetwork::new(vec![adapter("a", "192.168.1.20")]);
        let network = DesktopNetwork::new(saved(Some("a")), pc.clone());
        let info = start(&network);
        assert_eq!(info.host_address, Some(ip("192.168.1.20")));
        assert_eq!(info.ssid, "Router");
        assert_eq!(info.passphrase, "test-password");
        assert_eq!(info.access_point_bssid, None);
        assert_eq!(info.channel, 0);
        pc.set(vec![adapter("a", "192.168.1.21")]);
        assert!(matches!(
            network.validate_ready(),
            Err(SessionError::IllegalState(message)) if message == "The network changed during startup; reconnect"
        ));
        assert_eq!(
            start(&DesktopNetwork::new(saved(Some("a")), pc.clone())).host_address,
            Some(ip("192.168.1.21"))
        );
        pc.set(vec![adapter("b", "192.168.1.20")]);
        assert!(matches!(network.validate_ready(), Err(SessionError::IllegalState(_))));
    }

    #[test]
    fn an_unchanged_network_validates() {
        let pc = FakeNetwork::new(vec![adapter("a", "192.168.1.20")]);
        let network = DesktopNetwork::new(saved(None), pc);
        start(&network);
        network.validate_ready().unwrap();
    }

    #[test]
    fn the_published_info_carries_the_configuration_and_the_interface() {
        let pc = FakeNetwork::new(vec![nic("en0", &["fe80::1", "192.168.1.20"], true)]);
        let info = start(&DesktopNetwork::new(saved(None), pc));
        assert_eq!(info.interface_name.as_deref(), Some("en0"));
        assert_eq!(info.host_address, Some(ip("192.168.1.20")));
        assert_eq!(info.host_addresses, vec![ip("fe80::1"), ip("192.168.1.20")]);
        assert_eq!(info.security, Iap2WirelessSecurity::WpaWpa2);
        assert_eq!(info.channel, 0);
        assert_eq!(info.frequency_mhz, None);
        assert_eq!(info.bssid, None);
        assert_eq!(info.band_label, "Auto");
        assert_eq!(info.backend, WirelessHotspotBackend::ExistingWifi);
    }

    #[test]
    fn loopback_and_down_interfaces_are_ignored() {
        let lo = nic("lo", &["127.0.0.1"], true);
        let down = nic("wlan1", &["192.168.9.9"], false);
        let wlan = nic("wlan0", &["192.168.1.20", "127.0.0.1"], true);
        let pc = FakeNetwork::new(vec![lo, down, wlan]);
        let info = start(&DesktopNetwork::new(saved(None), pc));
        assert_eq!(info.interface_name.as_deref(), Some("wlan0"));
        assert_eq!(info.host_addresses, vec![ip("192.168.1.20")]);
    }

    #[test]
    fn a_configured_down_interface_is_not_chosen() {
        let pc = FakeNetwork::new(vec![nic("wlan1", &["192.168.9.9"], false), adapter("eth0", "10.0.0.5")]);
        let network = DesktopNetwork::new(saved(Some("wlan1")), pc);
        assert!(matches!(
            network.start(1000),
            Err(SessionError::IllegalState(message))
                if message == "Select an available Ethernet adapter in Connection settings"
        ));
    }

    #[test]
    fn no_usable_interface_fails_with_the_cable_message() {
        for nics in [
            Vec::new(),
            vec![nic("lo", &["127.0.0.1"], true)],
            vec![nic("wlan0", &[], true)],
            vec![nic("wlan0", &["169.254.1.2"], true)],
        ] {
            let network = DesktopNetwork::new(saved(None), FakeNetwork::new(nics));
            assert!(matches!(
                network.start(1000),
                Err(SessionError::IllegalState(message))
                    if message == "No Ethernet address is available; connect a network cable"
            ));
        }
    }

    #[test]
    fn link_local_ipv6_alone_is_usable() {
        let pc = FakeNetwork::new(vec![nic("wlan0", &["fe80::1", "2001:db8::1"], true)]);
        let info = start(&DesktopNetwork::new(saved(None), pc));
        assert_eq!(info.host_address, Some(ip("fe80::1")));
        assert_eq!(info.host_addresses, vec![ip("fe80::1")]);
    }

    #[test]
    fn start_validate_and_close_enforce_their_order() {
        let pc = FakeNetwork::new(vec![adapter("a", "192.168.1.20")]);
        let network = DesktopNetwork::new(saved(None), pc);
        assert!(matches!(
            network.validate_ready(),
            Err(SessionError::IllegalState(message)) if message == "Network is not started"
        ));
        start(&network);
        assert!(matches!(
            network.start(1000),
            Err(SessionError::IllegalState(message)) if message == "Network already started or closed"
        ));
        network.close();
        assert!(matches!(
            network.validate_ready(),
            Err(SessionError::IllegalState(message)) if message == "Network is closed"
        ));
        assert!(matches!(network.start(1000), Err(SessionError::IllegalState(_))));
    }

    #[test]
    fn the_default_connection_snapshot_is_not_exposed() {
        let pc = FakeNetwork::new(vec![adapter("a", "192.168.1.20")]);
        let network = DesktopNetwork::new(saved(None), pc);
        assert_eq!(network.connection_diagnostic_snapshot(), "association=not_exposed");
        network.on_car_play_confirmed();
    }
}
