mod bind;
mod present;

slint::include_modules!();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let window = MainWindow::new()?;
    let weak = window.as_weak();
    let (commands, engine) = recorder_engine::start(move |event| {
        // Event datang dari thread engine; UI hanya boleh disentuh di thread-nya.
        let _ = weak.upgrade_in_event_loop(move |window| present::show(&window, event));
    });
    bind::connect(&window, commands.clone());
    window.run()?;

    // Semua pengirim dilepas agar rekaman yang masih jalan ditutup dengan benar.
    drop(window);
    drop(commands);
    engine.join().map_err(|_| "thread engine berhenti paksa")?;
    Ok(())
}