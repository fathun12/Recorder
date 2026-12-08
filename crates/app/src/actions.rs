use crate::MainWindow;

// Hotkey dan tray memakai aksi yang sama dengan tombol di jendela.
// Saat busy (memulai/menyimpan) perintah diabaikan agar Start tidak terkirim dua kali.

pub fn toggle_record(window: &MainWindow) {
    if !window.get_busy() && !window.get_buffering() {
        window.invoke_toggle();
    }
}

pub fn toggle_pause(window: &MainWindow) {
    // Selama siaran, jeda tidak didukung: platform bisa memutus koneksi yang diam.
    if (window.get_recording() || window.get_buffering()) && !window.get_busy() && !window.get_stream_active() {
        window.invoke_pause_toggled();
    }
}

pub fn save_replay(window: &MainWindow) {
    if (window.get_recording() || window.get_buffering()) && !window.get_busy() {
        window.invoke_replay_requested();
    }
}