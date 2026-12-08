use std::{
    sync::mpsc::{Sender, channel},
    thread::{self, JoinHandle},
};

use recorder_core::command::{Command, Event};

use crate::video;

/// Menjalankan engine di thread sendiri sampai semua pengirim perintah dilepas.
pub fn start(emit: impl Fn(Event) + Send + 'static) -> (Sender<Command>, JoinHandle<()>) {
    let (sender, commands) = channel();
    let thread = thread::spawn(move || {
        for command in commands.iter() {
            // Perintah lain hanya berarti saat sedang merekam.
            let Command::Start { path, settings } = command else { continue };
            match video::record(&path, settings, &commands, &emit) {
                Ok(dropped) => emit(Event::Saved { path, dropped }),
                Err(error) => emit(Event::Failed(error.to_string())),
            }
        }
    });
    (sender, thread)
}