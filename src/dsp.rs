use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

pub const RATE: u32 = 48000;
pub const FRAME: usize = 480;
pub const MUTED: u8 = 1;
pub const DEAF: u8 = 2;
pub const PTT: u8 = 4;
pub const TALKING: u8 = 8;

#[derive(Default)]
pub struct Level(AtomicU32);
impl Level {
    pub fn set(&self, value: f32) {
        self.0.store(value.to_bits(), Relaxed);
    }
    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Relaxed))
    }
}
#[derive(Default)]
pub struct Controls {
    pub mic: Level,
    pub peer: Level,
    pub threshold: Level,
    pub effective: Level,
    pub input: Level,
    pub output: Level,
    pub muted: AtomicBool,
    pub deaf: AtomicBool,
    pub ptt: AtomicBool,
    pub held: AtomicBool,
    pub auto: AtomicBool,
    pub hpf: AtomicBool,
    pub gate: AtomicBool,
    pub compress: AtomicBool,
    pub speaking: AtomicBool,
    pub joined: AtomicBool,
    pub cue: AtomicU32,
}
impl Controls {
    pub fn flags(&self) -> u8 {
        (u8::from(self.muted.load(Relaxed)) * MUTED)
            | (u8::from(self.deaf.load(Relaxed)) * DEAF)
            | (u8::from(self.ptt.load(Relaxed)) * PTT)
            | (u8::from(self.speaking.load(Relaxed)) * TALKING)
    }
}
#[derive(Default)]
pub struct Processor {
    previous: f32,
    filtered: f32,
    envelope: f32,
    floor: f32,
    gain: f32,
    hang: u32,
}
impl Processor {
    pub fn sample(&mut self, raw: f32, c: &Controls) -> f32 {
        // One-pole 80 Hz high pass at 48 kHz.
        self.filtered = 0.98958 * (self.filtered + raw - self.previous);
        self.previous = raw;
        let mut x = if c.hpf.load(Relaxed) {
            self.filtered
        } else {
            raw
        };
        x *= c.mic.get();
        self.envelope = x.abs().max(self.envelope * 0.9994);
        self.floor += (self.envelope - self.floor)
            * if self.envelope < self.floor {
                0.0005
            } else {
                0.000002
            };
        let threshold = if c.auto.load(Relaxed) {
            (self.floor * 2.5).clamp(0.003, 0.045)
        } else {
            c.threshold.get()
        };
        if self.envelope > threshold {
            self.hang = 7200;
        } else {
            self.hang = self.hang.saturating_sub(1);
        }
        let allowed = if c.ptt.load(Relaxed) {
            c.held.load(Relaxed)
        } else {
            !c.gate.load(Relaxed) || self.hang > 0
        };
        let open = allowed && !c.muted.load(Relaxed) && !c.deaf.load(Relaxed);
        self.gain += (f32::from(u8::from(open)) - self.gain).clamp(-0.005, 0.005);
        c.input.set(self.envelope);
        c.effective.set(threshold);
        c.speaking.store(open && self.hang > 0, Relaxed);
        if c.compress.load(Relaxed) {
            x = (x / (1.0 + 2.0 * (self.envelope - 0.25).max(0.0))).tanh();
        }
        x.clamp(-1.0, 1.0) * self.gain
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn talk_over_peer_and_restore_after_deafen() {
        let c = Controls::default();
        c.mic.set(1.0);
        c.output.set(1.0);
        let mut dsp = Processor::default();
        let mut feed = || (0..FRAME).fold(0., |_, _| dsp.sample(0.5, &c));
        assert!(feed() > 0.4);
        c.deaf.store(true, Relaxed);
        assert_eq!(feed(), 0.);
        c.deaf.store(false, Relaxed);
        assert!(feed() > 0.4);
        c.ptt.store(true, Relaxed);
        assert_eq!(feed(), 0.);
        c.held.store(true, Relaxed);
        assert!(feed() > 0.4);
        c.muted.store(true, Relaxed);
        assert_eq!(feed(), 0.);
    }
}
