use std::path::PathBuf;

use recorder_engine::{AudioKind, AudioSourceConfig, Settings, Volume};
use slint::{Model, ModelRc, VecModel};

use crate::{AudioSource, MainWindow};

// Urutan sama dengan pilihan di views/settings.slint.
const FPS: [u32; 2] = [60, 30];
const HEIGHTS: [u32; 3] = [0, 1080, 720];
const QUALITIES: [u32; 3] = [19, 23, 28];
const REPLAYS: [u32; 5] = [0, 15, 30, 60, 120];
const BITRATES: [u32; 4] = [6000, 4500, 3000, 8000];

pub fn fill(window: &MainWindow, settings: &Settings) {
    window.set_fps_index(index(&FPS, settings.fps));
    window.set_codec_index(settings.hevc as i32);
    window.set_size_index(index(&HEIGHTS, settings.height));
    window.set_quality_index(index(&QUALITIES, settings.quality));
    window.set_replay_index(index(&REPLAYS, settings.replay));
    window.set_show_cursor(settings.cursor);
    window.set_show_preview(settings.preview);
    window.set_folder(settings.folder.display().to_string().into());
    window.set_stream_enabled(settings.stream);
    window.set_stream_url(settings.stream_url.as_str().into());
    window.set_stream_key(settings.stream_key.as_str().into());
    window.set_bitrate_index(index(&BITRATES, settings.stream_kbps));
    // Urutan baris = nomor sumber di engine.
    let rows: Vec<AudioSource> = settings.audio.iter().map(row).collect();
    window.set_sources(ModelRc::new(VecModel::from(rows)));
}

/// Satu baris mixer untuk satu sumber audio.
pub fn row(config: &AudioSourceConfig) -> AudioSource {
    let name = match config.kind {
        AudioKind::Desktop => "Desktop".to_string(),
        AudioKind::Mic => "Mic".to_string(),
        AudioKind::App => config.app.clone(),
    };
    AudioSource {
        name: name.into(),
        kind: config.kind as i32,
        app: config.app.as_str().into(),
        level: 0.0,
        volume: config.volume.gain,
        muted: config.volume.muted,
        denoise: config.denoise,
    }
}

pub fn read(window: &MainWindow) -> Settings {
    Settings {
        folder: PathBuf::from(window.get_folder().as_str()),
        fps: pick(&FPS, window.get_fps_index()),
        hevc: window.get_codec_index() == 1,
        quality: pick(&QUALITIES, window.get_quality_index()),
        replay: pick(&REPLAYS, window.get_replay_index()),
        height: pick(&HEIGHTS, window.get_size_index()),
        cursor: window.get_show_cursor(),
        preview: window.get_show_preview(),
        stream: window.get_stream_enabled(),
        stream_url: window.get_stream_url().to_string(),
        stream_key: window.get_stream_key().to_string(),
        stream_kbps: pick(&BITRATES, window.get_bitrate_index()),
        audio: window.get_sources().iter().map(config).collect(),
    }
}

fn config(row: AudioSource) -> AudioSourceConfig {
    let kind = match row.kind {
        1 => AudioKind::Mic,
        2 => AudioKind::App,
        _ => AudioKind::Desktop,
    };
    AudioSourceConfig {
        kind,
        app: row.app.to_string(),
        volume: Volume { gain: row.volume, muted: row.muted },
        denoise: row.denoise,
    }
}

fn index(options: &[u32], value: u32) -> i32 {
    options.iter().position(|option| *option == value).unwrap_or(0) as i32
}

fn pick(options: &[u32], index: i32) -> u32 {
    options.get(index as usize).copied().unwrap_or(options[0])
}