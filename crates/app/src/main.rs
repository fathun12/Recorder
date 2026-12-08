mod actions;
mod audio_sources;
mod bind;
mod capture_sources;
mod form;
mod hotkeys;
mod present;
mod region;
mod session;
mod storage;
mod tray;

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use slint::ComponentHandle;

slint::include_modules!();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let window = MainWindow::new()?;
    form::fill(&window, &storage::load());
    let weak = window.as_weak();
    let preview_weak = window.as_weak();
    // Gambar preview datang dari thread preview. Kalau UI belum selesai menampilkan gambar
    // sebelumnya, gambar baru dibuang supaya antrean event tidak menumpuk.
    let pending = Arc::new(AtomicBool::new(false));
    let done = pending.clone();
    let (commands, engine) = recorder_engine::start(
        move |event| {
            // Event datang dari thread engine; UI hanya boleh disentuh di thread-nya.
            let _ = weak.upgrade_in_event_loop(move |window| present::show(&window, event));
        },
        move |image| {
            if pending.swap(true, Ordering::AcqRel) {
                return;
            }
            let done = done.clone();
            let _ = preview_weak.upgrade_in_event_loop(move |window| {
                present::preview(&window, image);
                done.store(false, Ordering::Release);
            });
        },
    );
    bind::connect(&window, commands.clone());

    // Dibuat di thread UI karena butuh event loop Win32. Gagal tidak menghentikan aplikasi
    // (misalnya F9 sudah dipakai program lain); variabelnya harus hidup sampai akhir.
    let _hotkeys = hotkeys::register(&window)
        .map_err(|error| eprintln!("Hotkeys unavailable: {error}"))
        .ok();
    let _tray = tray::create(&window)
        .map_err(|error| eprintln!("Tray unavailable: {error}"))
        .ok();

    // Menutup jendela hanya menyembunyikannya; keluar lewat menu tray.
    // Tanpa tray, jendela yang tertutup tidak bisa dibuka lagi, jadi loop berhenti.
    window.show()?;
    if _tray.is_some() {
        slint::run_event_loop_until_quit()?;
    } else {
        slint::run_event_loop()?;
    }
    storage::save(&form::read(&window));

    // Semua pengirim dilepas agar rekaman yang masih jalan ditutup dengan benar.
    drop(window);
    drop(commands);
    engine.join().map_err(|_| "engine thread panicked")?;
    Ok(())
}