// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/airplay/MicrophonePacketizer.kt, com/shilapi/xcertplay/airplay/MicrophoneStart.kt).

use std::net::IpAddr;

use crate::AudioCodecKind;

/// Everything one captured microphone stream needs to send samples to the phone.
#[derive(Clone, PartialEq, Eq)]
pub struct MicrophoneConfig {
    pub audio_type: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub payload_type: i32,
    pub frame_millis: u32,
    pub host: IpAddr,
    pub port: u16,
    pub key: Vec<u8>,
    pub codec: AudioCodecKind,
    pub bitrate: Option<u32>,
    /// The CarPlay clock of an Opus stream; capture and encoding stay at 48 kHz.
    pub opus_clock_rate: u32,
}

impl MicrophoneConfig {
    pub const OPUS_CAPTURE_RATE: u32 = 48_000;
}

impl std::fmt::Debug for MicrophoneConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MicrophoneConfig")
            .field("audio_type", &self.audio_type)
            .field("sample_rate", &self.sample_rate)
            .field("channels", &self.channels)
            .field("payload_type", &self.payload_type)
            .field("frame_millis", &self.frame_millis)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("key", &"<redacted>")
            .field("codec", &self.codec)
            .field("bitrate", &self.bitrate)
            .field("opus_clock_rate", &self.opus_clock_rate)
            .finish()
    }
}
