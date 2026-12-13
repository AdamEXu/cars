// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/mfi/MfiAuthenticationClient.kt).

use crate::{I2cTransport, MfiAuthenticator, MfiError};

/// Blocking register client for one MFi authentication coprocessor.
pub struct MfiAuthenticationClient<T: I2cTransport> {
    transport: T,
    address_7bit: u8,
}

impl<T: I2cTransport> MfiAuthenticationClient<T> {
    pub fn new(transport: T, address_7bit: u8) -> Result<Self, MfiError> {
        let _ = (transport, address_7bit);
        unimplemented!()
    }

    pub fn address_7bit(&self) -> u8 {
        self.address_7bit
    }
}

impl<T: I2cTransport> MfiAuthenticator for MfiAuthenticationClient<T> {
    fn protocol_major(&self) -> Result<u8, MfiError> {
        let _ = &self.transport;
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
