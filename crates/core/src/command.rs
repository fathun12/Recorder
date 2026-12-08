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

/// Perintah dari UI ke engine.
pub enum Command {
    Preview { target: Option<Target>, cursor: bool },
    Start { path: PathBuf, settings: Settings, target: Target },
    Stop,
    Pause(bool),
    SetVolume(usize, Volume),
}

/// Kabar dari engine ke UI.
pub enum Event {
    Started,
    Paused(bool),
    Preview(Image),
    Progress { seconds: i64, levels: [f32; 2] },
    Saved { path: PathBuf, dropped: i64 },
    Failed(String),
}