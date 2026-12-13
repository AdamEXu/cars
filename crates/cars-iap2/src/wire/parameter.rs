// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/iap2/wire/Iap2Wire.kt).

use crate::Iap2Error;

const MAX_PARAM_BYTES: usize = 0xffff;
const MAX_FRAME_BYTES: usize = 0xffff;
const FRAME_HEADER_BYTES: usize = 6;
const MAX_BODY_BYTES: usize = MAX_FRAME_BYTES - FRAME_HEADER_BYTES;

/// An iAP2 CSM body parameter: `u16 length | u16 parameterId | payload`.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Iap2Parameter {
    id: u16,
    payload: Vec<u8>,
}

impl Iap2Parameter {
    pub const HEADER_BYTES: usize = 4;

    pub fn new(id: u16, payload: Vec<u8>) -> Result<Self, Iap2Error> {
        let limit = MAX_PARAM_BYTES - Self::HEADER_BYTES;
        if payload.len() > limit {
            return Err(Iap2Error::InvalidArgument(format!(
                "CSM parameter payload exceeds {limit} bytes"
            )));
        }
        Ok(Self { id, payload })
    }

    pub fn id(&self) -> u16 {
        self.id
    }

    /// The payload, excluding the parameter header.
    pub fn payload(&self) -> &[u8] {
        &self.payload
    }
}

impl std::fmt::Debug for Iap2Parameter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Iap2Parameter(id=0x{:04x}, payload={} bytes)",
            self.id,
            self.payload.len()
        )
    }
}

/// An ordered CSM parameter collection; repeated ids keep wire order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Iap2ParameterList {
    parameters: Vec<Iap2Parameter>,
}

impl Iap2ParameterList {
    pub fn of(parameters: Vec<Iap2Parameter>) -> Self {
        Self { parameters }
    }

    pub fn len(&self) -> usize {
        self.parameters.len()
    }

    pub fn is_empty(&self) -> bool {
        self.parameters.is_empty()
    }

    pub fn as_slice(&self) -> &[Iap2Parameter] {
        &self.parameters
    }

    pub fn get(&self, index: usize) -> Option<&Iap2Parameter> {
        self.parameters.get(index)
    }

    pub fn has(&self, id: u16) -> bool {
        self.parameters.iter().any(|parameter| parameter.id == id)
    }

    pub fn first(&self, id: u16) -> Option<&Iap2Parameter> {
        self.parameters.iter().find(|parameter| parameter.id == id)
    }

    pub fn all(&self, id: u16) -> Vec<&Iap2Parameter> {
        self.parameters.iter().filter(|parameter| parameter.id == id).collect()
    }

    pub fn encode(&self) -> Result<Vec<u8>, Iap2Error> {
        unimplemented!()
    }

    /// Parses a complete body and rejects truncated headers, invalid lengths and trailing bytes.
    pub fn parse(encoded: &[u8]) -> Result<Self, Iap2Error> {
        let _ = encoded;
        unimplemented!()
    }
}

/// One decoded iAP2 Control Session Message (CSM).
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Iap2Frame {
    message_id: u16,
    payload: Vec<u8>,
}

impl Iap2Frame {
    pub fn new(message_id: u16, payload: Vec<u8>) -> Result<Self, Iap2Error> {
        if payload.len() > MAX_BODY_BYTES {
            return Err(Iap2Error::InvalidArgument(format!(
                "CSM payload exceeds {MAX_BODY_BYTES} bytes"
            )));
        }
        Ok(Self { message_id, payload })
    }

    pub fn message_id(&self) -> u16 {
        self.message_id
    }

    /// The body, excluding the CSM header.
    pub fn payload(&self) -> &[u8] {
        &self.payload
    }

    pub fn body(&self) -> Result<Iap2ParameterList, Iap2Error> {
        Iap2ParameterList::parse(&self.payload)
    }

    /// The frame's complete six-byte-header CSM encoding.
    pub fn encoded_frame(&self) -> Result<Vec<u8>, Iap2Error> {
        unimplemented!()
    }
}

impl std::fmt::Debug for Iap2Frame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Iap2Frame(messageId=0x{:04x}, payload={} bytes)",
            self.message_id,
            self.payload.len()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_and_parameter_limits() {
        assert!(Iap2Frame::new(0x1d00, vec![0; MAX_BODY_BYTES]).is_ok());
        assert!(Iap2Frame::new(0x1d00, vec![0; MAX_BODY_BYTES + 1]).is_err());
        assert!(Iap2Parameter::new(1, vec![0; MAX_PARAM_BYTES - 4]).is_ok());
        assert!(Iap2Parameter::new(1, vec![0; MAX_PARAM_BYTES - 3]).is_err());
        assert_eq!(
            format!("{:?}", Iap2Frame::new(0x1d00, vec![1, 2]).unwrap()),
            "Iap2Frame(messageId=0x1d00, payload=2 bytes)"
        );
    }
}
