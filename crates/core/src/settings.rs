use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::mixer::Volume;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub folder: PathBuf,
    pub fps: u32,
    pub hevc: bool,
    /// CQ NVENC: makin kecil makin tajam.
    pub quality: u32,
    /// Tinggi output; 0 berarti resolusi asli.
    pub height: u32,
    pub cursor: bool,
    /// Lama replay buffer dalam detik; 0 berarti mati.
    pub replay: u32,
    pub preview: bool,
    pub desktop: Volume,
    pub mic: Volume,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            folder: PathBuf::new(),
            fps: 60,
            hevc: false,
            quality: 19,
            height: 0,
            cursor: true,
            replay: 0,
            preview: true,
            desktop: Volume::default(),
            mic: Volume::default(),
        }
    }
}

impl Settings {
    /// Ukuran video: hanya mengecilkan, dan selalu genap (syarat NV12).
    pub fn output_size(&self, width: u32, height: u32) -> (u32, u32) {
        if self.height == 0 || self.height >= height {
            return (width & !1, height & !1);
        }
        ((width * self.height / height) & !1, self.height & !1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_down_only() {
        let settings = Settings { height: 720, ..Default::default() };
        assert_eq!(settings.output_size(1920, 1080), (1280, 720));
        assert_eq!(settings.output_size(800, 601), (800, 600));
    }
}