// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/mfi/LocalMfiAuthenticationClient.kt) and ChairPlay (io/github/numberonebot/chairplay/session/WirelessParts.kt).

use std::path::Path;
use std::sync::Arc;

use crate::{MfiAuthenticator, MfiError};

/// MFi identity from key files: a PKCS#8 P-256 private key and its accessory certificate.
pub struct LocalMfiAuthenticationClient {
    _private: (),
}

impl LocalMfiAuthenticationClient {
    pub fn load_dir(directory: &Path, on_signature: Arc<dyn Fn(usize) + Send + Sync>) -> Result<Self, MfiError> {
        let _ = (directory, on_signature);
        unimplemented!()
    }

    pub fn load(
        encoded_key_pkcs8: &[u8],
        certificate: &[u8],
        on_signature: Arc<dyn Fn(usize) + Send + Sync>,
    ) -> Result<Self, MfiError> {
        let _ = (encoded_key_pkcs8, certificate, on_signature);
        unimplemented!()
    }
}

impl MfiAuthenticator for LocalMfiAuthenticationClient {
    fn protocol_major(&self) -> Result<u8, MfiError> {
        unimplemented!()
    }

    fn read_certificate(&self, maximum_output_length: usize) -> Result<Vec<u8>, MfiError> {
        let _ = maximum_output_length;
        unimplemented!()
    }

    fn sign_challenge(&self, challenge: &[u8]) -> Result<Vec<u8>, MfiError> {
        let _ = challenge;
        unimplemented!()
    }
}
