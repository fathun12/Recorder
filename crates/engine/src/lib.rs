mod audio;
mod controller;
mod pause;
mod preview;
mod replay;
mod video;
mod writer;

pub use controller::start;
pub use recorder_media::capture::targets;
pub use recorder_core::{
    command::{Command, Event, Target, TargetInfo},
    mixer::Volume,
    settings::Settings,
};