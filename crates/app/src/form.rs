use std::path::PathBuf;

use recorder_engine::{Settings, Volume};

use crate::MainWindow;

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
    window.set_desktop_volume(settings.desktop.gain);
    window.set_desktop_muted(settings.desktop.muted);
    window.set_mic_volume(settings.mic.gain);
    window.set_mic_muted(settings.mic.muted);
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
        desktop: Volume { gain: window.get_desktop_volume(), muted: window.get_desktop_muted() },
        mic: Volume { gain: window.get_mic_volume(), muted: window.get_mic_muted() },
    }
}

fn index(options: &[u32], value: u32) -> i32 {
    options.iter().position(|option| *option == value).unwrap_or(0) as i32
}

fn pick(options: &[u32], index: i32) -> u32 {
    options.get(index as usize).copied().unwrap_or(options[0])
}