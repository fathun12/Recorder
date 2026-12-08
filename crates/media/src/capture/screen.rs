use std::path::PathBuf;

use windows_capture::{
    capture::{Context, GraphicsCaptureApiHandler},
    encoder::ImageFormat,
    frame::{Error, Frame},
    graphics_capture_api::InternalCaptureControl,
    monitor::Monitor,
    settings::{
        ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
        MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
    },
};

struct Screenshot(PathBuf);

impl GraphicsCaptureApiHandler for Screenshot {
    type Flags = PathBuf;
    type Error = Error;

    fn new(ctx: Context<Self::Flags>) -> Result<Self, Self::Error> {
        Ok(Self(ctx.flags))
    }

    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame,
        control: InternalCaptureControl,
    ) -> Result<(), Self::Error> {
        frame.save_as_image(&self.0, ImageFormat::Png)?;
        control.stop();
        Ok(())
    }
}

/// Menyimpan satu frame layar utama sebagai PNG.
pub fn screenshot(path: impl Into<PathBuf>) -> crate::Result<()> {
    let settings = Settings::new(
        Monitor::primary()?,
        CursorCaptureSettings::WithCursor,
        DrawBorderSettings::WithoutBorder,
        SecondaryWindowSettings::Default,
        MinimumUpdateIntervalSettings::Default,
        DirtyRegionSettings::Default,
        ColorFormat::Rgba8,
        path.into(),
    );
    Screenshot::start(settings)?;
    Ok(())
}