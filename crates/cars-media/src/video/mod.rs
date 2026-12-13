// SPDX-License-Identifier: GPL-3.0-only
// Derived from ChairPlay (io/github/numberonebot/chairplay/media/VideoDecoder.kt).

#[cfg(feature = "ffmpeg")]
pub mod ffmpeg;
pub mod nal;
pub mod openh264;
pub mod screens;

use cars_airplay::VideoCodec;

use crate::MediaError;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PixelFormat {
    I420,
    Nv12,
    Rgba,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    pub format: PixelFormat,
    pub planes: Vec<Vec<u8>>,
    pub strides: Vec<usize>,
    pub sender_nanos: u64,
}

pub trait VideoDecoder: Send {
    fn configure(&mut self, codec: VideoCodec, annex_b_parameter_sets: &[u8]) -> Result<(), MediaError>;
    fn decode(&mut self, annex_b: &[u8]) -> Result<Vec<VideoFrame>, MediaError>;
}
