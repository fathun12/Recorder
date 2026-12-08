mod bind;
mod form;
mod present;
mod storage;

slint::include_modules!();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let window = MainWindow::new()?;
    form::fill(&window, &storage::load());
    let weak = window.as_weak();
    let (commands, engine) = recorder_engine::start(move |event| {
        // Event datang dari thread engine; UI hanya boleh disentuh di thread-nya.
        let _ = weak.upgrade_in_event_loop(move |window| present::show(&window, event));
    });
    bind::connect(&window, commands.clone());
    window.run()?;
    storage::save(&form::read(&window));

    // Semua pengirim dilepas agar rekaman yang masih jalan ditutup dengan benar.
    drop(window);
    drop(commands);
    engine.join().map_err(|_| "thread engine berhenti paksa")?;
    Ok(())
}