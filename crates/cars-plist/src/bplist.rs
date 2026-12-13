// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/airplay/BplistCodec.kt).

use crate::{PlistError, Value};

pub fn decode(bytes: &[u8]) -> Result<Value, PlistError> {
    let _ = bytes;
    unimplemented!()
}

pub fn encode(root: &Value) -> Result<Vec<u8>, PlistError> {
    let _ = root;
    unimplemented!()
}
