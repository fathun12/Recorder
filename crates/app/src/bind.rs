use std::{
    sync::mpsc::Sender,
    time::{SystemTime, UNIX_EPOCH},
};

use recorder_engine::Command;
use slint::ComponentHandle;

use crate::{MainWindow, form, storage};

/// Menghubungkan aksi di UI ke perintah engine.
pub fn connect(window: &MainWindow, commands: Sender<Command>) {
    let weak = window.as_weak();
    let sender = commands.clone();
    window.on_toggle(move || {
        let Some(window) = weak.upgrade() else { return };
        let (status, command) = if window.get_recording() {
            ("Menyimpan...", Command::Stop)
        } else {
            let settings = form::read(&window);
            storage::save(&settings);
            let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs());
            let path = settings.folder.join(format!("rekaman-{seconds}.mp4"));
            ("Memulai...", Command::Start { path, settings })
        };
        window.set_status(status.into());
        window.set_busy(true);
        let _ = sender.send(command);
    });

    let weak = window.as_weak();
    window.on_volumes_changed(move || {
        let Some(window) = weak.upgrade() else { return };
        let settings = form::read(&window);
        let _ = commands.send(Command::SetVolume(0, settings.desktop));
        let _ = commands.send(Command::SetVolume(1, settings.mic));
    });
}