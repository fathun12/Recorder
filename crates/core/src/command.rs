use std::path::PathBuf;

use crate::{mixer::Volume, settings::Settings};

/// Sumber gambar; angkanya handle dari Windows.
#[derive(Clone, Copy)]
pub enum Target {
    Monitor(usize),
    Window(usize),
}

pub struct TargetInfo {
    pub target: Target,
    pub name: String,
}

pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Potongan layar sebagai pecahan frame (0.0 sampai 1.0), jadi tidak tergantung resolusi.
/// Lebar atau tinggi 0 berarti sampai tepi frame; semua 0 berarti tanpa potongan.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Crop {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Perintah dari UI ke engine.
pub enum Command {
    Preview { target: Option<Target>, cursor: bool, crop: Crop },
    /// `path` kosong berarti hanya replay buffer, tanpa file.
    Start { path: Option<PathBuf>, settings: Settings, target: Target, crop: Crop },
    /// Rekam audio saja, tanpa layar dan tanpa video.
    StartAudio { path: PathBuf, settings: Settings },
    Stop,
    Pause(bool),
    SaveReplay,
    SetVolume(usize, Volume),
}

/// Keadaan siaran langsung.
pub enum StreamState {
    Live,
    /// Koneksi putus; sedang mencoba menyambung lagi (nomor percobaan).
    Reconnecting(u32),
    /// Siaran gagal dan sudah menyerah; rekaman file tetap jalan.
    Failed(String),
}

/// Kabar dari engine ke UI.
pub enum Event {
    Started { buffer: bool, stream: bool },
    Paused(bool),
    Progress { seconds: i64, levels: Vec<f32> },
    Saved { path: PathBuf, dropped: i64 },
    Stopped,
    Replay(Result<PathBuf, String>),
    Stream(StreamState),
    Failed(String),
}