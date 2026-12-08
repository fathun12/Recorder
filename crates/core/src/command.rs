use std::path::PathBuf;

use crate::{mixer::Volume, settings::Settings};

/// Perintah dari UI ke engine.
pub enum Command {
    Start { path: PathBuf, settings: Settings },
    Stop,
    SetVolume(usize, Volume),
}

/// Kabar dari engine ke UI.
pub enum Event {
    Started,
    Progress { seconds: i64, levels: [f32; 2] },
    Saved { path: PathBuf, dropped: i64 },
    Failed(String),
}