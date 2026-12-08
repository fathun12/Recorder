use std::{
    sync::mpsc::{Sender, channel},
    thread::{self, JoinHandle},
};

use recorder_core::{
    command::{Command, Event},
    mixer::Volume,
};

use crate::video;

/// Menjalankan engine di thread sendiri sampai semua pengirim perintah dilepas.
pub fn start(emit: impl Fn(Event) + Send + 'static) -> (Sender<Command>, JoinHandle<()>) {
    let (sender, commands) = channel();
    let thread = thread::spawn(move || {
        let mut volumes = [Volume::default(); 2];
        for command in commands.iter() {
            match command {
                Command::Start(path) => {
                    match video::record(&path, &mut volumes, &commands, &emit) {
                        Ok(dropped) => emit(Event::Saved { path, dropped }),
                        Err(error) => emit(Event::Failed(error.to_string())),
                    }
                }
                Command::SetVolume(source, volume) => volumes[source] = volume,
                Command::Stop => {}
            }
        }
    });
    (sender, thread)
}