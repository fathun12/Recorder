use std::path::Path;

use recorder_core::{
    clock::SAMPLE_RATE,
    mixer::{Mixer, Volume},
    replay::{Entry, Replay},
    settings::Settings,
};
use recorder_media::{
    Result,
    encode::{AudioEncoder, VideoEncoder},
    gpu::LatestFrame,
    output::{FileWriter, Packet, Track},
};

const AUDIO_RATE: i64 = SAMPLE_RATE as i64;

/// Tujuan paket hasil encode: file (kalau merekam) dan/atau replay buffer.
struct Sink {
    file: Option<FileWriter>,
    replay: Option<Replay<Packet>>,
}

impl Sink {
    /// `rate` = satuan time base encoder per detik (fps untuk video, sample rate untuk audio).
    fn store(&mut self, track: Track, rate: i64, packet: Packet) -> Result<()> {
        if let Some(replay) = &mut self.replay {
            replay.push(Entry {
                video: matches!(track, Track::Video),
                key: packet.is_key(),
                micros: packet.pts().unwrap_or(0) * 1_000_000 / rate,
                item: packet.clone(),
            });
        }
        match &mut self.file {
            Some(file) => file.write(track, packet),
            None => Ok(()),
        }
    }
}

/// Encoder, mixer, file, dan replay buffer untuk satu sesi.
pub struct Writer {
    video: VideoEncoder,
    audio: AudioEncoder,
    mixer: Mixer,
    sink: Sink,
    fps: i64,
}

impl Writer {
    /// `path` kosong berarti hanya replay buffer, tanpa file.
    pub fn new(path: Option<&Path>, frame: &LatestFrame, settings: &Settings) -> Result<Self> {
        let video = VideoEncoder::new(frame, settings)?;
        let audio = AudioEncoder::new()?;
        let file = path.map(|path| FileWriter::new(path, &video, &audio)).transpose()?;
        let replay = (settings.replay > 0).then(|| Replay::new(settings.replay));
        Ok(Self {
            video,
            audio,
            mixer: Mixer::new([settings.desktop, settings.mic]),
            sink: Sink { file, replay },
            fps: settings.fps as i64,
        })
    }

    pub fn video(&mut self, pts: i64) -> Result<()> {
        self.video.encode(pts, |packet| self.sink.store(Track::Video, self.fps, packet))
    }

    pub fn audio(&mut self, source: usize, samples: &[f32]) -> Result<()> {
        let mixed = self.mixer.push(source, samples);
        self.audio.encode(&mixed, |packet| self.sink.store(Track::Audio, AUDIO_RATE, packet))
    }

    pub fn set_volume(&mut self, source: usize, volume: Volume) {
        self.mixer.set_volume(source, volume);
    }

    /// Menulis isi replay buffer ke MKV baru; waktu digeser agar klip mulai dari nol.
    pub fn save_replay(&self, path: &Path) -> Result<()> {
        let replay = self.sink.replay.as_ref().ok_or("replay buffer is off")?;
        let first = replay.clip().next().ok_or("replay buffer is empty")?;
        let video_start = first.item.pts().unwrap_or(0);
        let audio_start = video_start * AUDIO_RATE / self.fps;
        let mut file = FileWriter::new(path, &self.video, &self.audio)?;
        for entry in replay.clip() {
            let (track, start, floor) = if entry.video {
                (Track::Video, video_start, i64::MIN)
            } else {
                (Track::Audio, audio_start, 0)
            };
            let mut packet = entry.item.clone();
            packet.set_pts(packet.pts().map(|pts| (pts - start).max(0)));
            // DTS video boleh negatif (B-frame); audio dijaga tidak di bawah nol.
            packet.set_dts(packet.dts().map(|dts| (dts - start).max(floor)));
            file.write(track, packet)?;
        }
        file.finish()
    }

    pub fn finish(mut self) -> Result<()> {
        let rest = self.mixer.flush();
        self.audio.encode(&rest, |packet| self.sink.store(Track::Audio, AUDIO_RATE, packet))?;
        self.video.finish(|packet| self.sink.store(Track::Video, self.fps, packet))?;
        self.audio.finish(|packet| self.sink.store(Track::Audio, AUDIO_RATE, packet))?;
        match self.sink.file.take() {
            Some(file) => file.finish(),
            None => Ok(()),
        }
    }
}