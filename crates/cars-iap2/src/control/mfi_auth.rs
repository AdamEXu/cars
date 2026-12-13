// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/mfi/Iap2MfiAuthenticationClient.kt).

use std::sync::Arc;

use cars_core::Diag;
use cars_mfi::{DEFAULT_MAXIMUM_CERTIFICATE_OUTPUT_LENGTH, MfiAuthenticator};

use crate::{CsmSession, Iap2Error};

/// The accessory side of iAP2 authentication (0xAA00..0xAA05).
pub struct Iap2MfiAuthenticationClient {
    authentication: Arc<dyn MfiAuthenticator>,
    maximum_certificate_length: usize,
}

impl Iap2MfiAuthenticationClient {
    pub fn new(authentication: Arc<dyn MfiAuthenticator>) -> Self {
        Self {
            authentication,
            maximum_certificate_length: DEFAULT_MAXIMUM_CERTIFICATE_OUTPUT_LENGTH,
        }
    }

    pub fn with_maximum_certificate_length(
        authentication: Arc<dyn MfiAuthenticator>,
        maximum_certificate_length: usize,
    ) -> Result<Self, Iap2Error> {
        let _ = (authentication, maximum_certificate_length);
        unimplemented!()
    }

    pub fn run(&self, session: &dyn CsmSession, timeout_millis: u64, on_progress: &Diag) -> Result<(), Iap2Error> {
        let _ = (
            &self.authentication,
            self.maximum_certificate_length,
            session,
            timeout_millis,
            on_progress,
        );
        unimplemented!()
    }
}
