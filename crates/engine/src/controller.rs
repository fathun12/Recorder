use std::{
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, Sender, channel},
    },
    thread::{self, JoinHandle},
};

use recorder_core::command::{Command, Crop, Event, Image, Target};

use crate::{
    audio_only,
    preview::{Live, Sink},
    video,
};

/// Menjalankan engine di thread sendiri sampai semua pengirim perintah dilepas.
/// `show` menerima gambar preview langsung dari thread preview, bukan dari thread engine.
pub fn start(
    emit: impl Fn(Event) + Send + 'static,
    show: impl Fn(Image) + Send + 'static,
) -> (Sender<Command>, JoinHandle<()>) {
    let (sender, commands) = channel();
    let sink: Sink = Arc::new(Mutex::new(show));
    let thread = thread::spawn(move || run(&commands, &emit, &sink));
    (sender, thread)
}

fn run(commands: &Receiver<Command>, emit: &impl Fn(Event), sink: &Sink) {
    let mut watched = None;
    let mut live: Option<Live> = None;
    // Preview berjalan di thread sendiri, jadi thread ini tidur sampai ada perintah.
    while let Ok(command) = commands.recv() {
        match command {
            Command::Preview { target, cursor, crop } => {
                watched = target.map(|target| (target, cursor, crop));
                drop(live.take());
                live = open(watched, sink, emit);
            }
            Command::Start { path, settings, target, crop } => {
                drop(live.take());
                match video::record(path.as_deref(), target, crop, settings, commands, emit, sink) {
                    Ok(dropped) => emit(match path {
                        Some(path) => Event::Saved { path, dropped },
                        None => Event::Stopped,
                    }),
                    Err(error) => emit(Event::Failed(error.to_string())),
                }
                live = open(watched, sink, emit);
            }
            Command::StartAudio { path, settings } => {
                match audio_only::record(&path, settings, commands, emit) {
                    Ok(()) => emit(Event::Saved { path, dropped: 0 }),
                    Err(error) => emit(Event::Failed(error.to_string())),
                }
            }
            Command::Stop | Command::Pause(_) | Command::SaveReplay | Command::SetVolume(..) => {}
        }
    }
}

fn open(watched: Option<(Target, bool, Crop)>, sink: &Sink, emit: &impl Fn(Event)) -> Option<Live> {
    let (target, cursor, crop) = watched?;
    let mut live = Live::start(target, cursor, crop)
        .map_err(|error| emit(Event::Failed(error.to_string())))
        .ok()?;
    live.watch(sink.clone());
    Some(live)
}