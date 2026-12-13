// SPDX-License-Identifier: GPL-3.0-only
// Derived from ChairPlay (io/github/numberonebot/chairplay/carplay/CarPlayMediaSink.kt).

use std::sync::Arc;

use cars_airplay::MediaSink;
use cars_core::Diag;

use crate::{MicrophoneSource, PcmLineFactory, VideoOutput};

/// The cars_airplay::MediaSink that decodes video to a VideoOutput and plays audio on PCM lines.
pub struct CarPlayMediaSink {
    _private: (),
}

impl CarPlayMediaSink {
    pub fn new(
        video: Arc<dyn VideoOutput>,
        lines: Arc<dyn PcmLineFactory>,
        microphone: Option<Arc<dyn MicrophoneSource>>,
        log: Diag,
    ) -> Arc<Self> {
        let _ = (video, lines, microphone, log);
        unimplemented!()
    }
}

impl MediaSink for CarPlayMediaSink {}
