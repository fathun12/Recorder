use std::path::Path;

use recorder_core::{
    mixer::{Mixer, Volume},
    settings::Settings,
};
use recorder_media::{
    Result,
    encode::{AudioEncoder, VideoEncoder},
    gpu::LatestFrame,
    output::{FileWriter, Track},
};

/// Encoder, mixer, dan file untuk satu rekaman.
pub struct Writer {
    video: VideoEncoder,
    audio: AudioEncoder,
    mixer: Mixer,
    file: FileWriter,
}

impl Writer {
    pub fn new(path: &Path, frame: &LatestFrame, settings: &Settings) -> Result<Self> {
        let video = VideoEncoder::new(frame, settings)?;
        let volumes = [settings.desktop, settings.mic];
        let audio = AudioEncoder::new()?;
        let file = FileWriter::new(path, &video, &audio)?;
        Ok(Self { video, audio, mixer: Mixer::new(volumes), file })
    }

    pub fn video(&mut self, pts: i64) -> Result<()> {
        self.video.encode(pts, |packet| self.file.write(Track::Video, packet))
    }

    pub fn audio(&mut self, source: usize, samples: &[f32]) -> Result<()> {
        let mixed = self.mixer.push(source, samples);
        self.audio.encode(&mixed, |packet| self.file.write(Track::Audio, packet))
    }

    pub fn set_volume(&mut self, source: usize, volume: Volume) {
        self.mixer.set_volume(source, volume);
    }

    pub fn finish(mut self) -> Result<()> {
        let rest = self.mixer.flush();
        self.audio.encode(&rest, |packet| self.file.write(Track::Audio, packet))?;
        self.video.finish(|packet| self.file.write(Track::Video, packet))?;
        self.audio.finish(|packet| self.file.write(Track::Audio, packet))?;
        self.file.finish()
    }
}