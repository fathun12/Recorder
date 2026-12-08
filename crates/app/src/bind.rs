use std::{
    path::PathBuf,
    sync::mpsc::Sender,
    time::{SystemTime, UNIX_EPOCH},
};

use recorder_engine::{Command, Volume};
use slint::ComponentHandle;

use crate::MainWindow;

/// Menghubungkan aksi di UI ke perintah engine.
pub fn connect(window: &MainWindow, commands: Sender<Command>) {
    let weak = window.as_weak();
    let sender = commands.clone();
    window.on_toggle(move || {
        let Some(window) = weak.upgrade() else { return };
        let (status, command) = if window.get_recording() {
            ("Menyimpan...", Command::Stop)
        } else {
            ("Memulai...", Command::Start(output_path()))
        };
        window.set_status(status.into());
        window.set_busy(true);
        let _ = sender.send(command);
    });

    let weak = window.as_weak();
    window.on_volumes_changed(move || {
        let Some(window) = weak.upgrade() else { return };
        let desktop = Volume { gain: window.get_desktop_volume(), muted: window.get_desktop_muted() };
        let mic = Volume { gain: window.get_mic_volume(), muted: window.get_mic_muted() };
        let _ = commands.send(Command::SetVolume(0, desktop));
        let _ = commands.send(Command::SetVolume(1, mic));
    });
}

fn output_path() -> PathBuf {
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default();
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs());
    home.join("Videos").join("Recorder").join(format!("rekaman-{seconds}.mp4"))
}