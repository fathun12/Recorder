use windows_capture::window::Window;

/// Aplikasi yang sedang punya jendela terbuka.
pub struct App {
    /// Nama proses, misalnya discord.exe.
    pub process: String,
    /// Proses pemilik jendela; untuk aplikasi multi-proses inilah proses induknya.
    pub id: u32,
}

/// Aplikasi dengan jendela terbuka, satu entri per nama proses, urut abjad.
pub fn running_apps() -> Vec<App> {
    let mut apps: Vec<App> = Window::enumerate()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|window| {
            window.title().ok().filter(|title| !title.is_empty())?;
            // Proses yang tidak boleh dibuka (misalnya berjalan sebagai admin) dilewati.
            let process = window.process_name().ok().filter(|name| !name.is_empty())?;
            Some(App { process, id: window.process_id().ok()? })
        })
        .collect();
    apps.sort_by_key(|app| app.process.to_lowercase());
    apps.dedup_by(|a, b| a.process.eq_ignore_ascii_case(&b.process));
    apps
}

/// Mencari id proses menurut nama (huruf besar kecil tidak dibedakan).
pub fn find_process(process: &str) -> Option<u32> {
    running_apps()
        .into_iter()
        .find(|app| app.process.eq_ignore_ascii_case(process))
        .map(|app| app.id)
}