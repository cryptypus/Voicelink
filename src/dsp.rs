use std::f32::consts::PI;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

/// Number of points in the lock-free rolling waveform scope buffer.
pub const SCOPE_LEN: usize = 96;

/// Lock-free parameter, meter, and waveform scope bridge shared between the UI thread
/// and the real-time `cpal` audio callbacks.
///
/// Every operation inside the audio callback uses relaxed atomic loads/stores —
/// strictly zero locks and zero heap allocations.
pub struct SharedDspState {
    // Voice FX — HPF
    pub hpf_enabled: AtomicBool,
    hpf_cutoff_hz: AtomicU32,

    // Voice FX — Noise Gate
    pub gate_enabled: AtomicBool,
    gate_threshold_db: AtomicU32,
    gate_release_ms: AtomicU32,

    // Voice FX — 3-Band EQ
    pub eq_enabled: AtomicBool,
    eq_low_db: AtomicU32,
    eq_mid_db: AtomicU32,
    eq_high_db: AtomicU32,

    // Voice FX — Compressor & Limiter
    pub comp_enabled: AtomicBool,
    comp_threshold_db: AtomicU32,
    comp_ratio: AtomicU32,
    comp_makeup_db: AtomicU32,
    pub limiter_enabled: AtomicBool,

    // Mixer Faders & Mute / PTT / Monitor
    input_gain: AtomicU32,
    tx_gain: AtomicU32,
    output_gain: AtomicU32,
    pub muted: AtomicBool,
    pub input_muted: AtomicBool,
    pub output_muted: AtomicBool,
    pub ptt_enabled: AtomicBool,
    pub ptt_pressed: AtomicBool,
    pub monitor_enabled: AtomicBool,

    // Live Channel Meters (Pre-DSP Input, Post-DSP TX, Virtual Output)
    in_rms: AtomicU32,
    in_peak: AtomicU32,
    tx_rms: AtomicU32,
    tx_peak: AtomicU32,
    out_rms: AtomicU32,
    out_peak: AtomicU32,
    comp_gr_db: AtomicU32,

    pub in_clip: AtomicBool,
    pub tx_clip: AtomicBool,
    pub out_clip: AtomicBool,
    pub gate_is_open: AtomicBool,

    // Lock-free rolling waveform scope ring (written by audio callback, read by UI)
    scope_bins: [AtomicU32; SCOPE_LEN],
    scope_head: AtomicUsize,
}

impl Default for SharedDspState {
    fn default() -> Self {
        Self {
            hpf_enabled: AtomicBool::new(true),
            hpf_cutoff_hz: AtomicU32::new(85.0f32.to_bits()),

            gate_enabled: AtomicBool::new(false),
            gate_threshold_db: AtomicU32::new((-46.0f32).to_bits()),
            gate_release_ms: AtomicU32::new(140.0f32.to_bits()),

            eq_enabled: AtomicBool::new(false),
            eq_low_db: AtomicU32::new(0.0f32.to_bits()),
            eq_mid_db: AtomicU32::new(0.0f32.to_bits()),
            eq_high_db: AtomicU32::new(0.0f32.to_bits()),

            comp_enabled: AtomicBool::new(false),
            comp_threshold_db: AtomicU32::new((-18.0f32).to_bits()),
            comp_ratio: AtomicU32::new(3.0f32.to_bits()),
            comp_makeup_db: AtomicU32::new(2.0f32.to_bits()),
            limiter_enabled: AtomicBool::new(true),

            input_gain: AtomicU32::new(1.0f32.to_bits()),
            tx_gain: AtomicU32::new(1.0f32.to_bits()),
            output_gain: AtomicU32::new(1.0f32.to_bits()),
            muted: AtomicBool::new(false),
            input_muted: AtomicBool::new(false),
            output_muted: AtomicBool::new(false),
            ptt_enabled: AtomicBool::new(false),
            ptt_pressed: AtomicBool::new(false),
            monitor_enabled: AtomicBool::new(false),

            in_rms: AtomicU32::new(0.0f32.to_bits()),
            in_peak: AtomicU32::new(0.0f32.to_bits()),
            tx_rms: AtomicU32::new(0.0f32.to_bits()),
            tx_peak: AtomicU32::new(0.0f32.to_bits()),
            out_rms: AtomicU32::new(0.0f32.to_bits()),
            out_peak: AtomicU32::new(0.0f32.to_bits()),
            comp_gr_db: AtomicU32::new(0.0f32.to_bits()),

            in_clip: AtomicBool::new(false),
            tx_clip: AtomicBool::new(false),
            out_clip: AtomicBool::new(false),
            gate_is_open: AtomicBool::new(true),

            scope_bins: std::array::from_fn(|_| AtomicU32::new(0.0f32.to_bits())),
            scope_head: AtomicUsize::new(0),
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ChannelMeterSnapshot {
    pub in_rms: f32,
    pub in_peak: f32,
    pub in_clip: bool,
    pub tx_rms: f32,
    pub tx_peak: f32,
    pub tx_clip: bool,
    pub out_rms: f32,
    pub out_peak: f32,
    pub out_clip: bool,
    pub comp_gr_db: f32,
    pub gate_open: bool,
}

impl SharedDspState {
    // --- HPF ---
    pub fn set_hpf_cutoff_hz(&self, hz: f32) {
        self.hpf_cutoff_hz
            .store(hz.clamp(60.0, 150.0).to_bits(), Ordering::Relaxed);
    }
    pub fn hpf_cutoff_hz(&self) -> f32 {
        f32::from_bits(self.hpf_cutoff_hz.load(Ordering::Relaxed))
    }

    // --- Noise Gate ---
    pub fn set_gate_threshold_db(&self, db: f32) {
        self.gate_threshold_db
            .store(db.clamp(-65.0, -10.0).to_bits(), Ordering::Relaxed);
    }
    pub fn gate_threshold_db(&self) -> f32 {
        f32::from_bits(self.gate_threshold_db.load(Ordering::Relaxed))
    }
    pub fn set_gate_release_ms(&self, ms: f32) {
        self.gate_release_ms
            .store(ms.clamp(20.0, 500.0).to_bits(), Ordering::Relaxed);
    }
    pub fn gate_release_ms(&self) -> f32 {
        f32::from_bits(self.gate_release_ms.load(Ordering::Relaxed))
    }

    // --- 3-Band EQ ---
    pub fn set_eq_low_db(&self, db: f32) {
        self.eq_low_db
            .store(db.clamp(-12.0, 12.0).to_bits(), Ordering::Relaxed);
    }
    pub fn eq_low_db(&self) -> f32 {
        f32::from_bits(self.eq_low_db.load(Ordering::Relaxed))
    }
    pub fn set_eq_mid_db(&self, db: f32) {
        self.eq_mid_db
            .store(db.clamp(-12.0, 12.0).to_bits(), Ordering::Relaxed);
    }
    pub fn eq_mid_db(&self) -> f32 {
        f32::from_bits(self.eq_mid_db.load(Ordering::Relaxed))
    }
    pub fn set_eq_high_db(&self, db: f32) {
        self.eq_high_db
            .store(db.clamp(-12.0, 12.0).to_bits(), Ordering::Relaxed);
    }
    pub fn eq_high_db(&self) -> f32 {
        f32::from_bits(self.eq_high_db.load(Ordering::Relaxed))
    }

    // --- Compressor ---
    pub fn set_comp_threshold_db(&self, db: f32) {
        self.comp_threshold_db
            .store(db.clamp(-40.0, 0.0).to_bits(), Ordering::Relaxed);
    }
    pub fn comp_threshold_db(&self) -> f32 {
        f32::from_bits(self.comp_threshold_db.load(Ordering::Relaxed))
    }
    pub fn set_comp_ratio(&self, ratio: f32) {
        self.comp_ratio
            .store(ratio.clamp(1.2, 12.0).to_bits(), Ordering::Relaxed);
    }
    pub fn comp_ratio(&self) -> f32 {
        f32::from_bits(self.comp_ratio.load(Ordering::Relaxed))
    }
    pub fn set_comp_makeup_db(&self, db: f32) {
        self.comp_makeup_db
            .store(db.clamp(0.0, 18.0).to_bits(), Ordering::Relaxed);
    }
    pub fn comp_makeup_db(&self) -> f32 {
        f32::from_bits(self.comp_makeup_db.load(Ordering::Relaxed))
    }

    // --- Fader Gains ---
    pub fn set_gain(&self, gain: f32) {
        self.input_gain
            .store(gain.clamp(0.0, 4.0).to_bits(), Ordering::Relaxed);
    }
    pub fn gain(&self) -> f32 {
        f32::from_bits(self.input_gain.load(Ordering::Relaxed))
    }
    pub fn set_tx_gain(&self, gain: f32) {
        self.tx_gain
            .store(gain.clamp(0.0, 4.0).to_bits(), Ordering::Relaxed);
    }
    pub fn tx_gain(&self) -> f32 {
        f32::from_bits(self.tx_gain.load(Ordering::Relaxed))
    }
    pub fn set_output_gain(&self, gain: f32) {
        self.output_gain
            .store(gain.clamp(0.0, 4.0).to_bits(), Ordering::Relaxed);
    }
    pub fn output_gain(&self) -> f32 {
        f32::from_bits(self.output_gain.load(Ordering::Relaxed))
    }

    /// Sync all persistent config fields into the lock-free atomic bridge.
    pub fn sync_from_config(&self, cfg: &crate::config::AppConfig) {
        self.hpf_enabled.store(cfg.hpf_enabled, Ordering::Relaxed);
        self.set_hpf_cutoff_hz(cfg.hpf_cutoff_hz);

        self.gate_enabled.store(cfg.gate_enabled, Ordering::Relaxed);
        self.set_gate_threshold_db(cfg.gate_threshold_db);
        self.set_gate_release_ms(cfg.gate_release_ms);

        self.eq_enabled.store(cfg.eq_enabled, Ordering::Relaxed);
        self.set_eq_low_db(cfg.eq_low_db);
        self.set_eq_mid_db(cfg.eq_mid_db);
        self.set_eq_high_db(cfg.eq_high_db);

        self.comp_enabled.store(cfg.comp_enabled, Ordering::Relaxed);
        self.set_comp_threshold_db(cfg.comp_threshold_db);
        self.set_comp_ratio(cfg.comp_ratio);
        self.set_comp_makeup_db(cfg.comp_makeup_db);
        self.limiter_enabled
            .store(cfg.limiter_enabled, Ordering::Relaxed);

        self.set_gain(cfg.input_gain);
        self.set_tx_gain(cfg.tx_gain);
        self.set_output_gain(cfg.output_gain);
        self.ptt_enabled.store(cfg.ptt_enabled, Ordering::Relaxed);
        self.monitor_enabled
            .store(cfg.monitor_enabled, Ordering::Relaxed);
    }

    // --- Lock-free Metering & Scope Updates ---
    #[inline]
    pub fn push_scope_sample(&self, amp: f32) {
        let idx = self.scope_head.fetch_add(1, Ordering::Relaxed) % SCOPE_LEN;
        self.scope_bins[idx].store(amp.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    pub fn read_scope(&self, out: &mut [f32; SCOPE_LEN]) {
        let head = self.scope_head.load(Ordering::Relaxed);
        for (i, slot) in out.iter_mut().enumerate() {
            let idx = (head + i) % SCOPE_LEN;
            *slot = f32::from_bits(self.scope_bins[idx].load(Ordering::Relaxed));
        }
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub fn update_host_meters(
        &self,
        in_rms: f32,
        in_peak: f32,
        in_clip: bool,
        tx_rms: f32,
        tx_peak: f32,
        tx_clip: bool,
        gr_db: f32,
        gate_open: bool,
    ) {
        self.in_rms.store(in_rms.to_bits(), Ordering::Relaxed);
        self.in_peak.store(in_peak.to_bits(), Ordering::Relaxed);
        if in_clip {
            self.in_clip.store(true, Ordering::Relaxed);
        }
        self.tx_rms.store(tx_rms.to_bits(), Ordering::Relaxed);
        self.tx_peak.store(tx_peak.to_bits(), Ordering::Relaxed);
        if tx_clip {
            self.tx_clip.store(true, Ordering::Relaxed);
        }
        self.comp_gr_db.store(gr_db.to_bits(), Ordering::Relaxed);
        self.gate_is_open.store(gate_open, Ordering::Relaxed);
        self.push_scope_sample(tx_peak.max(tx_rms * 1.4));
    }

    #[inline]
    pub fn update_output_meters(&self, rms: f32, peak: f32, clipped: bool) {
        self.out_rms.store(rms.to_bits(), Ordering::Relaxed);
        self.out_peak.store(peak.to_bits(), Ordering::Relaxed);
        if clipped {
            self.out_clip.store(true, Ordering::Relaxed);
        }
        self.push_scope_sample(peak.max(rms * 1.4));
    }

    pub fn read_channel_meters(&self) -> ChannelMeterSnapshot {
        ChannelMeterSnapshot {
            in_rms: f32::from_bits(self.in_rms.load(Ordering::Relaxed)),
            in_peak: f32::from_bits(self.in_peak.load(Ordering::Relaxed)),
            in_clip: self.in_clip.swap(false, Ordering::Relaxed),
            tx_rms: f32::from_bits(self.tx_rms.load(Ordering::Relaxed)),
            tx_peak: f32::from_bits(self.tx_peak.load(Ordering::Relaxed)),
            tx_clip: self.tx_clip.swap(false, Ordering::Relaxed),
            out_rms: f32::from_bits(self.out_rms.load(Ordering::Relaxed)),
            out_peak: f32::from_bits(self.out_peak.load(Ordering::Relaxed)),
            out_clip: self.out_clip.swap(false, Ordering::Relaxed),
            comp_gr_db: f32::from_bits(self.comp_gr_db.load(Ordering::Relaxed)),
            gate_open: self.gate_is_open.load(Ordering::Relaxed),
        }
    }

    pub fn reset_meters(&self) {
        for a in [
            &self.in_rms,
            &self.in_peak,
            &self.tx_rms,
            &self.tx_peak,
            &self.out_rms,
            &self.out_peak,
            &self.comp_gr_db,
        ] {
            a.store(0.0f32.to_bits(), Ordering::Relaxed);
        }
        self.in_clip.store(false, Ordering::Relaxed);
        self.tx_clip.store(false, Ordering::Relaxed);
        self.out_clip.store(false, Ordering::Relaxed);
        self.gate_is_open.store(false, Ordering::Relaxed);
        for bin in &self.scope_bins {
            bin.store(0.0f32.to_bits(), Ordering::Relaxed);
        }
    }

    #[inline]
    pub fn is_effectively_muted(&self) -> bool {
        if self.muted.load(Ordering::Relaxed) || self.input_muted.load(Ordering::Relaxed) {
            return true;
        }
        if self.ptt_enabled.load(Ordering::Relaxed) && !self.ptt_pressed.load(Ordering::Relaxed) {
            return true;
        }
        false
    }
}

/// 2nd-order Direct Form II Transposed Biquad Filter (stack-allocated, zero heap).
#[derive(Debug, Clone, Copy)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Default for Biquad {
    fn default() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }
}

impl Biquad {
    fn configure_highpass(&mut self, sample_rate: f32, cutoff_hz: f32) {
        let fc = cutoff_hz.clamp(20.0, sample_rate * 0.45);
        let w0 = 2.0 * PI * fc / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / std::f32::consts::SQRT_2;

        let a0 = 1.0 + alpha;
        self.b0 = ((1.0 + cos_w0) * 0.5) / a0;
        self.b1 = (-(1.0 + cos_w0)) / a0;
        self.b2 = ((1.0 + cos_w0) * 0.5) / a0;
        self.a1 = (-2.0 * cos_w0) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    fn configure_low_shelf(&mut self, sample_rate: f32, freq_hz: f32, gain_db: f32) {
        let a = 10.0f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz.clamp(20.0, sample_rate * 0.45) / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / std::f32::consts::SQRT_2;
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        self.b0 = (a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha)) / a0;
        self.b1 = (2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0)) / a0;
        self.b2 = (a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha)) / a0;
        self.a1 = (-2.0 * ((a - 1.0) + (a + 1.0) * cos_w0)) / a0;
        self.a2 = ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha) / a0;
    }

    fn configure_peaking(&mut self, sample_rate: f32, freq_hz: f32, q: f32, gain_db: f32) {
        let a = 10.0f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz.clamp(20.0, sample_rate * 0.45) / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q.max(0.2));

        let a0 = 1.0 + alpha / a;
        self.b0 = (1.0 + alpha * a) / a0;
        self.b1 = (-2.0 * cos_w0) / a0;
        self.b2 = (1.0 - alpha * a) / a0;
        self.a1 = (-2.0 * cos_w0) / a0;
        self.a2 = (1.0 - alpha / a) / a0;
    }

    fn configure_high_shelf(&mut self, sample_rate: f32, freq_hz: f32, gain_db: f32) {
        let a = 10.0f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz.clamp(20.0, sample_rate * 0.45) / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / std::f32::consts::SQRT_2;
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        self.b0 = (a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha)) / a0;
        self.b1 = (-2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0)) / a0;
        self.b2 = (a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha)) / a0;
        self.a1 = (2.0 * ((a - 1.0) - (a + 1.0) * cos_w0)) / a0;
        self.a2 = ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha) / a0;
    }

    #[inline]
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        let mut z1 = self.b1 * x - self.a1 * y + self.z2;
        let mut z2 = self.b2 * x - self.a2 * y;
        // Flush denormals so silent passages never spike CPU on x86
        if z1.abs() < 1e-20 {
            z1 = 0.0;
        }
        if z2.abs() < 1e-20 {
            z2 = 0.0;
        }
        self.z1 = z1;
        self.z2 = z2;
        y
    }
}

/// Real-time, zero-allocation host-side Voice FX DSP chain:
/// 1. Input Gain Fader + Pre-DSP metering
/// 2. 2nd-order Butterworth High-Pass Filter (60–150 Hz)
/// 3. Smooth Envelope Noise Gate (threshold + release + 3 dB hysteresis)
/// 4. 3-Band Voice EQ (Low 100 Hz, Mid 1.2 kHz, High 6.0 kHz)
/// 5. Feed-forward Dynamics Compressor (Threshold, Ratio, Makeup + live GR meter)
/// 6. Processed/TX Gain + Soft Limiter (`tanh`) + Clickless Mute/PTT ramp
pub struct VoiceDspProcessor {
    sample_rate: f32,
    channels: usize,

    // Filters (stack-allocated for up to stereo)
    hpf: [Biquad; 2],
    cached_hpf_hz: f32,
    prev_hpf_on: bool,

    eq_low: [Biquad; 2],
    eq_mid: [Biquad; 2],
    eq_high: [Biquad; 2],
    cached_eq_low: f32,
    cached_eq_mid: f32,
    cached_eq_high: f32,
    prev_eq_on: bool,

    // Noise gate state
    env_level: f32,
    gate_gain: f32,
    gate_open: bool,
    hold_counter: u32,
    hold_samples: u32,
    env_attack: f32,
    env_release: f32,
    gate_attack_step: f32,
    gate_release_step: f32,
    cached_gate_release_ms: f32,

    // Compressor state
    comp_env_db: f32,
    comp_attack_coeff: f32,
    comp_release_coeff: f32,

    // Clickless mute/PTT ramp
    mute_gain: f32,
    mute_ramp_step: f32,
}

impl VoiceDspProcessor {
    pub fn new(sample_rate: u32, channels: usize) -> Self {
        let sr = (sample_rate.max(8000)) as f32;
        let ch = channels.clamp(1, 2);
        let default_hz = 85.0;

        let mut hpf = [Biquad::default(); 2];
        for bq in &mut hpf {
            bq.configure_highpass(sr, default_hz);
        }

        let default_gate_rel_ms = 140.0;
        Self {
            sample_rate: sr,
            channels: ch,
            hpf,
            cached_hpf_hz: default_hz,
            prev_hpf_on: false,

            eq_low: [Biquad::default(); 2],
            eq_mid: [Biquad::default(); 2],
            eq_high: [Biquad::default(); 2],
            cached_eq_low: 0.0,
            cached_eq_mid: 0.0,
            cached_eq_high: 0.0,
            prev_eq_on: false,

            env_level: 0.0,
            gate_gain: 1.0,
            gate_open: true,
            hold_counter: 0,
            hold_samples: (sr * 0.065) as u32,
            env_attack: (-1.0 / (sr * 0.002)).exp(),
            env_release: (-1.0 / (sr * 0.055)).exp(),
            gate_attack_step: 1.0 / (sr * 0.003).max(1.0),
            gate_release_step: 1.0 / (sr * (default_gate_rel_ms * 0.001)).max(1.0),
            cached_gate_release_ms: default_gate_rel_ms,

            comp_env_db: -90.0,
            comp_attack_coeff: (-1.0 / (sr * 0.005)).exp(), // 5 ms punchy voice attack
            comp_release_coeff: (-1.0 / (sr * 0.090)).exp(), // 90 ms smooth release

            mute_gain: 1.0,
            mute_ramp_step: 1.0 / (sr * 0.005).max(1.0),
        }
    }

    /// Process interleaved float samples in-place. Strictly zero allocations, zero locks.
    #[inline]
    pub fn process_in_place(&mut self, samples: &mut [f32], state: &SharedDspState) {
        // Update filter coefficients only when user changes knobs; reset state on bypass -> active
        let hpf_on = state.hpf_enabled.load(Ordering::Relaxed);
        if hpf_on && !self.prev_hpf_on {
            for bq in &mut self.hpf {
                bq.reset();
            }
        }
        self.prev_hpf_on = hpf_on;
        let hpf_hz = state.hpf_cutoff_hz();
        if hpf_on && (hpf_hz - self.cached_hpf_hz).abs() > 0.25 {
            for bq in &mut self.hpf {
                bq.configure_highpass(self.sample_rate, hpf_hz);
            }
            self.cached_hpf_hz = hpf_hz;
        }

        let eq_on = state.eq_enabled.load(Ordering::Relaxed);
        if eq_on && !self.prev_eq_on {
            for bq in &mut self.eq_low {
                bq.reset();
            }
            for bq in &mut self.eq_mid {
                bq.reset();
            }
            for bq in &mut self.eq_high {
                bq.reset();
            }
        }
        self.prev_eq_on = eq_on;
        if eq_on {
            let low = state.eq_low_db();
            if (low - self.cached_eq_low).abs() > 0.05 {
                for bq in &mut self.eq_low {
                    bq.configure_low_shelf(self.sample_rate, 100.0, low);
                }
                self.cached_eq_low = low;
            }
            let mid = state.eq_mid_db();
            if (mid - self.cached_eq_mid).abs() > 0.05 {
                for bq in &mut self.eq_mid {
                    bq.configure_peaking(self.sample_rate, 1200.0, 1.0, mid);
                }
                self.cached_eq_mid = mid;
            }
            let high = state.eq_high_db();
            if (high - self.cached_eq_high).abs() > 0.05 {
                for bq in &mut self.eq_high {
                    bq.configure_high_shelf(self.sample_rate, 6000.0, high);
                }
                self.cached_eq_high = high;
            }
        }

        let gate_on = state.gate_enabled.load(Ordering::Relaxed);
        let gate_thresh_db = state.gate_threshold_db();
        let open_thresh = db_to_linear(gate_thresh_db);
        let close_thresh = db_to_linear(gate_thresh_db - 3.0);
        let gate_rel_ms = state.gate_release_ms();
        if (gate_rel_ms - self.cached_gate_release_ms).abs() > 1.0 {
            self.gate_release_step = 1.0 / (self.sample_rate * (gate_rel_ms * 0.001)).max(1.0);
            self.cached_gate_release_ms = gate_rel_ms;
        }

        let comp_on = state.comp_enabled.load(Ordering::Relaxed);
        let comp_thresh = state.comp_threshold_db();
        let comp_ratio = state.comp_ratio();
        let comp_makeup = db_to_linear(state.comp_makeup_db());

        let limiter_on = state.limiter_enabled.load(Ordering::Relaxed);
        let in_gain = state.gain();
        let tx_gain = state.tx_gain();
        let muted = state.is_effectively_muted();

        let ch = self.channels;
        let frames = samples.len() / ch;

        let mut in_sum_sq = 0.0f32;
        let mut in_peak = 0.0f32;
        let mut in_clipped = false;

        let mut tx_sum_sq = 0.0f32;
        let mut tx_peak = 0.0f32;
        let mut tx_clipped = false;
        let mut max_gr_db = 0.0f32;

        for f in 0..frames {
            let base = f * ch;

            // 1. Input Gain + Pre-DSP metering + High-Pass Filter
            let mut detector = 0.0f32;
            for c in 0..ch {
                let mut x = samples[base + c];
                if !x.is_finite() {
                    x = 0.0;
                }
                x *= in_gain;

                let ia = x.abs();
                if ia > in_peak {
                    in_peak = ia;
                }
                if ia > 0.98 {
                    in_clipped = true;
                }
                in_sum_sq += x * x;

                if hpf_on {
                    x = self.hpf[c].process(x);
                }
                samples[base + c] = x;
                let a = x.abs();
                if a > detector {
                    detector = a;
                }
            }

            // 2. Smooth Envelope Noise Gate
            if detector > self.env_level {
                self.env_level =
                    self.env_attack * self.env_level + (1.0 - self.env_attack) * detector;
            } else {
                self.env_level =
                    self.env_release * self.env_level + (1.0 - self.env_release) * detector;
            }

            if gate_on {
                if self.env_level >= open_thresh {
                    self.gate_open = true;
                    self.hold_counter = self.hold_samples;
                } else if self.env_level < close_thresh {
                    if self.hold_counter > 0 {
                        self.hold_counter -= 1;
                    } else {
                        self.gate_open = false;
                    }
                }
                if self.gate_open {
                    self.gate_gain = (self.gate_gain + self.gate_attack_step).min(1.0);
                } else {
                    self.gate_gain = (self.gate_gain - self.gate_release_step).max(0.0);
                }
            } else {
                self.gate_open = true;
                self.gate_gain = 1.0;
            }

            // 3. Apply Gate + 3-Band Voice EQ + measure peak for Compressor
            let mut comp_det = 0.0f32;
            for c in 0..ch {
                let mut x = samples[base + c] * self.gate_gain;
                if eq_on {
                    x = self.eq_low[c].process(x);
                    x = self.eq_mid[c].process(x);
                    x = self.eq_high[c].process(x);
                }
                samples[base + c] = x;
                let a = x.abs();
                if a > comp_det {
                    comp_det = a;
                }
            }

            // 4. Feed-Forward Dynamics Compressor
            let comp_lin_gain = if comp_on {
                let level_db = linear_to_db(comp_det).max(-90.0);
                let coeff = if level_db > self.comp_env_db {
                    self.comp_attack_coeff
                } else {
                    self.comp_release_coeff
                };
                self.comp_env_db = coeff * self.comp_env_db + (1.0 - coeff) * level_db;

                let over = self.comp_env_db - comp_thresh;
                let gr = if over > 0.0 {
                    over * (1.0 - 1.0 / comp_ratio)
                } else {
                    0.0
                };
                if gr > max_gr_db {
                    max_gr_db = gr;
                }
                db_to_linear(-gr) * comp_makeup
            } else {
                1.0
            };

            // 5. Clickless Mute / PTT Envelope
            if muted {
                self.mute_gain = (self.mute_gain - self.mute_ramp_step).max(0.0);
            } else {
                self.mute_gain = (self.mute_gain + self.mute_ramp_step).min(1.0);
            }

            // 6. TX Fader + Optional Soft Limiter + Post-DSP Metering
            let final_scale = comp_lin_gain * tx_gain * self.mute_gain;
            for c in 0..ch {
                let driven = samples[base + c] * final_scale;
                if driven.abs() > 0.98 {
                    tx_clipped = true;
                }
                let out = if limiter_on {
                    soft_limit_tanh(driven)
                } else {
                    driven.clamp(-1.0, 1.0)
                };
                samples[base + c] = out;

                let a = out.abs();
                if a > tx_peak {
                    tx_peak = a;
                }
                tx_sum_sq += out * out;
            }
        }

        let count = (frames * ch).max(1) as f32;
        state.update_host_meters(
            (in_sum_sq / count).sqrt(),
            in_peak,
            in_clipped,
            (tx_sum_sq / count).sqrt(),
            tx_peak,
            tx_clipped,
            max_gr_db,
            self.gate_open && !muted,
        );
    }
}

/// Smooth unity-gain soft limiter: transparent below 0.70, smoothly saturates via `tanh`
/// toward a 0.995 ceiling so output strictly remains inside (-1.0, 1.0) without clipping.
#[inline]
pub fn soft_limit_tanh(x: f32) -> f32 {
    const KNEE: f32 = 0.70;
    const CEIL: f32 = 0.995;
    let ax = x.abs();
    if ax <= KNEE {
        x
    } else {
        let headroom = CEIL - KNEE;
        let excess = (ax - KNEE) / headroom;
        let limited = KNEE + headroom * excess.tanh();
        limited.copysign(x)
    }
}

#[inline]
pub fn db_to_linear(db: f32) -> f32 {
    10.0f32.powf(db * 0.05)
}

#[inline]
pub fn linear_to_db(linear: f32) -> f32 {
    if linear <= 1e-6 {
        -120.0
    } else {
        20.0 * linear.log10()
    }
}

/// Zero-allocation client-side Packet-Loss Concealment (PLC).
pub struct PacketLossConcealer {
    last_sample: [f32; 2],
    decay: f32,
    in_concealment: [bool; 2],
    fade_in_gain: [f32; 2],
    fade_in_step: f32,
}

impl PacketLossConcealer {
    pub fn new(sample_rate: u32) -> Self {
        let sr = sample_rate.max(8000) as f32;
        let decay = (-1.0 / (sr * 0.015)).exp();
        let fade_in_step = 1.0 / (sr * 0.002).max(1.0);
        Self {
            last_sample: [0.0; 2],
            decay,
            in_concealment: [false; 2],
            fade_in_gain: [1.0; 2],
            fade_in_step,
        }
    }

    #[inline]
    pub fn on_sample(&mut self, channel: usize, sample: f32) -> f32 {
        let c = channel.min(1);
        let out = if self.in_concealment[c] || self.fade_in_gain[c] < 1.0 {
            self.in_concealment[c] = false;
            self.fade_in_gain[c] = (self.fade_in_gain[c] + self.fade_in_step).min(1.0);
            self.last_sample[c] * (1.0 - self.fade_in_gain[c]) + sample * self.fade_in_gain[c]
        } else {
            sample
        };
        self.last_sample[c] = out;
        out
    }

    #[inline]
    pub fn on_underrun(&mut self, channel: usize) -> f32 {
        let c = channel.min(1);
        self.in_concealment[c] = true;
        self.fade_in_gain[c] = 0.0;
        self.last_sample[c] *= self.decay;
        if self.last_sample[c].abs() < 1e-6 {
            self.last_sample[c] = 0.0;
        }
        self.last_sample[c]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hpf_attenuates_low_frequency_hum() {
        let sr = 48_000u32;
        let state = SharedDspState::default();
        state.hpf_enabled.store(true, Ordering::Relaxed);
        state.set_hpf_cutoff_hz(140.0);
        state.gate_enabled.store(false, Ordering::Relaxed);

        let mut dsp = VoiceDspProcessor::new(sr, 1);
        let mut hum: Vec<f32> = (0..4800)
            .map(|i| 0.5 * (2.0 * PI * 50.0 * i as f32 / sr as f32).sin())
            .collect();
        dsp.process_in_place(&mut hum, &state);

        let tail_rms = (hum[2400..].iter().map(|x| x * x).sum::<f32>() / 2400.0).sqrt();
        assert!(
            tail_rms < 0.08,
            "50 Hz hum not attenuated enough: {tail_rms}"
        );
    }

    #[test]
    fn noise_gate_silences_quiet_background() {
        let sr = 48_000u32;
        let state = SharedDspState::default();
        state.hpf_enabled.store(false, Ordering::Relaxed);
        state.gate_enabled.store(true, Ordering::Relaxed);
        state.set_gate_threshold_db(-30.0);

        let mut dsp = VoiceDspProcessor::new(sr, 1);
        let mut quiet = vec![0.003f32; 14_400];
        dsp.process_in_place(&mut quiet, &state);
        assert!(quiet.last().unwrap().abs() < 1e-4);
    }

    #[test]
    fn compressor_applies_gain_reduction_above_threshold() {
        let sr = 48_000u32;
        let state = SharedDspState::default();
        state.hpf_enabled.store(false, Ordering::Relaxed);
        state.comp_enabled.store(true, Ordering::Relaxed);
        state.set_comp_threshold_db(-20.0);
        state.set_comp_ratio(4.0);
        state.set_comp_makeup_db(0.0);

        let mut dsp = VoiceDspProcessor::new(sr, 1);
        let mut loud: Vec<f32> = (0..4800)
            .map(|i| 0.8 * (2.0 * PI * 1000.0 * i as f32 / sr as f32).sin())
            .collect();
        dsp.process_in_place(&mut loud, &state);
        let meters = state.read_channel_meters();
        assert!(
            meters.comp_gr_db > 6.0,
            "Expected GR > 6 dB, got {}",
            meters.comp_gr_db
        );
    }

    #[test]
    fn soft_limiter_bounds_extreme_peaks() {
        assert!(soft_limit_tanh(10.0) < 1.0);
        assert!(soft_limit_tanh(-10.0) > -1.0);
        assert!((soft_limit_tanh(0.4) - 0.4).abs() < 1e-6);
    }

    #[test]
    fn plc_decays_smoothly_to_zero() {
        let mut plc = PacketLossConcealer::new(48_000);
        let s0 = plc.on_sample(0, 0.8);
        assert!((s0 - 0.8).abs() < 1e-5);
        let mut prev = s0;
        for _ in 0..4000 {
            let next = plc.on_underrun(0);
            assert!(next <= prev + 1e-6);
            prev = next;
        }
        assert!(prev < 0.01);
    }
}
