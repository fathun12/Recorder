use std::{sync::mpsc, time::Duration};

use windows::{
    Win32::Graphics::Direct3D11::*,
    core::{Error, Interface},
};
use windows_capture::{
    capture::{CaptureControl, Context, GraphicsCaptureApiHandler},
    frame::Frame,
    graphics_capture_api::InternalCaptureControl,
    monitor::Monitor,
    settings::*,
};

use crate::gpu::LatestFrame;

struct Handler {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    latest: Option<LatestFrame>,
    ready: mpsc::Sender<LatestFrame>,
}

// Aman: objek D3D11 hanya dipakai dengan multithread protection aktif.
unsafe impl Send for Handler {}

impl Handler {
    fn create_latest(&self, source: &ID3D11Texture2D) -> Result<LatestFrame, Error> {
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        let mut texture = None;
        // Aman: pointer menunjuk variabel lokal yang valid.
        unsafe {
            source.GetDesc(&mut desc);
            desc.Usage = D3D11_USAGE_DEFAULT;
            desc.BindFlags = (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32;
            desc.CPUAccessFlags = 0;
            desc.MiscFlags = 0;
            self.device.CreateTexture2D(&desc, None, Some(&mut texture))?;
        }
        Ok(LatestFrame {
            device: self.device.clone(),
            context: self.context.clone(),
            texture: texture.ok_or_else(Error::empty)?,
            width: desc.Width,
            height: desc.Height,
        })
    }
}

impl GraphicsCaptureApiHandler for Handler {
    type Flags = mpsc::Sender<LatestFrame>;
    type Error = Error;

    fn new(ctx: Context<Self::Flags>) -> Result<Self, Error> {
        // Aman: hanya mengubah mode penguncian context.
        unsafe {
            let _ = ctx.device_context.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
        }
        Ok(Self {
            device: ctx.device,
            context: ctx.device_context,
            latest: None,
            ready: ctx.flags,
        })
    }

    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame,
        _: InternalCaptureControl,
    ) -> Result<(), Error> {
        let first = self.latest.is_none();
        if first {
            self.latest = Some(self.create_latest(frame.as_raw_texture())?);
        }
        if let Some(latest) = &self.latest {
            // Aman: kedua texture berasal dari device yang sama dengan ukuran sama.
            unsafe { self.context.CopyResource(&latest.texture, frame.as_raw_texture()) };
            if first {
                let _ = self.ready.send(latest.clone());
            }
        }
        Ok(())
    }
}

pub struct ScreenCapture {
    control: CaptureControl<Handler, Error>,
    pub frame: LatestFrame,
}

impl ScreenCapture {
    pub fn start(cursor: bool) -> crate::Result<Self> {
        let (ready, receiver) = mpsc::channel();
        let settings = Settings::new(
            Monitor::primary()?,
            if cursor { CursorCaptureSettings::WithCursor } else { CursorCaptureSettings::WithoutCursor },
            DrawBorderSettings::WithoutBorder,
            SecondaryWindowSettings::Default,
            MinimumUpdateIntervalSettings::Default,
            DirtyRegionSettings::Default,
            ColorFormat::Bgra8,
            ready,
        );
        let control = Handler::start_free_threaded(settings)?;
        let frame = receiver.recv_timeout(Duration::from_secs(5))?;
        Ok(Self { control, frame })
    }

    pub fn stop(self) -> crate::Result<()> {
        self.control.stop()?;
        Ok(())
    }
}