use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct Volume {
    pub gain: f32,
    pub muted: bool,
}

impl Volume {
    pub fn factor(&self) -> f32 {
        if self.muted { 0.0 } else { self.gain }
    }
}

impl Default for Volume {
    fn default() -> Self {
        Self { gain: 1.0, muted: false }
    }
}

/// Menjumlahkan dua sumber yang sudah sejajar di jam rekaman.
pub struct Mixer {
    volumes: [Volume; 2],
    queues: [VecDeque<f32>; 2],
}

impl Mixer {
    pub fn new(volumes: [Volume; 2]) -> Self {
        Self { volumes, queues: Default::default() }
    }

    pub fn set_volume(&mut self, source: usize, volume: Volume) {
        self.volumes[source] = volume;
    }

    /// Mengembalikan bagian yang sudah tersedia dari kedua sumber.
    pub fn push(&mut self, source: usize, samples: &[f32]) -> Vec<f32> {
        self.queues[source].extend(samples);
        self.mix(self.queues[0].len().min(self.queues[1].len()))
    }

    /// Mengeluarkan sisa; sumber yang lebih pendek dianggap hening.
    pub fn flush(&mut self) -> Vec<f32> {
        self.mix(self.queues[0].len().max(self.queues[1].len()))
    }

    fn mix(&mut self, count: usize) -> Vec<f32> {
        let mut out = vec![0.0f32; count];
        for (queue, volume) in self.queues.iter_mut().zip(self.volumes) {
            let gain = volume.factor();
            let take = count.min(queue.len());
            for (total, sample) in out.iter_mut().zip(queue.drain(..take)) {
                *total += sample * gain;
            }
        }
        out.iter_mut().for_each(|sample| *sample = sample.clamp(-1.0, 1.0));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_for_both_sources() {
        let mut mixer = Mixer::new([Volume::default(); 2]);
        assert!(mixer.push(0, &[0.25, 0.25]).is_empty());
        assert_eq!(mixer.push(1, &[0.5]), [0.75]);
        assert_eq!(mixer.flush(), [0.25]);
    }

    #[test]
    fn applies_mute_and_clamp() {
        let muted = Volume { muted: true, ..Default::default() };
        let loud = Volume { gain: 4.0, muted: false };
        let mut mixer = Mixer::new([muted, loud]);
        mixer.push(0, &[0.9]);
        assert_eq!(mixer.push(1, &[0.5]), [1.0]);
    }
}