// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/airplay/PairVerify.kt).

use std::sync::Arc;

use cars_core::bytes::concat_bytes;
use cars_crypto::{
    RandomSource, chacha_open, chacha_seal, ed25519_sign, ed25519_verify, hkdf_sha512, nonce_label, x25519_generate,
    x25519_shared,
};

use super::tlv8::*;
use crate::{AirPlayIdentity, PairingStore};

const VERIFY_ENCRYPT_SALT: &[u8] = b"Pair-Verify-Encrypt-Salt";
const VERIFY_ENCRYPT_INFO: &[u8] = b"Pair-Verify-Encrypt-Info";
const CONTROL_SALT: &[u8] = b"Control-Salt";
const CONTROL_READ_KEY_INFO: &[u8] = b"Control-Read-Encryption-Key";
const CONTROL_WRITE_KEY_INFO: &[u8] = b"Control-Write-Encryption-Key";
const MSG02: &str = "PV-Msg02";
const MSG03: &str = "PV-Msg03";

pub struct ControlKeys {
    pub read_key: Vec<u8>,
    pub write_key: Vec<u8>,
}

struct Exchange {
    ephemeral_public_key: [u8; 32],
    client_ephemeral_public_key: Vec<u8>,
    shared_secret: [u8; 32],
    encryption_key: Vec<u8>,
}

pub struct PairVerify {
    identity: AirPlayIdentity,
    pairings: Arc<PairingStore>,
    rng: Arc<dyn RandomSource>,
    exchange: Option<Exchange>,
    keys: Option<ControlKeys>,
    controller_id: Option<String>,
}

impl PairVerify {
    pub fn new(identity: AirPlayIdentity, pairings: Arc<PairingStore>, rng: Arc<dyn RandomSource>) -> Self {
        Self {
            identity,
            pairings,
            rng,
            exchange: None,
            keys: None,
            controller_id: None,
        }
    }

    pub fn is_verified(&self) -> bool {
        self.keys.is_some()
    }

    pub fn verified_controller_id(&self) -> Option<&str> {
        self.controller_id.as_deref()
    }

    pub fn control_keys(&self) -> Option<&ControlKeys> {
        self.keys.as_ref()
    }

    pub fn shared(&self) -> Option<&[u8; 32]> {
        self.exchange.as_ref().map(|exchange| &exchange.shared_secret)
    }

    pub fn handle(&mut self, body: &[u8]) -> Vec<u8> {
        let tlv = Tlv8Codec::decode(body);
        match state(&tlv) {
            1 => self.m2(&tlv),
            3 => self.m4(&tlv).unwrap_or_else(|| err(4)),
            other => err(other),
        }
    }

    fn m2(&mut self, tlv: &Tlv8Map) -> Vec<u8> {
        let Some(client) = tlv.get(&TYPE_PUBLIC_KEY) else {
            return err(2);
        };
        let pair = x25519_generate(self.rng.as_ref());
        let Some(peer) = client.first_chunk::<32>() else {
            return err(1);
        };
        let shared = x25519_shared(&pair.private_key, peer);
        if shared == [0; 32] {
            return err(1);
        }
        let encryption_key = hkdf_sha512(&shared, VERIFY_ENCRYPT_SALT, VERIFY_ENCRYPT_INFO, 32);
        let accessory_id = self.identity.pairing_id.as_bytes();
        let signed = concat_bytes(&[&pair.public_key, accessory_id, client]);
        let signature = ed25519_sign(&self.identity.private_key, &signed);
        let sub = Tlv8Codec::encode(&[(TYPE_IDENTIFIER, accessory_id), (TYPE_SIGNATURE, &signature)]);
        let sealed = chacha_seal(&encryption_key, &nonce_label(MSG02), &sub, &[]);
        self.exchange = Some(Exchange {
            ephemeral_public_key: pair.public_key,
            client_ephemeral_public_key: client.clone(),
            shared_secret: shared,
            encryption_key,
        });
        Tlv8Codec::encode(&[
            (TYPE_STATE, &[2]),
            (TYPE_PUBLIC_KEY, &pair.public_key),
            (TYPE_ENCRYPTED_DATA, &sealed),
        ])
    }

    fn m4(&mut self, tlv: &Tlv8Map) -> Option<Vec<u8>> {
        let encrypted = tlv.get(&TYPE_ENCRYPTED_DATA)?;
        let exchange = self.exchange.as_ref()?;
        let Ok(plaintext) = chacha_open(&exchange.encryption_key, &nonce_label(MSG03), encrypted, &[]) else {
            return Some(err(3));
        };
        let sub = Tlv8Codec::decode(&plaintext);
        let controller_id = sub.get(&TYPE_IDENTIFIER)?;
        let controller_signature = sub.get(&TYPE_SIGNATURE)?;
        let identifier = String::from_utf8_lossy(controller_id);
        let controller_ltpk = self.pairings.get(&identifier)?;
        let signature_data = concat_bytes(&[
            &exchange.client_ephemeral_public_key,
            controller_id,
            &exchange.ephemeral_public_key,
        ]);
        if !ed25519_verify(&controller_ltpk, &signature_data, controller_signature) {
            return None;
        }

        self.keys = Some(ControlKeys {
            read_key: hkdf_sha512(&exchange.shared_secret, CONTROL_SALT, CONTROL_WRITE_KEY_INFO, 32),
            write_key: hkdf_sha512(&exchange.shared_secret, CONTROL_SALT, CONTROL_READ_KEY_INFO, 32),
        });
        self.controller_id = Some(identifier.into_owned());
        Some(Tlv8Codec::encode(&[(TYPE_STATE, &[4])]))
    }
}
