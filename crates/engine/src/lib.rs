mod audio;
mod controller;
mod video;
mod writer;

pub use controller::start;
pub use recorder_core::{
    command::{Command, Event},
    mixer::Volume,
    settings::Settings,
};