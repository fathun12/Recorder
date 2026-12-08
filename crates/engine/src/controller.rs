use std::{
    sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    thread::{self, JoinHandle},
    time::Duration,
};

use recorder_core::command::{Command, Event, Target};

use crate::{preview::Live, video};

const PREVIEW: Duration = Duration::from_millis(100);

/// Menjalankan engine di thread sendiri sampai semua pengirim perintah dilepas.
pub fn start(emit: impl Fn(Event) + Send + 'static) -> (Sender<Command>, JoinHandle<()>) {
    let (sender, commands) = channel();
    let thread = thread::spawn(move || run(&commands, &emit));
    (sender, thread)
}

fn run(commands: &Receiver<Command>, emit: &impl Fn(Event)) {
    let mut watched = None;
    let mut live: Option<Live> = None;
    loop {
        // Tanpa preview, thread tidur sampai ada perintah.
        let command = if live.is_some() {
            commands.recv_timeout(PREVIEW)
        } else {
            commands.recv().map_err(RecvTimeoutError::from)
        };
        match command {
            Ok(Command::Preview { target, cursor }) => {
                watched = target.map(|target| (target, cursor));
                drop(live.take());
                live = open(watched, emit);
            }
            Ok(Command::Start { path, settings, target }) => {
                drop(live.take());
                match video::record(path.as_deref(), target, settings, commands, emit) {
                    Ok(dropped) => emit(match path {
                        Some(path) => Event::Saved { path, dropped },
                        None => Event::Stopped,
                    }),
                    Err(error) => emit(Event::Failed(error.to_string())),
                }
                live = open(watched, emit);
            }
            Ok(Command::Stop | Command::Pause(_) | Command::SaveReplay | Command::SetVolume(..)) => {}
            Err(RecvTimeoutError::Timeout) => match live.as_ref().map(Live::image) {
                Some(Ok(image)) => emit(Event::Preview(image)),
                Some(Err(error)) => {
                    emit(Event::Failed(error.to_string()));
                    live = None;
                }
                None => {}
            },
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}

fn open(watched: Option<(Target, bool)>, emit: &impl Fn(Event)) -> Option<Live> {
    let (target, cursor) = watched?;
    Live::start(target, cursor)
        .map_err(|error| emit(Event::Failed(error.to_string())))
        .ok()
}