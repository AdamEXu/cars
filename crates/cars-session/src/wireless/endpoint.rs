// SPDX-License-Identifier: GPL-3.0-only
// Derived from ChairPlay (io/github/numberonebot/chairplay/session/WirelessEndpoint.kt).

use std::net::IpAddr;

use cars_airplay::{AirPlayConfig, AirPlayIdentity};
use cars_iap2::{Iap2IdentificationConfig, Iap2WirelessCarPlayEndpoint};

use crate::carplay::experiments::{bootstrap_route_guidance, car_play_availability};
use crate::{SessionError, WirelessHotspotInfo};

pub const DEFAULT_DEVICE_NAME: &str = "cars";

/// The values DiPlay's head-unit build identifies with, under `name` and keyed to this PC's Bluetooth radio; with
/// `location` on, the location component the runtime tunnel offers.
pub fn desktop_identification(
    radio: &str,
    name: &str,
    location: bool,
) -> Result<Iap2IdentificationConfig, SessionError> {
    let mut config = Iap2IdentificationConfig::new(
        name,
        "cars",
        "cars",
        &format!("CARS-{}", radio.replace(':', "")),
        "0.1.0",
        "1.0",
        // Only the wired transport reads this; the value matches DiPlay's head-unit build.
        3,
    );
    config.location_information_enabled = location;
    config.vehicle_speed_enabled = false;
    config.bootstrap_route_guidance = bootstrap_route_guidance()?;
    config.car_play_availability_enabled = car_play_availability()?;
    Ok(config)
}

/// The 0x4301/0x5703 endpoint; the address goes as upstream sends it, compressed and without scope.
pub fn build_endpoint(
    info: &WirelessHotspotInfo,
    host: IpAddr,
    port: u16,
    config: &AirPlayConfig,
    identity: &AirPlayIdentity,
) -> Iap2WirelessCarPlayEndpoint {
    Iap2WirelessCarPlayEndpoint {
        ssid: info.ssid.clone(),
        passphrase: info.passphrase.clone(),
        channel: info.channel,
        security: info.security,
        ip_addresses: vec![endpoint_text(host)],
        air_play_port: port,
        device_identifier: config.device_id.clone(),
        public_key: identity.public_key_hex(),
        source_version: config.source_version.clone(),
        access_point_bssid: info.access_point_bssid,
    }
}

/// Android prints IPv6 in RFC 5952 short form: the longest run of two or more zero groups, the first of equal runs,
/// becomes `::`.
fn endpoint_text(address: IpAddr) -> String {
    let IpAddr::V6(v6) = address else {
        return address.to_string();
    };
    let groups = v6.segments();
    let mut zeros_at: Option<usize> = None;
    let mut zeros_length = 1;
    let mut run = 0;
    for (index, group) in groups.iter().enumerate() {
        run = if *group == 0 { run + 1 } else { 0 };
        if run > zeros_length {
            zeros_length = run;
            zeros_at = Some(index + 1 - run);
        }
    }
    let hex: Vec<String> = groups.iter().map(|group| format!("{group:x}")).collect();
    match zeros_at {
        None => hex.join(":"),
        Some(at) => format!("{}::{}", hex[..at].join(":"), hex[at + zeros_length..].join(":")),
    }
}

#[cfg(test)]
mod tests {
    use std::net::{Ipv4Addr, Ipv6Addr};

    use cars_airplay::AirPlayDisplayConfig;
    use cars_core::net::ScopedAddress;
    use cars_iap2::Iap2WirelessSecurity;

    use super::*;
    use crate::WirelessHotspotBackend;

    fn config() -> AirPlayConfig {
        AirPlayConfig::new(
            "cars",
            "02:11:22:33:44:55",
            "02:11:22:33:44:55",
            "950.7.1",
            AirPlayDisplayConfig::new(1280, 720),
        )
    }

    fn identity() -> AirPlayIdentity {
        let mut public_key = [0u8; 32];
        public_key[..3].copy_from_slice(&[0x01, 0x23, 0xab]);
        AirPlayIdentity {
            private_key: [0; 32],
            public_key,
            pairing_id: "pairing-1".to_owned(),
        }
    }

    fn info(addresses: Vec<ScopedAddress>) -> WirelessHotspotInfo {
        WirelessHotspotInfo {
            ssid: "Home".to_owned(),
            passphrase: "secret123".to_owned(),
            security: Iap2WirelessSecurity::WpaWpa2,
            channel: 36,
            frequency_mhz: Some(5180),
            bssid: None,
            interface_name: Some("wlan0".to_owned()),
            host_address: addresses.first().copied(),
            band_label: "5GHz".to_owned(),
            backend: WirelessHotspotBackend::ExistingWifi,
            host_addresses: addresses,
            access_point_bssid: None,
        }
    }

    #[test]
    fn identifies_as_cars() {
        assert_eq!(
            desktop_identification("10:5A:95:75:B2:AA", DEFAULT_DEVICE_NAME, false)
                .unwrap()
                .name,
            "cars"
        );
        assert_eq!(
            desktop_identification("10:5A:95:75:B2:AA", "Гараж", false)
                .unwrap()
                .name,
            "Гараж"
        );
        let identification = desktop_identification("10:5A:95:75:B2:AA", "cars", false).unwrap();
        assert_eq!(identification.model_identifier, "cars");
        assert_eq!(identification.manufacturer, "cars");
        assert_eq!(identification.serial_number, "CARS-105A9575B2AA");
        assert_eq!(identification.car_play_usb_interface_number, 3);
    }

    #[test]
    fn endpoint_carries_listener_port_and_address() {
        let host = ScopedAddress::unscoped(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 20)));

        let endpoint = build_endpoint(&info(vec![host]), host.address(), 7001, &config(), &identity());

        assert_eq!(endpoint.ip_addresses, vec!["192.168.1.20".to_owned()]);
        assert_eq!(endpoint.air_play_port, 7001);
        assert_eq!(endpoint.public_key, identity().public_key_hex());
        assert_eq!(endpoint.channel, 36);
        assert_eq!(endpoint.ssid, "Home");
    }

    #[test]
    fn link_local_ipv6_endpoint_drops_scope() {
        let host = ScopedAddress::new(IpAddr::V6("fe80::1".parse().unwrap()), 12);

        let endpoint = build_endpoint(&info(vec![host]), host.address(), 7000, &config(), &identity());

        assert_eq!(endpoint.ip_addresses, vec!["fe80::1".to_owned()]);
    }

    #[test]
    fn ipv6_text_compresses_the_longest_zero_run_as_android_does() {
        let text = |address: &str| endpoint_text(IpAddr::V6(address.parse::<Ipv6Addr>().unwrap()));
        assert_eq!(text("2001:db8:0:0:1:0:0:1"), "2001:db8::1:0:0:1");
        assert_eq!(text("2001:db8:0:1:0:0:0:1"), "2001:db8:0:1::1");
        assert_eq!(text("2001:db8:1:2:3:4:5:6"), "2001:db8:1:2:3:4:5:6");
        assert_eq!(text("::"), "::");
        assert_eq!(text("::1"), "::1");
        assert_eq!(text("1::"), "1::");
        assert_eq!(text("::ffff:192.0.2.1"), "::ffff:c000:201");
    }
}
