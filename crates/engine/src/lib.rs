mod audio;
mod audio_only;
mod audio_writer;
mod controller;
mod denoise;
mod pause;
mod preview;
mod replay;
mod stream;
mod video;
mod writer;

pub use controller::start;
pub use recorder_media::{audio::running_apps, capture::targets};
pub use recorder_core::{
    command::{Command, Crop, Event, Image, Layer, Place, StreamState, Target, TargetInfo},
    mixer::Volume,
    settings::{AudioKind, AudioSourceConfig, Settings},
};