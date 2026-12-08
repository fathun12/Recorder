use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use recorder_core::command::Event;
use recorder_media::{Result, output::remux};

use crate::writer::Writer;

/// Menyimpan replay buffer sebagai MP4 di `folder`, lalu memberi kabar ke UI.
pub fn save(writer: &Writer, folder: &Path, emit: &impl Fn(Event)) {
    emit(Event::Replay(write(writer, folder).map_err(|error| error.to_string())));
}

fn write(writer: &Writer, folder: &Path) -> Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let millis = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_millis());
    let path = folder.join(format!("replay-{millis}.mp4"));
    let mkv = path.with_extension("mkv");
    writer.save_replay(&mkv)?;
    remux(&mkv, &path)?;
    fs::remove_file(&mkv)?;
    Ok(path)
}