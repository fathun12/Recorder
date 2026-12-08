pub const SAMPLE_RATE: u32 = 48_000;
pub const CHANNELS: usize = 2;

/// Selisih di bawah 20 ms dibiarkan agar jitter timestamp tidak menimbulkan klik.
const TOLERANCE: i64 = SAMPLE_RATE as i64 / 50;

/// Menempatkan audio pada jam rekaman: celah diisi hening, tumpang tindih dibuang.
/// Posisi dihitung dalam frame (satu sampel per channel).
pub struct AudioTimeline {
    written: i64,
    limit: i64,
}

impl AudioTimeline {
    pub fn new(limit: i64) -> Self {
        Self { written: 0, limit }
    }

    pub fn set_limit(&mut self, limit: i64) {
        self.limit = limit.max(self.written);
    }

    pub fn written(&self) -> i64 {
        self.written
    }

    pub fn is_full(&self) -> bool {
        self.written >= self.limit
    }

    pub fn place(&mut self, at: i64, samples: &[f32]) -> Vec<f32> {
        // Paket pertama ditempatkan persis.
        let tolerance = if self.written == 0 { 0 } else { TOLERANCE };
        let gap = at - self.written;
        let mut out = if gap > tolerance { self.pad_to(at) } else { Vec::new() };
        let available = (samples.len() / CHANNELS) as i64;
        let skip = if gap < -tolerance { (-gap).min(available) } else { 0 };
        let take = (available - skip).min(self.limit - self.written);
        out.extend_from_slice(&samples[skip as usize * CHANNELS..(skip + take) as usize * CHANNELS]);
        self.written += take;
        out
    }

    pub fn pad_to(&mut self, position: i64) -> Vec<f32> {
        let frames = (position.min(self.limit) - self.written).max(0);
        self.written += frames;
        vec![0.0; frames as usize * CHANNELS]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_gap_and_trims_overlap() {
        let mut timeline = AudioTimeline::new(10_000);
        assert_eq!(timeline.place(100, &[1.0; 20]).len(), 220);
        assert_eq!(timeline.written(), 110);
        timeline.pad_to(5_000);
        assert!(timeline.place(110, &[1.0; 20]).is_empty());
    }

    #[test]
    fn stops_at_limit() {
        let mut timeline = AudioTimeline::new(5);
        assert_eq!(timeline.place(0, &[1.0; 20]).len(), 10);
        assert!(timeline.is_full());
    }
}