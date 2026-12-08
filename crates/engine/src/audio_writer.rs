use std::path::Path;

use recorder_core::{
    mixer::{Mixer, Volume},
    settings::Settings,
};
use recorder_media::{
    Result,
    encode::AudioEncoder,
    output::{Header, Muxer, Track},
};

/// Menulis rekaman audio saja: track campuran plus satu track per sumber, tanpa video.
pub struct AudioWriter {
    file: Muxer,
    mixed: AudioEncoder,
    tracks: Vec<AudioEncoder>,
    mixer: Mixer,
    volumes: Vec<Volume>,
}

impl AudioWriter {
    pub fn new(path: &Path, settings: &Settings) -> Result<Self> {
        let mixed = AudioEncoder::new()?;
        let tracks =
            settings.audio.iter().map(|_| AudioEncoder::new()).collect::<Result<Vec<_>>>()?;
        let all: Vec<&AudioEncoder> = std::iter::once(&mixed).chain(&tracks).collect();
        let file = Muxer::file(path, &Header::audio(&all)?)?;
        let volumes: Vec<Volume> = settings.audio.iter().map(|config| config.volume).collect();
        Ok(Self { file, mixed, tracks, mixer: Mixer::new(&volumes), volumes })
    }

    pub fn audio(&mut self, source: usize, samples: &[f32]) -> Result<()> {
        let file = &mut self.file;
        let mixed = self.mixer.push(source, samples);
        self.mixed.encode(&mixed, |packet| file.write(Track::Audio, packet))?;
        // Track sumber ini sendiri: volumenya ikut berlaku, tetapi tidak dicampur sumber lain.
        let gain = self.volumes[source].factor();
        let own: Vec<f32> = samples.iter().map(|sample| (sample * gain).clamp(-1.0, 1.0)).collect();
        self.tracks[source].encode(&own, |packet| file.write(Track::Source(source), packet))
    }

    pub fn set_volume(&mut self, source: usize, volume: Volume) {
        self.mixer.set_volume(source, volume);
        self.volumes[source] = volume;
    }

    pub fn finish(mut self) -> Result<()> {
        let rest = self.mixer.flush();
        let file = &mut self.file;
        self.mixed.encode(&rest, |packet| file.write(Track::Audio, packet))?;
        self.mixed.finish(|packet| file.write(Track::Audio, packet))?;
        for (source, track) in self.tracks.iter_mut().enumerate() {
            track.finish(|packet| file.write(Track::Source(source), packet))?;
        }
        self.file.finish()
    }
}