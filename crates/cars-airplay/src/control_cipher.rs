// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/airplay/ControlCipher.kt).

use cars_crypto::{chacha_open, chacha_seal, nonce64};

use crate::AirPlayError;

const HEADER_SIZE: usize = 2;
const TAG_SIZE: usize = 16;
const MAX_PAYLOAD: usize = 0x4000;

pub struct ControlCipher {
    read_key: Vec<u8>,
    write_key: Vec<u8>,
    read_counter: u64,
    write_counter: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decrypted {
    pub data: Vec<u8>,
    pub rest: Vec<u8>,
}

impl ControlCipher {
    pub fn new(read_key: impl Into<Vec<u8>>, write_key: impl Into<Vec<u8>>) -> Self {
        Self {
            read_key: read_key.into(),
            write_key: write_key.into(),
            read_counter: 0,
            write_counter: 0,
        }
    }

    pub fn decrypt(&mut self, buffer: &[u8]) -> Result<Decrypted, AirPlayError> {
        let mut output = Vec::new();
        let mut offset = 0;
        while buffer.len() - offset >= HEADER_SIZE {
            let length = usize::from(u16::from_le_bytes([buffer[offset], buffer[offset + 1]]));
            let Some(frame_end) = offset
                .checked_add(HEADER_SIZE)
                .and_then(|end| end.checked_add(length))
                .and_then(|end| end.checked_add(TAG_SIZE))
            else {
                break;
            };
            if buffer.len() < frame_end {
                break;
            }
            let aad = &buffer[offset..offset + HEADER_SIZE];
            let ciphertext_and_tag = &buffer[offset + HEADER_SIZE..frame_end];
            output.extend_from_slice(&chacha_open(
                &self.read_key,
                &nonce64(self.read_counter),
                ciphertext_and_tag,
                aad,
            )?);
            self.read_counter = self.read_counter.wrapping_add(1);
            offset = frame_end;
        }
        Ok(Decrypted {
            data: output,
            rest: buffer[offset..].to_vec(),
        })
    }

    pub fn encrypt(&mut self, plaintext: &[u8]) -> Vec<u8> {
        let mut output = Vec::new();
        let mut offset = 0;
        loop {
            let end = (offset + MAX_PAYLOAD).min(plaintext.len());
            let chunk = &plaintext[offset..end];
            let header = [(chunk.len() & 0xff) as u8, ((chunk.len() >> 8) & 0xff) as u8];
            output.extend_from_slice(&header);
            output.extend_from_slice(&chacha_seal(
                &self.write_key,
                &nonce64(self.write_counter),
                chunk,
                &header,
            ));
            self.write_counter = self.write_counter.wrapping_add(1);
            offset += MAX_PAYLOAD;
            if offset >= plaintext.len() {
                break;
            }
        }
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_across_a_chunk_boundary() {
        let key = [7; 32];
        let mut cipher = ControlCipher::new(key, key);
        let plaintext: Vec<u8> = (0..MAX_PAYLOAD + 17).map(|index| index as u8).collect();

        let encrypted = cipher.encrypt(&plaintext);
        assert_eq!(&encrypted[..2], &[0x00, 0x40]);
        let second_header = HEADER_SIZE + MAX_PAYLOAD + TAG_SIZE;
        assert_eq!(&encrypted[second_header..second_header + 2], &[17, 0]);

        let decrypted = cipher.decrypt(&encrypted).unwrap();
        assert_eq!(decrypted.data, plaintext);
        assert!(decrypted.rest.is_empty());
    }

    #[test]
    fn decrypts_frames_split_across_reads() {
        let key = [3; 32];
        let mut cipher = ControlCipher::new(key, key);
        let encrypted = cipher.encrypt(b"split frame");
        let split = 5;

        let first = cipher.decrypt(&encrypted[..split]).unwrap();
        assert!(first.data.is_empty());
        assert_eq!(first.rest, encrypted[..split]);
        let mut combined = first.rest;
        combined.extend_from_slice(&encrypted[split..]);
        let second = cipher.decrypt(&combined).unwrap();
        assert_eq!(second.data, b"split frame");
        assert!(second.rest.is_empty());
    }

    #[test]
    fn a_tampered_tag_fails() {
        let key = [9; 32];
        let mut cipher = ControlCipher::new(key, key);
        let mut encrypted = cipher.encrypt(b"authenticated");
        let last = encrypted.len() - 1;
        encrypted[last] ^= 1;

        let error = cipher.decrypt(&encrypted).unwrap_err();
        assert_eq!(error.to_string(), "mac check in ChaCha20Poly1305 failed");
    }
}
