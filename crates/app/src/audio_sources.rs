use recorder_engine::{AudioKind, AudioSourceConfig};
use slint::{Model, ModelRc, SharedString, VecModel};

use crate::{AudioSource, MainWindow, form};

/// Dialog Add Audio Source dibuka: isi daftar aplikasi yang sedang jalan.
pub fn open_dialog(window: &MainWindow) {
    let names: Vec<SharedString> =
        recorder_engine::running_apps().iter().map(|app| app.process.as_str().into()).collect();
    window.set_audio_apps(ModelRc::new(VecModel::from(names)));
    window.set_audio_app_index(0);
    window.set_audio_kind(0);
}

/// Tombol Add: menambah baris mixer sesuai pilihan di dialog.
pub fn add(window: &MainWindow) {
    let config = match window.get_audio_kind() {
        1 => AudioSourceConfig { kind: AudioKind::Mic, ..Default::default() },
        2 => {
            let apps = window.get_audio_apps();
            let Some(app) = usize::try_from(window.get_audio_app_index())
                .ok()
                .and_then(|index| apps.row_data(index))
            else {
                return;
            };
            AudioSourceConfig { kind: AudioKind::App, app: app.to_string(), ..Default::default() }
        }
        _ => AudioSourceConfig { kind: AudioKind::Desktop, ..Default::default() },
    };
    let new_row = form::row(&config);
    let mut rows: Vec<AudioSource> = window.get_sources().iter().collect();
    // Sumber yang sama dua kali hanya menggandakan suara.
    if rows.iter().any(|row| row.kind == new_row.kind && row.app == new_row.app) {
        window.set_notice("That audio source is already in the mixer".into());
        return;
    }
    rows.push(new_row);
    window.set_sources(ModelRc::new(VecModel::from(rows)));
}

/// Tombol Remove di satu baris; baris terakhir tidak bisa dibuang.
pub fn remove(window: &MainWindow, index: i32) {
    let mut rows: Vec<AudioSource> = window.get_sources().iter().collect();
    let Ok(index) = usize::try_from(index) else { return };
    if rows.len() > 1 && index < rows.len() {
        rows.remove(index);
        window.set_sources(ModelRc::new(VecModel::from(rows)));
    }
}