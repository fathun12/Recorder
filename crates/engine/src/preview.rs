use recorder_core::command::{Image, Target};
use recorder_media::{Result, capture::ScreenCapture, gpu::Readback};

const WIDTH: u32 = 640;

/// Capture yang sedang berjalan beserta pembaca preview-nya.
pub struct Live {
    pub capture: ScreenCapture,
    readback: Readback,
}

impl Live {
    pub fn start(target: Target, cursor: bool) -> Result<Self> {
        let capture = ScreenCapture::start(target, cursor)?;
        let readback = Readback::new(&capture.frame)?;
        Ok(Self { capture, readback })
    }

    pub fn image(&self) -> Result<Image> {
        self.readback.read(&self.capture.frame, WIDTH)
    }
}