use std::path::PathBuf;

use crate::{mixer::Volume, settings::Settings};

/// Sumber gambar; angkanya handle dari Windows.
#[derive(Clone, Copy)]
pub enum Target {
    Monitor(usize),
    Window(usize),
    /// Indeks kamera di daftar Media Foundation.
    Camera(usize),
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

/// Letak satu sumber di kanvas scene sebagai pecahan kanvas (0.0 sampai 1.0).
#[derive(Clone, Copy, PartialEq)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Default for Place {
    /// Memenuhi seluruh kanvas.
    fn default() -> Self {
        Self { x: 0.0, y: 0.0, width: 1.0, height: 1.0 }
    }
}

/// Satu sumber video di scene: apa yang ditangkap, bagian mana, dan di mana letaknya.
/// Urutan di daftar = urutan tumpukan; yang pertama paling bawah dan menentukan ukuran kanvas.
#[derive(Clone, Copy)]
pub struct Layer {
    pub target: Target,
    pub crop: Crop,
    pub place: Place,
}

/// Perintah dari UI ke engine.
pub enum Command {
    /// `layers` kosong berarti tanpa preview.
    Preview { layers: Vec<Layer>, cursor: bool },
    /// `path` kosong berarti hanya replay buffer, tanpa file.
    Start { path: Option<PathBuf>, settings: Settings, layers: Vec<Layer> },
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