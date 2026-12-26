/// Five seconds of receiver output downmixed to mono for headphone audition.
#[derive(Clone, Default)]
pub struct Preview {
    pub rate: u32,
    pub samples: Vec<f32>,
}

impl Preview {
    pub fn ready(&self) -> bool {
        self.rate > 0 && self.samples.len() == self.rate as usize * 5
    }

    pub fn arm(&mut self, rate: u32) {
        self.rate = rate;
        self.samples.clear();
        self.samples.reserve(rate as usize * 5);
    }

    pub fn capture(&mut self, data: &[f32], channels: usize, rate: u32) {
        if self.rate != rate {
            return;
        }
        let remaining = rate as usize * 5 - self.samples.len();
        self.samples.extend(
            data.chunks_exact(channels)
                .take(remaining)
                .map(|frame| frame.iter().sum::<f32>() / channels as f32),
        );
    }
}

/// Receiver target in packets, sampled once per second.
pub struct AdaptiveBuffer {
    pub target: usize,
    stable_seconds: u8,
    previous_underruns: u64,
}

impl AdaptiveBuffer {
    pub fn new(target: usize) -> Self {
        Self {
            target: target.clamp(2, 8),
            stable_seconds: 0,
            previous_underruns: 0,
        }
    }

    pub fn observe(&mut self, underruns: u64) {
        if underruns > self.previous_underruns {
            self.target = (self.target + 1).min(8);
            self.stable_seconds = 0;
        } else {
            self.stable_seconds += 1;
            if self.stable_seconds == 10 {
                self.target = self.target.saturating_sub(1).max(2);
                self.stable_seconds = 0;
            }
        }
        self.previous_underruns = underruns;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_grows_under_load_then_decays_slowly() {
        let mut buffer = AdaptiveBuffer::new(0);
        assert_eq!(buffer.target, 2);
        for count in 1..=15 {
            buffer.observe(count);
        }
        assert_eq!(buffer.target, 8);
        for _ in 0..9 {
            buffer.observe(15);
        }
        assert_eq!(buffer.target, 8);
        buffer.observe(15);
        assert_eq!(buffer.target, 7);
        for _ in 0..600 {
            buffer.observe(15);
        }
        assert_eq!(buffer.target, 2);
    }

    #[test]
    fn preview_downmixes_only_after_arming_and_stops_at_five_seconds() {
        let mut clip = Preview::default();
        clip.capture(&[1.; 40], 2, 2);
        assert!(clip.samples.is_empty());
        clip.arm(2);
        clip.capture(&[1., 0.], 2, 2);
        assert_eq!(clip.samples, vec![0.5]);
        clip.capture(&[1.; 40], 2, 2);
        assert!(clip.ready());
        assert_eq!(clip.samples.len(), 10);
        clip.arm(3);
        assert!(clip.samples.is_empty());
        assert!(!clip.ready());
    }
}
