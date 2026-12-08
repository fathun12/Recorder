use std::{env, error::Error, fs, path::PathBuf};

use recorder_engine::Settings;

pub fn load() -> Settings {
    let mut settings: Settings = file()
        .and_then(|file| fs::read_to_string(file).ok())
        .and_then(|text| toml::from_str(&text).ok())
        .unwrap_or_default();
    if settings.folder.as_os_str().is_empty() {
        let home = env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default();
        settings.folder = home.join("Videos").join("Recorder");
    }
    settings
}

pub fn save(settings: &Settings) {
    if let Err(error) = write(settings) {
        eprintln!("Settings tidak tersimpan: {error}");
    }
}

fn write(settings: &Settings) -> Result<(), Box<dyn Error>> {
    let file = file().ok_or("APPDATA tidak ada")?;
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(file, toml::to_string_pretty(settings)?)?;
    Ok(())
}

fn file() -> Option<PathBuf> {
    env::var_os("APPDATA").map(|data| PathBuf::from(data).join("Recorder").join("settings.toml"))
}