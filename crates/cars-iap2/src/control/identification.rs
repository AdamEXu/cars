// SPDX-License-Identifier: GPL-3.0-only
// Derived from ChairPlay (com/shilapi/xcertplay/transport/Iap2IdentificationClient.kt).

use std::collections::BTreeSet;

use cars_core::Diag;

use crate::control::vehicle_status::EvChargingConnectors;
use crate::{CsmSession, Iap2Error, Iap2Frame};

/// The wireless transport identity advertised on the Bluetooth identification session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Iap2WirelessIdentification {
    bluetooth_mac: String,
    ssid: String,
    mac_bytes: [u8; 6],
}

impl Iap2WirelessIdentification {
    pub fn new(bluetooth_mac: &str, ssid: &str) -> Result<Self, Iap2Error> {
        let mac_bytes = parse_mac(bluetooth_mac).ok_or_else(|| {
            Iap2Error::InvalidArgument("bluetoothMac must be six colon-separated hexadecimal bytes".into())
        })?;
        if ssid.trim().is_empty() {
            return Err(Iap2Error::InvalidArgument("Wireless SSID must not be blank".into()));
        }
        if ssid.contains('\0') {
            return Err(Iap2Error::InvalidArgument(
                "Wireless SSID must not contain U+0000".into(),
            ));
        }
        Ok(Self {
            bluetooth_mac: bluetooth_mac.to_owned(),
            ssid: ssid.to_owned(),
            mac_bytes,
        })
    }

    pub fn bluetooth_mac(&self) -> &str {
        &self.bluetooth_mac
    }

    pub fn ssid(&self) -> &str {
        &self.ssid
    }

    pub fn bluetooth_mac_bytes(&self) -> [u8; 6] {
        self.mac_bytes
    }
}

fn parse_mac(text: &str) -> Option<[u8; 6]> {
    let bytes = text.as_bytes();
    if bytes.len() != 17 {
        return None;
    }
    let mut mac = [0u8; 6];
    for (index, byte) in mac.iter_mut().enumerate() {
        let start = index * 3;
        if index < 5 && bytes[start + 2] != b':' {
            return None;
        }
        let pair = text.get(start..start + 2)?;
        if !pair.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        *byte = u8::from_str_radix(pair, 16).ok()?;
    }
    Some(mac)
}

/// Identity for the wired or wireless iAP2 identification exchange.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Iap2IdentificationConfig {
    pub name: String,
    pub model_identifier: String,
    pub manufacturer: String,
    pub serial_number: String,
    pub firmware_version: String,
    pub hardware_version: String,
    /// The iPhone USB interface used by CarPlay, supplied explicitly by the deployment.
    pub car_play_usb_interface_number: u8,
    pub language: String,
    /// This app's own EA protocol identifier; it deliberately does not claim a CarPlay EA flag.
    pub external_accessory_protocol: String,
    /// Some selects the wireless Bluetooth and WirelessCarPlay transport components.
    pub wireless: Option<Iap2WirelessIdentification>,
    /// Advertises and enables iAP2 LocationInformation from the accessory to the phone.
    pub location_information_enabled: bool,
    /// Declares an electric vehicle and answers the phone's vehicle-status subscription.
    pub vehicle_status_enabled: bool,
    /// The charging inlets declared with `vehicle_status_enabled`.
    pub charging_connectors: EvChargingConnectors,
    /// Also offer wheel speed ($PASCD) in the location component; needs `location_information_enabled`.
    pub vehicle_speed_enabled: bool,
    /// ChairPlay: false leaves route guidance out of the Bluetooth link's identification.
    pub bootstrap_route_guidance: bool,
    /// ChairPlay: declares the RouteGuidanceDisplayComponent and its messages; `for_wireless_link` sets it per link.
    pub route_guidance_enabled: bool,
    /// ChairPlay: false leaves 0x4300/0x4301 out on every link, as for an older iOS.
    pub car_play_availability_enabled: bool,
}

impl Iap2IdentificationConfig {
    pub const DEFAULT_LANGUAGE: &'static str = "en";
    pub const DEFAULT_EXTERNAL_ACCESSORY_PROTOCOL: &'static str = "com.shilapi.xcertplay";

    pub fn new(
        name: &str,
        model_identifier: &str,
        manufacturer: &str,
        serial_number: &str,
        firmware_version: &str,
        hardware_version: &str,
        car_play_usb_interface_number: u8,
    ) -> Self {
        Self {
            name: name.to_owned(),
            model_identifier: model_identifier.to_owned(),
            manufacturer: manufacturer.to_owned(),
            serial_number: serial_number.to_owned(),
            firmware_version: firmware_version.to_owned(),
            hardware_version: hardware_version.to_owned(),
            car_play_usb_interface_number,
            language: Self::DEFAULT_LANGUAGE.to_owned(),
            external_accessory_protocol: Self::DEFAULT_EXTERNAL_ACCESSORY_PROTOCOL.to_owned(),
            wireless: None,
            location_information_enabled: false,
            vehicle_status_enabled: false,
            charging_connectors: EvChargingConnectors::default(),
            vehicle_speed_enabled: false,
            bootstrap_route_guidance: true,
            route_guidance_enabled: true,
            car_play_availability_enabled: true,
        }
    }

    /// The Kotlin secondary constructor: wireless transport, USB interface 0.
    pub fn new_wireless(
        name: &str,
        model_identifier: &str,
        manufacturer: &str,
        serial_number: &str,
        firmware_version: &str,
        hardware_version: &str,
        wireless: Iap2WirelessIdentification,
    ) -> Self {
        Self {
            wireless: Some(wireless),
            ..Self::new(
                name,
                model_identifier,
                manufacturer,
                serial_number,
                firmware_version,
                hardware_version,
                0,
            )
        }
    }

    /// The checks of the Kotlin constructor.
    pub fn validate(&self) -> Result<(), Iap2Error> {
        let identity = [
            &self.name,
            &self.model_identifier,
            &self.manufacturer,
            &self.serial_number,
            &self.firmware_version,
            &self.hardware_version,
        ];
        if identity.iter().any(|value| value.trim().is_empty()) {
            return Err(Iap2Error::InvalidArgument(
                "Identification identity strings must not be blank".into(),
            ));
        }
        if self.language.trim().is_empty() {
            return Err(Iap2Error::InvalidArgument(
                "Identification language must not be blank".into(),
            ));
        }
        if self.external_accessory_protocol.trim().is_empty() {
            return Err(Iap2Error::InvalidArgument(
                "External accessory protocol must not be blank".into(),
            ));
        }
        let nul_terminated = identity
            .iter()
            .copied()
            .chain([&self.language, &self.external_accessory_protocol]);
        if nul_terminated.into_iter().any(|value| value.contains('\0')) {
            return Err(Iap2Error::InvalidArgument(
                "NUL-terminated identification strings must not contain U+0000".into(),
            ));
        }
        Ok(())
    }

    /// Identification for one wireless link: long-lived accessory data is not advertised on Bluetooth.
    pub fn for_wireless_link(&self, role: Iap2WirelessLinkRole, wireless: &Iap2WirelessIdentification) -> Self {
        let _ = (role, wireless);
        unimplemented!()
    }
}

/// The two iAP2 links of one wireless CarPlay connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Iap2WirelessLinkRole {
    /// Short-lived RFCOMM link used only to authenticate and hand the iPhone the Wi-Fi endpoint.
    BluetoothBootstrap,
    /// Long-lived iAP2 DataStream inside the active Wi-Fi AirPlay session.
    RuntimeTunnel,
}

/// Bounded diagnostic values from IdentificationRejected parameter 6 or 7, not negotiated features.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Iap2RejectedMessageList {
    pub message_ids: Vec<u16>,
    pub payload_count: usize,
    pub empty_payload_count: usize,
    pub malformed_payload_count: usize,
    pub omitted_message_count: usize,
}

fn hexadecimal_ids<'a>(ids: impl IntoIterator<Item = &'a u16>) -> String {
    let parts: Vec<String> = ids.into_iter().map(|id| format!("0x{id:04x}")).collect();
    format!("[{}]", parts.join(", "))
}

impl Iap2RejectedMessageList {
    pub fn diagnostic(&self) -> String {
        let distinct: BTreeSet<u16> = self.message_ids.iter().copied().collect();
        format!(
            "{} payloads={} empty={} malformed={} duplicateParameters={} duplicateRetainedIds={} omitted={}",
            hexadecimal_ids(&self.message_ids),
            self.payload_count,
            self.empty_payload_count,
            self.malformed_payload_count,
            self.payload_count > 1,
            self.message_ids.len() != distinct.len(),
            self.omitted_message_count,
        )
    }
}

/// Identification failures distinguished from the underlying iAP2 transport failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Iap2IdentificationError {
    Rejected {
        /// In wire order, without repeats.
        parameter_ids: Vec<u16>,
        unsupported_messages_sent: Option<Iap2RejectedMessageList>,
        unsupported_messages_received: Option<Iap2RejectedMessageList>,
    },
    UnexpectedMessage(u16),
}

impl std::fmt::Display for Iap2IdentificationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Rejected {
                parameter_ids,
                unsupported_messages_sent,
                unsupported_messages_received,
            } => {
                let sorted: BTreeSet<u16> = parameter_ids.iter().copied().collect();
                let describe = |list: &Option<Iap2RejectedMessageList>| {
                    list.as_ref()
                        .map_or_else(|| "absent".to_owned(), Iap2RejectedMessageList::diagnostic)
                };
                write!(
                    f,
                    "iAP2 identification rejected before MFi authentication; parameters {}; \
                     unsupported messages sent={} received={}",
                    hexadecimal_ids(&sorted),
                    describe(unsupported_messages_sent),
                    describe(unsupported_messages_received),
                )
            }
            Self::UnexpectedMessage(message_id) => {
                write!(f, "Unexpected iAP2 identification message 0x{message_id:04x}")
            }
        }
    }
}

impl std::error::Error for Iap2IdentificationError {}

/// Accessory-side wired or wireless identification over an already owned CSM session. It neither invokes
/// MFi nor starts any CarPlay, subscription, power, media or UI service.
pub struct Iap2IdentificationClient;

impl Iap2IdentificationClient {
    pub const START_IDENTIFICATION: u16 = 0x1d00;
    pub const IDENTIFICATION_INFORMATION: u16 = 0x1d01;
    pub const IDENTIFICATION_ACCEPTED: u16 = 0x1d02;
    pub const IDENTIFICATION_REJECTED: u16 = 0x1d03;
    pub const DEFAULT_TIMEOUT_MILLIS: u64 = 10_000;

    /// Waits for link negotiation, then completes the 1D00/1D01/1D02 exchange, retrying once without
    /// messages an older iOS rejects.
    pub fn identify(
        session: &dyn CsmSession,
        config: &Iap2IdentificationConfig,
        timeout_millis: u64,
        on_progress: &Diag,
    ) -> Result<(), Iap2Error> {
        let _ = (session, config, timeout_millis, on_progress);
        unimplemented!()
    }

    pub fn identification_information(
        config: &Iap2IdentificationConfig,
        rejected: &BTreeSet<u16>,
    ) -> Result<Iap2Frame, Iap2Error> {
        let _ = (config, rejected);
        unimplemented!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wireless_identification_validates_mac_and_ssid() {
        let wireless = Iap2WirelessIdentification::new("aa:BB:0c:dd:ee:01", "Car").unwrap();
        assert_eq!(wireless.bluetooth_mac_bytes(), [0xaa, 0xbb, 0x0c, 0xdd, 0xee, 0x01]);
        assert!(Iap2WirelessIdentification::new("aa:bb:cc:dd:ee", "Car").is_err());
        assert!(Iap2WirelessIdentification::new("aa-bb-cc-dd-ee-ff", "Car").is_err());
        assert!(Iap2WirelessIdentification::new("aa:bb:cc:dd:ee:fg", "Car").is_err());
        assert!(Iap2WirelessIdentification::new("aa:bb:cc:dd:ee:ff", " ").is_err());
        assert!(Iap2WirelessIdentification::new("aa:bb:cc:dd:ee:ff", "a\0b").is_err());
    }

    #[test]
    fn config_defaults_and_validation() {
        let config = Iap2IdentificationConfig::new("cars", "cars", "cars", "1", "1.0", "1.0", 2);
        assert_eq!(config.language, "en");
        assert_eq!(config.external_accessory_protocol, "com.shilapi.xcertplay");
        assert!(
            config.bootstrap_route_guidance && config.route_guidance_enabled && config.car_play_availability_enabled
        );
        assert_eq!(config.charging_connectors, EvChargingConnectors::Ccs2Type2);
        assert!(config.validate().is_ok());
        let blank = Iap2IdentificationConfig {
            serial_number: " ".into(),
            ..config.clone()
        };
        assert!(blank.validate().is_err());
        let nul = Iap2IdentificationConfig {
            language: "e\0n".into(),
            ..config
        };
        assert!(nul.validate().is_err());
    }

    #[test]
    fn rejection_messages_match_the_kotlin() {
        let error = Iap2IdentificationError::Rejected {
            parameter_ids: vec![7, 6],
            unsupported_messages_sent: None,
            unsupported_messages_received: Some(Iap2RejectedMessageList {
                message_ids: vec![0x4300, 0x4301, 0x4300],
                payload_count: 2,
                empty_payload_count: 0,
                malformed_payload_count: 1,
                omitted_message_count: 0,
            }),
        };
        assert_eq!(
            error.to_string(),
            "iAP2 identification rejected before MFi authentication; parameters [0x0006, 0x0007]; \
             unsupported messages sent=absent received=[0x4300, 0x4301, 0x4300] payloads=2 empty=0 malformed=1 \
             duplicateParameters=true duplicateRetainedIds=true omitted=0"
        );
        assert_eq!(
            Iap2IdentificationError::UnexpectedMessage(0xaa00).to_string(),
            "Unexpected iAP2 identification message 0xaa00"
        );
    }
}
