use std::path::Path;

use recorder_core::{
    clock::SAMPLE_RATE,
    command::Event,
    mixer::{Mixer, Volume},
    replay::{Entry, Replay},
    settings::Settings,
};
use recorder_media::{
    Result,
    encode::{AudioEncoder, Rate, VideoEncoder},
    gpu::LatestFrame,
    output::{Header, Muxer, Packet, Track},
};

use crate::stream::Stream;

const AUDIO_RATE: i64 = SAMPLE_RATE as i64;

/// Tujuan paket hasil encode: file, replay buffer, dan/atau siaran.
struct Sink {
    file: Option<Muxer>,
    replay: Option<Replay<Packet>>,
    stream: Option<Stream>,
}

impl Sink {
    /// `rate` = satuan time base encoder per detik (fps untuk video, sample rate untuk audio).
    fn store(&mut self, track: Track, rate: i64, packet: Packet) -> Result<()> {
        // Replay dan siaran hanya memakai video dan track campuran, bukan track per sumber.
        let own = matches!(track, Track::Source(_));
        if let Some(replay) = self.replay.as_mut().filter(|_| !own) {
            replay.push(Entry {
                video: matches!(track, Track::Video),
                key: packet.is_key(),
                micros: packet.pts().unwrap_or(0) * 1_000_000 / rate,
                item: packet.clone(),
            });
        }
        // Audio dipakai bersama; video siaran punya encoder sendiri (send_video).
        if let (Track::Audio, Some(stream)) = (track, &mut self.stream) {
            stream.send(track, packet.clone());
        }
        match &mut self.file {
            Some(file) => file.write(track, packet),
            None => Ok(()),
        }
    }

    fn send_video(&mut self, packet: Packet) -> Result<()> {
        if let Some(stream) = &mut self.stream {
            stream.send(Track::Video, packet);
        }
        Ok(())
    }
}

/// Encoder, mixer, file, replay buffer, dan siaran untuk satu sesi.
pub struct Writer {
    video: VideoEncoder,
    /// Encoder CBR terpisah untuk siaran (hanya kalau siaran aktif).
    broadcast: Option<VideoEncoder>,
    /// Track campuran semua sumber.
    audio: AudioEncoder,
    /// Satu encoder per sumber audio, untuk track terpisah di file.
    tracks: Vec<AudioEncoder>,
    mixer: Mixer,
    volumes: Vec<Volume>,
    sink: Sink,
    fps: i64,
}

impl Writer {
    /// `path` kosong berarti tanpa file (replay buffer dan/atau siaran saja).
    pub fn new(path: Option<&Path>, frame: &LatestFrame, settings: &Settings) -> Result<Self> {
        let address = settings.stream_address()?;
        let video = VideoEncoder::new(frame, settings, Rate::Quality(settings.quality))?;
        let audio = AudioEncoder::new()?;
        let tracks = settings.audio.iter().map(|_| AudioEncoder::new()).collect::<Result<Vec<_>>>()?;
        // File: video, track campuran, lalu satu track per sumber.
        let all: Vec<&AudioEncoder> = std::iter::once(&audio).chain(&tracks).collect();
        let file = path.map(|path| Muxer::file(path, &Header::new(&video, &all)?)).transpose()?;
        let replay = (settings.replay > 0).then(|| Replay::new(settings.replay));

        let (broadcast, stream) = match address {
            Some(address) => {
                // Siaran selalu H.264: FLV/RTMP belum umum menerima HEVC.
                let live = Settings { hevc: false, ..settings.clone() };
                let encoder = VideoEncoder::new(frame, &live, Rate::Constant(settings.stream_kbps))?;
                let stream = Stream::start(address, Header::new(&encoder, &[&audio])?);
                (Some(encoder), Some(stream))
            }
            None => (None, None),
        };
        let volumes: Vec<Volume> = settings.audio.iter().map(|config| config.volume).collect();
        Ok(Self {
            video,
            broadcast,
            audio,
            tracks,
            mixer: Mixer::new(&volumes),
            volumes,
            sink: Sink { file, replay, stream },
            fps: settings.fps as i64,
        })
    }

    pub fn video(&mut self, pts: i64) -> Result<()> {
        self.video.encode(pts, |packet| self.sink.store(Track::Video, self.fps, packet))?;
        match &mut self.broadcast {
            Some(encoder) => encoder.encode(pts, |packet| self.sink.send_video(packet)),
            None => Ok(()),
        }
    }

    pub fn audio(&mut self, source: usize, samples: &[f32]) -> Result<()> {
        let mixed = self.mixer.push(source, samples);
        self.audio.encode(&mixed, |packet| self.sink.store(Track::Audio, AUDIO_RATE, packet))?;
        // Track sumber ini sendiri: volumenya ikut berlaku, tetapi tidak dicampur sumber lain.
        let gain = self.volumes[source].factor();
        let own: Vec<f32> = samples.iter().map(|sample| (sample * gain).clamp(-1.0, 1.0)).collect();
        self.tracks[source]
            .encode(&own, |packet| self.sink.store(Track::Source(source), AUDIO_RATE, packet))
    }

    pub fn set_volume(&mut self, source: usize, volume: Volume) {
        self.mixer.set_volume(source, volume);
        self.volumes[source] = volume;
    }

    /// Meneruskan kabar siaran (tersambung atau gagal) ke UI.
    pub fn poll_stream(&self, emit: &impl Fn(Event)) {
        if let Some(stream) = &self.sink.stream {
            stream.poll(emit);
        }
    }

    /// Menulis isi replay buffer ke MKV baru; waktu digeser agar klip mulai dari nol.
    /// Replay hanya berisi video dan track campuran.
    pub fn save_replay(&self, path: &Path) -> Result<()> {
        let replay = self.sink.replay.as_ref().ok_or("replay buffer is off")?;
        let first = replay.clip().next().ok_or("replay buffer is empty")?;
        let video_start = first.item.pts().unwrap_or(0);
        let audio_start = video_start * AUDIO_RATE / self.fps;
        let mut file = Muxer::file(path, &Header::new(&self.video, &[&self.audio])?)?;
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
        if let Some(encoder) = &mut self.broadcast {
            encoder.finish(|packet| self.sink.send_video(packet))?;
        }
        self.audio.finish(|packet| self.sink.store(Track::Audio, AUDIO_RATE, packet))?;
        for (source, track) in self.tracks.iter_mut().enumerate() {
            track.finish(|packet| self.sink.store(Track::Source(source), AUDIO_RATE, packet))?;
        }
        let saved = match self.sink.file.take() {
            Some(file) => file.finish(),
            None => Ok(()),
        };
        // Beri thread siaran waktu menulis paket terakhir dan trailer.
        if let Some(stream) = self.sink.stream.take() {
            stream.finish();
        }
        saved
    }
}