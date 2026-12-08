use std::{
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, Sender, channel},
    },
    thread::{self, JoinHandle},
};

use recorder_core::command::{Command, Event, Image, Layer};

use crate::{
    audio_only,
    preview::{Live, Sink},
    video,
};

/// Sumber preview terakhir dan apakah kursor ikut tergambar.
type Watched = (Vec<Layer>, bool);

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
    let mut watched: Watched = (Vec::new(), true);
    let mut live: Option<Live> = None;
    // Preview berjalan di thread sendiri, jadi thread ini tidur sampai ada perintah.
    while let Ok(command) = commands.recv() {
        match command {
            Command::Preview { layers, cursor } => {
                watched = (layers, cursor);
                drop(live.take());
                live = open(&watched, sink, emit);
            }
            Command::Start { path, settings, layers } => {
                drop(live.take());
                match video::record(path.as_deref(), &layers, settings, commands, emit, sink) {
                    Ok(dropped) => emit(match path {
                        Some(path) => Event::Saved { path, dropped },
                        None => Event::Stopped,
                    }),
                    Err(error) => emit(Event::Failed(error.to_string())),
                }
                live = open(&watched, sink, emit);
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

fn open(watched: &Watched, sink: &Sink, emit: &impl Fn(Event)) -> Option<Live> {
    let (layers, cursor) = watched;
    if layers.is_empty() {
        return None;
    }
    let mut live = Live::start(layers, *cursor)
        .map_err(|error| emit(Event::Failed(error.to_string())))
        .ok()?;
    // Saat tidak merekam, thread preview yang menggabungkan scene.
    live.watch(sink.clone(), true);
    Some(live)
}