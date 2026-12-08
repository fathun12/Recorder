use std::collections::VecDeque;

/// Satu paket ter-encode beserta waktunya di jam rekaman (mikrodetik).
pub struct Entry<T> {
    pub video: bool,
    pub key: bool,
    pub micros: i64,
    pub item: T,
}

/// Menyimpan paket terbaru selama `keep` detik; klip selalu mulai di keyframe video.
pub struct Replay<T> {
    keep: i64,
    entries: VecDeque<Entry<T>>,
}

impl<T> Replay<T> {
    pub fn new(seconds: u32) -> Self {
        Self { keep: seconds as i64 * 1_000_000, entries: VecDeque::new() }
    }

    pub fn push(&mut self, entry: Entry<T>) {
        let cutoff = entry.micros - self.keep;
        let is_key = entry.video && entry.key;
        self.entries.push_back(entry);
        // Dipangkas hanya saat keyframe baru masuk (tiap ~2 detik) supaya murah.
        // Yang dibuang hanya yang sebelum keyframe terakhir di luar batas, jadi klip tidak kurang dari `keep`.
        if !is_key {
            return;
        }
        let last = self.entries.iter().rposition(|e| e.video && e.key && e.micros <= cutoff);
        if let Some(index) = last {
            self.entries.drain(..index);
        }
    }

    /// Isi klip: mulai dari keyframe video pertama, audio sebelum itu dibuang.
    pub fn clip(&self) -> impl Iterator<Item = &Entry<T>> {
        let start = self.entries.iter().find(|e| e.video && e.key).map(|e| e.micros);
        self.entries.iter().filter(move |e| start.is_some_and(|start| e.micros >= start))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_starts_at_keyframe_and_keeps_requested_length() {
        let mut replay = Replay::new(5);
        for second in 0..=12i64 {
            let entry = Entry { video: true, key: second % 2 == 0, micros: second * 1_000_000, item: second };
            replay.push(entry);
        }
        let items: Vec<i64> = replay.clip().map(|entry| entry.item).collect();
        assert_eq!(items.first(), Some(&6));
        assert_eq!(items.last(), Some(&12));
    }
}