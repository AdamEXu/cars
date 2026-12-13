// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/transport/LockdownPairRecord.kt).

use crate::UsbError;

/// The host's Lockdown pairing with one iPhone: identities and PEM key material.
#[derive(Clone, PartialEq, Eq)]
pub struct LockdownPairRecord {
    host_id: String,
    system_buid: String,
    wifi_mac_address: String,
    device_public_key_pem: Vec<u8>,
    device_certificate_pem: Vec<u8>,
    host_private_key_pem: Vec<u8>,
    host_certificate_pem: Vec<u8>,
    root_private_key_pem: Vec<u8>,
    root_certificate_pem: Vec<u8>,
}

impl LockdownPairRecord {
    /// Rebuilds a record from previously persisted material.
    pub fn restore(
        host_id: &str,
        system_buid: &str,
        wifi_mac_address: &str,
        device_public_key_pem: &[u8],
        device_certificate_pem: &[u8],
        host_private_key_pem: &[u8],
        host_certificate_pem: &[u8],
        root_private_key_pem: &[u8],
        root_certificate_pem: &[u8],
    ) -> Result<Self, UsbError> {
        if host_id.trim().is_empty() {
            return Err(UsbError::InvalidArgument("hostId must not be blank".into()));
        }
        if system_buid.trim().is_empty() {
            return Err(UsbError::InvalidArgument("systemBuid must not be blank".into()));
        }
        if wifi_mac_address.trim().is_empty() {
            return Err(UsbError::InvalidArgument("wifiMacAddress must not be blank".into()));
        }
        let material = [
            device_public_key_pem,
            device_certificate_pem,
            host_private_key_pem,
            host_certificate_pem,
            root_private_key_pem,
            root_certificate_pem,
        ];
        if material.iter().any(|pem| pem.is_empty()) {
            return Err(UsbError::InvalidArgument("PEM material must not be empty".into()));
        }
        Ok(Self {
            host_id: host_id.to_owned(),
            system_buid: system_buid.to_owned(),
            wifi_mac_address: wifi_mac_address.to_owned(),
            device_public_key_pem: device_public_key_pem.to_vec(),
            device_certificate_pem: device_certificate_pem.to_vec(),
            host_private_key_pem: host_private_key_pem.to_vec(),
            host_certificate_pem: host_certificate_pem.to_vec(),
            root_private_key_pem: root_private_key_pem.to_vec(),
            root_certificate_pem: root_certificate_pem.to_vec(),
        })
    }

    pub fn host_id(&self) -> &str {
        &self.host_id
    }

    pub fn system_buid(&self) -> &str {
        &self.system_buid
    }

    pub fn wifi_mac_address(&self) -> &str {
        &self.wifi_mac_address
    }

    pub fn device_public_key_pem(&self) -> &[u8] {
        &self.device_public_key_pem
    }

    pub fn device_certificate_pem(&self) -> &[u8] {
        &self.device_certificate_pem
    }

    pub fn host_private_key_pem(&self) -> &[u8] {
        &self.host_private_key_pem
    }

    pub fn host_certificate_pem(&self) -> &[u8] {
        &self.host_certificate_pem
    }

    pub fn root_private_key_pem(&self) -> &[u8] {
        &self.root_private_key_pem
    }

    pub fn root_certificate_pem(&self) -> &[u8] {
        &self.root_certificate_pem
    }
}

impl std::fmt::Debug for LockdownPairRecord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LockdownPairRecord(redacted)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn restore(host_id: &str, pem: &[u8]) -> Result<LockdownPairRecord, UsbError> {
        LockdownPairRecord::restore(host_id, "BUID", "aa:bb:cc:dd:ee:ff", pem, pem, pem, pem, pem, pem)
    }

    #[test]
    fn restore_validates_and_redacts() {
        let record = restore("HOST", b"pem").unwrap();
        assert_eq!(record.host_id(), "HOST");
        assert_eq!(record.root_certificate_pem(), b"pem");
        assert_eq!(format!("{record:?}"), "LockdownPairRecord(redacted)");
        assert_eq!(
            restore(" ", b"pem").unwrap_err().to_string(),
            "hostId must not be blank"
        );
        assert_eq!(
            restore("HOST", b"").unwrap_err().to_string(),
            "PEM material must not be empty"
        );
    }
}
