// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/airplay/AudioStream.kt).

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AudioCodecKind {
    AacLc,
    Opus,
    Lpcm,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AudioFormat {
    pub codec: AudioCodecKind,
    pub sample_rate: u32,
    pub channels: u16,
    pub payload_type: i32,
    pub audio_type: String,
    /// The rate of the stream's RTP timestamps. Opus always decodes at 48 kHz, but audioFormat 0x10000000
    /// and 0x20000000 count at 16 and 24 kHz.
    pub rtp_clock_rate: u32,
}

impl AudioFormat {
    /// The Kotlin defaults: audio type "media", RTP clock at the sample rate.
    pub fn new(codec: AudioCodecKind, sample_rate: u32, channels: u16, payload_type: i32) -> Self {
        Self {
            codec,
            sample_rate,
            channels,
            payload_type,
            audio_type: "media".to_owned(),
            rtp_clock_rate: sample_rate,
        }
    }
}
