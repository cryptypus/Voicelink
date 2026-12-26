use crate::dsp::{PacketLossConcealer, SharedDspState, VoiceDspProcessor};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, Device, SampleFormat, Stream, StreamConfig, SupportedStreamConfig};
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDeviceInfo {
    pub name: String,
    pub is_default: bool,
    pub is_virtual_cable: bool,
}

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("No audio device available: {0}")]
    NoDevice(String),
    #[error("Audio configuration error: {0}")]
    Config(String),
    #[error("Failed to open audio stream: {0}")]
    Stream(String),
}

/// Detect common virtual microphone / loopback audio cables across platforms.
pub fn is_virtual_cable_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("cable input")
        || lower.contains("vb-audio")
        || lower.contains("blackhole")
        || lower.contains("virtual")
        || lower.contains("voicemeeter")
        || lower.contains("voicelink")
}

/// Enumerate all available microphone/input devices.
pub fn list_input_devices() -> Vec<AudioDeviceInfo> {
    let host = cpal::default_host();
    let default_name = host.default_input_device().and_then(|d| d.name().ok());

    let mut out = Vec::new();
    if let Ok(devices) = host.input_devices() {
        for dev in devices {
            if let Ok(name) = dev.name() {
                let is_default = default_name.as_deref() == Some(name.as_str());
                let is_virtual_cable = is_virtual_cable_name(&name);
                out.push(AudioDeviceInfo {
                    name,
                    is_default,
                    is_virtual_cable,
                });
            }
        }
    }
    out
}

/// Enumerate all available playback/virtual-cable output devices.
pub fn list_output_devices() -> Vec<AudioDeviceInfo> {
    let host = cpal::default_host();
    let default_name = host.default_output_device().and_then(|d| d.name().ok());

    let mut out = Vec::new();
    if let Ok(devices) = host.output_devices() {
        for dev in devices {
            if let Ok(name) = dev.name() {
                let is_default = default_name.as_deref() == Some(name.as_str());
                let is_virtual_cable = is_virtual_cable_name(&name);
                out.push(AudioDeviceInfo {
                    name,
                    is_default,
                    is_virtual_cable,
                });
            }
        }
    }
    out
}

/// Choose the best default virtual output device (prefers VB-CABLE Input / BlackHole).
pub fn find_preferred_virtual_output() -> Option<String> {
    let outputs = list_output_devices();
    // Exact priority for VB-CABLE "CABLE Input" on Windows or BlackHole on macOS
    if let Some(d) = outputs.iter().find(|d| {
        let l = d.name.to_ascii_lowercase();
        l.contains("cable input") || l.contains("blackhole")
    }) {
        return Some(d.name.clone());
    }
    if let Some(d) = outputs.iter().find(|d| d.is_virtual_cable) {
        return Some(d.name.clone());
    }
    outputs.into_iter().find(|d| d.is_default).map(|d| d.name)
}

pub fn resolve_input_device(preferred: Option<&str>) -> Result<Device, AudioError> {
    let host = cpal::default_host();
    if let Some(name) = preferred {
        if let Ok(devices) = host.input_devices() {
            for dev in devices {
                if dev.name().ok().as_deref() == Some(name) {
                    return Ok(dev);
                }
            }
        }
    }
    host.default_input_device()
        .ok_or_else(|| AudioError::NoDevice("No microphone input device found.".to_string()))
}

/// Resolve an explicit input device by exact name (returns `NoDevice` if unplugged/missing),
/// or system default when `preferred` is `None`.
pub fn resolve_exact_input_device(preferred: Option<&str>) -> Result<Device, AudioError> {
    let host = cpal::default_host();
    if let Some(name) = preferred {
        if let Ok(devices) = host.input_devices() {
            for dev in devices {
                if dev.name().ok().as_deref() == Some(name) {
                    return Ok(dev);
                }
            }
        }
        return Err(AudioError::NoDevice(format!(
            "Microphone '{name}' is unavailable or unplugged."
        )));
    }
    host.default_input_device()
        .ok_or_else(|| AudioError::NoDevice("No microphone input device found.".to_string()))
}

/// Resolve a physical output device (headphones/speakers) for P2P Calls — never auto-routes
/// into virtual loopback cables unless explicitly chosen by the user.
pub fn resolve_physical_output_device(preferred: Option<&str>) -> Result<Device, AudioError> {
    let host = cpal::default_host();
    if let Some(name) = preferred {
        if let Ok(devices) = host.output_devices() {
            for dev in devices {
                if dev.name().ok().as_deref() == Some(name) {
                    return Ok(dev);
                }
            }
        }
        return Err(AudioError::NoDevice(format!(
            "Output device '{name}' is unavailable or unplugged."
        )));
    }
    if let Some(def) = host.default_output_device() {
        let is_virt = def
            .name()
            .map(|n| is_virtual_cable_name(&n))
            .unwrap_or(false);
        if !is_virt {
            return Ok(def);
        }
    }
    if let Ok(devices) = host.output_devices() {
        for dev in devices {
            if let Ok(name) = dev.name() {
                if !is_virtual_cable_name(&name) {
                    return Ok(dev);
                }
            }
        }
    }
    host.default_output_device().ok_or_else(|| {
        AudioError::NoDevice("No speaker or headphones output device found.".to_string())
    })
}

pub fn resolve_output_device(preferred: Option<&str>) -> Result<Device, AudioError> {
    let host = cpal::default_host();
    if let Some(name) = preferred {
        if let Ok(devices) = host.output_devices() {
            for dev in devices {
                if dev.name().ok().as_deref() == Some(name) {
                    return Ok(dev);
                }
            }
        }
    }
    // Prefer virtual cable automatically if no device explicitly selected
    if let Some(virt) = find_preferred_virtual_output() {
        if let Ok(devices) = host.output_devices() {
            for dev in devices {
                if dev.name().ok().as_deref() == Some(virt.as_str()) {
                    return Ok(dev);
                }
            }
        }
    }
    host.default_output_device()
        .ok_or_else(|| AudioError::NoDevice("No audio output device found.".to_string()))
}

/// Select the lowest-latency stream configuration matching `target_rate` if supported.
pub(crate) fn pick_stream_config(
    device: &Device,
    is_input: bool,
    target_rate: u32,
    desired_channels: u16,
    frame_samples: u32,
) -> Result<(StreamConfig, SampleFormat), AudioError> {
    let default_cfg: SupportedStreamConfig = if is_input {
        device
            .default_input_config()
            .map_err(|e| AudioError::Config(format!("Input config error: {e}")))?
    } else {
        device
            .default_output_config()
            .map_err(|e| AudioError::Config(format!("Output config error: {e}")))?
    };

    let sample_format = default_cfg.sample_format();
    let mut chosen_rate = default_cfg.sample_rate().0;
    let mut chosen_channels = default_cfg.channels();

    // Try to find a range supporting target_rate (48 kHz) and desired channel count
    let ranges: Vec<cpal::SupportedStreamConfigRange> = if is_input {
        device
            .supported_input_configs()
            .map(|it| it.collect())
            .unwrap_or_default()
    } else {
        device
            .supported_output_configs()
            .map(|it| it.collect())
            .unwrap_or_default()
    };

    if !ranges.is_empty() {
        let mut best_score = i32::MIN;
        for r in &ranges {
            if r.sample_format() != sample_format {
                continue;
            }
            let supports_target_rate =
                target_rate >= r.min_sample_rate().0 && target_rate <= r.max_sample_rate().0;
            let rate = if supports_target_rate {
                target_rate
            } else {
                r.max_sample_rate()
                    .0
                    .min(target_rate)
                    .max(r.min_sample_rate().0)
            };
            let mut score = 0;
            if rate == target_rate {
                score += 100;
            }
            if r.channels() == desired_channels {
                score += 50;
            } else if r.channels() >= desired_channels {
                score += 20;
            }
            if score > best_score {
                best_score = score;
                chosen_rate = rate;
                chosen_channels = r.channels();
            }
        }
    }

    // Request fixed low-latency buffer if device supports it; otherwise default
    let fixed_ok = ranges.iter().any(|c| match c.buffer_size() {
        cpal::SupportedBufferSize::Range { min, max } => {
            frame_samples >= *min && frame_samples <= *max
        }
        cpal::SupportedBufferSize::Unknown => false,
    });
    let buffer_size = if fixed_ok {
        BufferSize::Fixed(frame_samples)
    } else {
        BufferSize::Default
    };

    let cfg = StreamConfig {
        channels: chosen_channels,
        sample_rate: cpal::SampleRate(chosen_rate),
        buffer_size,
    };

    Ok((cfg, sample_format))
}

/// Zero-allocation linear resampler for mismatched hardware sample rates (e.g. 44.1 kHz <-> 48 kHz).
pub(crate) struct LinearResampler {
    ratio: f64, // input_rate / output_rate
    phase: f64,
    prev: [f32; 2],
    channels: usize,
}

impl LinearResampler {
    pub(crate) fn new(in_rate: u32, out_rate: u32, channels: usize) -> Self {
        Self {
            ratio: (in_rate.max(8000) as f64) / (out_rate.max(8000) as f64),
            phase: 0.0,
            prev: [0.0; 2],
            channels: channels.clamp(1, 2),
        }
    }

    /// Resample interleaved input frames into fixed stack output slice.
    /// Returns number of output samples written. Zero heap allocations.
    #[inline]
    pub(crate) fn process(&mut self, input: &[f32], output: &mut [f32]) -> usize {
        let ch = self.channels;
        let in_frames = input.len() / ch;
        let max_out_frames = output.len() / ch;
        if in_frames == 0 || max_out_frames == 0 {
            return 0;
        }

        let mut out_frames = 0;
        while out_frames < max_out_frames {
            let idx = self.phase as usize;
            if idx >= in_frames {
                break;
            }
            let frac = (self.phase - idx as f64) as f32;
            for c in 0..ch {
                let s0 = if idx == 0 {
                    self.prev[c]
                } else {
                    input[(idx - 1) * ch + c]
                };
                let s1 = input[idx * ch + c];
                output[out_frames * ch + c] = s0 + (s1 - s0) * frac;
            }
            out_frames += 1;
            self.phase += self.ratio;
        }

        // Save last input frame for seamless continuity across callbacks
        for c in 0..ch {
            self.prev[c] = input[(in_frames - 1) * ch + c];
        }
        self.phase -= in_frames as f64;
        if self.phase < 0.0 {
            self.phase = 0.0;
        }
        out_frames * ch
    }
}

/// Active Host microphone capture handle. Dropping this stops the `cpal` stream cleanly.
pub struct AudioCaptureHandle {
    _stream: Stream,
    pub device_name: String,
    pub hw_sample_rate: u32,
    pub device_disconnected: Arc<AtomicBool>,
}

/// Start low-latency Host microphone capture with zero-allocation DSP & lock-free SPSC ring buffer.
pub fn start_host_capture(
    preferred_device: Option<&str>,
    target_sample_rate: u32,
    target_channels: usize,
    frame_samples: usize,
    dsp_state: Arc<SharedDspState>,
) -> Result<(AudioCaptureHandle, HeapCons<f32>), AudioError> {
    let device = resolve_input_device(preferred_device)?;
    let device_name = device
        .name()
        .unwrap_or_else(|_| "Default Input".to_string());
    let target_ch = target_channels.clamp(1, 2);

    let (config, sample_format) = pick_stream_config(
        &device,
        true,
        target_sample_rate,
        target_ch as u16,
        frame_samples as u32,
    )?;

    let hw_rate = config.sample_rate.0;
    let hw_ch = config.channels as usize;

    // Lock-free SPSC ring buffer (~120 ms capacity to handle scheduling jitter without blocking)
    let rb_cap = (target_sample_rate as usize / 8).max(frame_samples * 16) * target_ch;
    let rb = HeapRb::<f32>::new(rb_cap);
    let (mut prod, cons) = rb.split();

    let device_disconnected = Arc::new(AtomicBool::new(false));
    let disc_flag = Arc::clone(&device_disconnected);

    let err_fn = move |_err: cpal::StreamError| {
        disc_flag.store(true, Ordering::Relaxed);
    };

    let mut dsp = VoiceDspProcessor::new(target_sample_rate, target_ch);
    let mut resampler = if hw_rate != target_sample_rate {
        Some(LinearResampler::new(hw_rate, target_sample_rate, target_ch))
    } else {
        None
    };

    // Helper closure executed strictly with stack buffers (zero heap allocation, zero locks)
    let mut process_f32_chunk = move |hw_samples: &[f32]| {
        const CHUNK_FRAMES: usize = 512;
        let mut stage_buf = [0.0f32; CHUNK_FRAMES * 2];
        let mut resampled_buf = [0.0f32; CHUNK_FRAMES * 4];

        let total_frames = hw_samples.len() / hw_ch.max(1);
        let mut offset = 0;

        while offset < total_frames {
            let n = (total_frames - offset).min(CHUNK_FRAMES);

            // Convert hardware channels -> target channels (mono downmix or stereo)
            for i in 0..n {
                let src_base = (offset + i) * hw_ch;
                if target_ch == 1 {
                    let mut sum = 0.0f32;
                    for c in 0..hw_ch {
                        sum += hw_samples[src_base + c];
                    }
                    stage_buf[i] = sum / hw_ch as f32;
                } else if hw_ch == 1 {
                    let s = hw_samples[src_base];
                    stage_buf[i * 2] = s;
                    stage_buf[i * 2 + 1] = s;
                } else {
                    stage_buf[i * 2] = hw_samples[src_base];
                    stage_buf[i * 2 + 1] = hw_samples[src_base + 1];
                }
            }

            let stage_slice = &mut stage_buf[..n * target_ch];
            if let Some(ref mut rs) = resampler {
                let written = rs.process(stage_slice, &mut resampled_buf);
                let out_slice = &mut resampled_buf[..written];
                dsp.process_in_place(out_slice, &dsp_state);
                let _ = prod.push_slice(out_slice);
            } else {
                dsp.process_in_place(stage_slice, &dsp_state);
                let _ = prod.push_slice(stage_slice);
            }

            offset += n;
        }
    };

    let stream = match sample_format {
        SampleFormat::F32 => device.build_input_stream(
            &config,
            move |data: &[f32], _| {
                process_f32_chunk(data);
            },
            err_fn,
            None,
        ),
        SampleFormat::I16 => device.build_input_stream(
            &config,
            move |data: &[i16], _| {
                let mut conv = [0.0f32; 1024];
                let mut idx = 0;
                while idx < data.len() {
                    // Align chunk to full hardware frames
                    let max_elems = (conv.len() / hw_ch.max(1)) * hw_ch.max(1);
                    let n = (data.len() - idx).min(max_elems);
                    for i in 0..n {
                        conv[i] = data[idx + i] as f32 / 32768.0;
                    }
                    process_f32_chunk(&conv[..n]);
                    idx += n;
                }
            },
            err_fn,
            None,
        ),
        SampleFormat::U16 => device.build_input_stream(
            &config,
            move |data: &[u16], _| {
                let mut conv = [0.0f32; 1024];
                let mut idx = 0;
                while idx < data.len() {
                    let max_elems = (conv.len() / hw_ch.max(1)) * hw_ch.max(1);
                    let n = (data.len() - idx).min(max_elems);
                    for i in 0..n {
                        conv[i] = (data[idx + i] as f32 - 32768.0) / 32768.0;
                    }
                    process_f32_chunk(&conv[..n]);
                    idx += n;
                }
            },
            err_fn,
            None,
        ),
        other => {
            return Err(AudioError::Config(format!(
                "Unsupported hardware input sample format: {other:?}"
            )));
        }
    }
    .map_err(|e| AudioError::Stream(format!("Failed to build input stream: {e}")))?;

    stream
        .play()
        .map_err(|e| AudioError::Stream(format!("Failed to start microphone capture: {e}")))?;

    Ok((
        AudioCaptureHandle {
            _stream: stream,
            device_name,
            hw_sample_rate: hw_rate,
            device_disconnected,
        },
        cons,
    ))
}

/// Lock-free coordination between network receiver thread and Client `cpal` playback callback.
pub struct JitterControl {
    pub primed: AtomicBool,
    pub target_samples: AtomicUsize,
    pub skip_samples: AtomicUsize,
    pub current_fill_samples: AtomicUsize,
    pub underrun_count: AtomicU64,
}

impl JitterControl {
    pub fn new(target_samples: usize) -> Self {
        Self {
            primed: AtomicBool::new(false),
            target_samples: AtomicUsize::new(target_samples),
            skip_samples: AtomicUsize::new(0),
            current_fill_samples: AtomicUsize::new(0),
            underrun_count: AtomicU64::new(0),
        }
    }
}

/// Active Client virtual-microphone playback handle.
pub struct AudioPlaybackHandle {
    _stream: Stream,
    pub device_name: String,
    pub hw_sample_rate: u32,
    pub device_disconnected: Arc<AtomicBool>,
    pub jitter: Arc<JitterControl>,
}

/// Start low-latency Client playback into the virtual audio cable (e.g. VB-CABLE Input).
pub fn start_client_playback(
    device: Device,
    stream_sample_rate: u32,
    stream_channels: usize,
    frame_samples: usize,
    target_jitter_packets: usize,
    meter_state: Arc<SharedDspState>,
) -> Result<(AudioPlaybackHandle, HeapProd<f32>), AudioError> {
    let device_name = device
        .name()
        .unwrap_or_else(|_| "Default Output".to_string());
    let src_ch = stream_channels.clamp(1, 2);

    let (config, sample_format) = pick_stream_config(
        &device,
        false,
        stream_sample_rate,
        src_ch as u16,
        frame_samples as u32,
    )?;

    let hw_rate = config.sample_rate.0;
    let hw_ch = config.channels as usize;

    // Lock-free SPSC ring buffer (~250 ms capacity)
    let rb_cap = (stream_sample_rate as usize / 4).max(frame_samples * 24) * src_ch;
    let rb = HeapRb::<f32>::new(rb_cap);
    let (prod, mut cons) = rb.split();

    let target_samples = target_jitter_packets.clamp(2, 8) * frame_samples * src_ch;
    let jitter = Arc::new(JitterControl::new(target_samples));
    let jitter_cb = Arc::clone(&jitter);

    let device_disconnected = Arc::new(AtomicBool::new(false));
    let disc_flag = Arc::clone(&device_disconnected);

    let err_fn = move |_err: cpal::StreamError| {
        disc_flag.store(true, Ordering::Relaxed);
    };

    let mut plc = PacketLossConcealer::new(stream_sample_rate);
    let mut consecutive_underrun_samples: usize = 0;

    // Simple fractional accumulator when hardware output sample rate differs from stream rate
    let rate_step = (stream_sample_rate as f64) / (hw_rate.max(8000) as f64);
    let mut resample_frac = 0.0f64;
    let mut cur_frame = [0.0f32; 2];
    let mut next_frame = [0.0f32; 2];
    let mut have_next = false;

    // Zero-allocation pull of one source frame from the lock-free ring buffer with PLC
    let mut pull_source_frame = move |out: &mut [f32; 2], had_underrun: &mut bool| {
        // Apply overflow drop request lock-free to shed stale latency immediately
        let to_skip = jitter_cb.skip_samples.swap(0, Ordering::Relaxed);
        if to_skip > 0 {
            let aligned = (to_skip / src_ch) * src_ch;
            let _ = cons.skip(aligned);
        }

        let avail = cons.occupied_len();
        jitter_cb
            .current_fill_samples
            .store(avail, Ordering::Relaxed);

        let primed = jitter_cb.primed.load(Ordering::Relaxed);
        if !primed {
            let target = jitter_cb.target_samples.load(Ordering::Relaxed);
            if avail >= target {
                jitter_cb.primed.store(true, Ordering::Relaxed);
            } else {
                for (c, slot) in out.iter_mut().enumerate().take(src_ch) {
                    *slot = plc.on_underrun(c);
                }
                return;
            }
        }

        if avail >= src_ch {
            consecutive_underrun_samples = 0;
            for (c, slot) in out.iter_mut().enumerate().take(src_ch) {
                let s = cons.try_pop().unwrap_or(0.0);
                *slot = plc.on_sample(c, s);
            }
        } else {
            *had_underrun = true;
            consecutive_underrun_samples = consecutive_underrun_samples.saturating_add(1);
            // If underrun lasts longer than 1 full frame, re-prime jitter buffer cleanly
            if consecutive_underrun_samples > frame_samples {
                jitter_cb.primed.store(false, Ordering::Relaxed);
                consecutive_underrun_samples = 0;
            }
            for (c, slot) in out.iter_mut().enumerate().take(src_ch) {
                *slot = plc.on_underrun(c);
            }
        }
    };

    let jitter_stats = Arc::clone(&jitter);
    let mut fill_output_f32 = move |out_buf: &mut [f32]| {
        let frames = out_buf.len() / hw_ch.max(1);
        let muted = meter_state.muted.load(Ordering::Relaxed)
            || meter_state.output_muted.load(Ordering::Relaxed);
        let out_gain = meter_state.output_gain();
        let mut had_underrun = false;
        let mut sum_sq = 0.0f32;
        let mut peak = 0.0f32;

        for f in 0..frames {
            let frame_vals = if hw_rate == stream_sample_rate {
                let mut v = [0.0f32; 2];
                pull_source_frame(&mut v, &mut had_underrun);
                v
            } else {
                if !have_next {
                    pull_source_frame(&mut cur_frame, &mut had_underrun);
                    pull_source_frame(&mut next_frame, &mut had_underrun);
                    have_next = true;
                }
                while resample_frac >= 1.0 {
                    cur_frame = next_frame;
                    pull_source_frame(&mut next_frame, &mut had_underrun);
                    resample_frac -= 1.0;
                }
                let t = resample_frac as f32;
                let mut v = [0.0f32; 2];
                for c in 0..src_ch {
                    v[c] = cur_frame[c] + (next_frame[c] - cur_frame[c]) * t;
                }
                resample_frac += rate_step;
                v
            };

            let base = f * hw_ch;
            for c in 0..hw_ch {
                let mut s = if src_ch == 1 {
                    frame_vals[0]
                } else if c < 2 {
                    frame_vals[c]
                } else {
                    0.0
                };
                s = if muted {
                    0.0
                } else {
                    crate::dsp::soft_limit_tanh(s * out_gain)
                };
                out_buf[base + c] = s;
                let a = s.abs();
                if a > peak {
                    peak = a;
                }
                sum_sq += s * s;
            }
        }

        if had_underrun {
            jitter_stats.underrun_count.fetch_add(1, Ordering::Relaxed);
        }

        let count = out_buf.len().max(1) as f32;
        let rms = (sum_sq / count).sqrt();
        meter_state.update_output_meters(rms, peak, peak > 0.98);
    };

    let stream = match sample_format {
        SampleFormat::F32 => device.build_output_stream(
            &config,
            move |data: &mut [f32], _| {
                fill_output_f32(data);
            },
            err_fn,
            None,
        ),
        SampleFormat::I16 => device.build_output_stream(
            &config,
            move |data: &mut [i16], _| {
                let mut tmp = [0.0f32; 1024];
                let mut idx = 0;
                while idx < data.len() {
                    let max_elems = (tmp.len() / hw_ch.max(1)) * hw_ch.max(1);
                    let n = (data.len() - idx).min(max_elems);
                    fill_output_f32(&mut tmp[..n]);
                    for i in 0..n {
                        data[idx + i] = (tmp[i].clamp(-1.0, 1.0) * 32767.0) as i16;
                    }
                    idx += n;
                }
            },
            err_fn,
            None,
        ),
        SampleFormat::U16 => device.build_output_stream(
            &config,
            move |data: &mut [u16], _| {
                let mut tmp = [0.0f32; 1024];
                let mut idx = 0;
                while idx < data.len() {
                    let max_elems = (tmp.len() / hw_ch.max(1)) * hw_ch.max(1);
                    let n = (data.len() - idx).min(max_elems);
                    fill_output_f32(&mut tmp[..n]);
                    for i in 0..n {
                        let s = ((tmp[i].clamp(-1.0, 1.0) + 1.0) * 0.5 * 65535.0) as u16;
                        data[idx + i] = s;
                    }
                    idx += n;
                }
            },
            err_fn,
            None,
        ),
        other => {
            return Err(AudioError::Config(format!(
                "Unsupported hardware output sample format: {other:?}"
            )));
        }
    }
    .map_err(|e| AudioError::Stream(format!("Failed to build output stream: {e}")))?;

    stream
        .play()
        .map_err(|e| AudioError::Stream(format!("Failed to start virtual output playback: {e}")))?;

    Ok((
        AudioPlaybackHandle {
            _stream: stream,
            device_name,
            hw_sample_rate: hw_rate,
            device_disconnected,
            jitter,
        },
        prod,
    ))
}

/// Play a clean ~550 ms two-tone sine chime (A5 -> E6) directly into the selected
/// virtual microphone output device (e.g. `CABLE Input`) to verify VB-CABLE routing.
/// Updates `meter_state` live during playback and returns `(device_name, is_virtual_cable)`.
pub fn play_output_test_ping(
    preferred_device: Option<&str>,
    meter_state: Arc<SharedDspState>,
) -> Result<(String, bool), AudioError> {
    let device = resolve_output_device(preferred_device)?;
    let device_name = device
        .name()
        .unwrap_or_else(|_| "Default Output".to_string());
    let is_virtual = is_virtual_cable_name(&device_name);

    let default_cfg = device
        .default_output_config()
        .map_err(|e| AudioError::Config(format!("Output config error: {e}")))?;

    let sample_format = default_cfg.sample_format();
    let sample_rate = default_cfg.sample_rate().0;
    let channels = default_cfg.channels() as usize;
    let config: StreamConfig = default_cfg.into();

    let total_frames = ((sample_rate as f32) * 0.56) as usize;
    let split_frame = ((sample_rate as f32) * 0.16) as usize;
    let done = Arc::new(AtomicBool::new(false));
    let done_cb = Arc::clone(&done);

    let mut frame_idx: usize = 0;

    let mut synth_f32 = move |out: &mut [f32]| {
        let ch = channels.max(1);
        let frames = out.len() / ch;
        let sr = sample_rate.max(8000) as f32;
        let mut sum_sq = 0.0f32;
        let mut peak = 0.0f32;

        for f in 0..frames {
            let s = if frame_idx < total_frames {
                let t = frame_idx as f32 / sr;
                // Pleasant two-tone studio chime: A5 (880 Hz) -> E6 (1318.5 Hz)
                let val = if frame_idx < split_frame {
                    let local_t = t;
                    let attack = (local_t / 0.008).min(1.0);
                    let decay = (-local_t * 14.0).exp();
                    let tone = (2.0 * std::f32::consts::PI * 880.0 * local_t).sin()
                        + 0.25 * (2.0 * std::f32::consts::PI * 1760.0 * local_t).sin();
                    tone * attack * decay * 0.34
                } else {
                    let local_t = (frame_idx - split_frame) as f32 / sr;
                    let attack = (local_t / 0.008).min(1.0);
                    let decay = (-local_t * 8.5).exp();
                    let tone = (2.0 * std::f32::consts::PI * 1318.5 * local_t).sin()
                        + 0.20 * (2.0 * std::f32::consts::PI * 2637.0 * local_t).sin();
                    tone * attack * decay * 0.36
                };
                frame_idx += 1;
                val
            } else {
                done_cb.store(true, Ordering::Relaxed);
                0.0
            };

            let base = f * ch;
            for c in 0..ch {
                out[base + c] = s;
            }
            let a = s.abs();
            if a > peak {
                peak = a;
            }
            sum_sq += s * s;
        }

        let rms = (sum_sq / frames.max(1) as f32).sqrt();
        meter_state.update_output_meters(rms, peak, false);
    };

    let err_fn = |_err: cpal::StreamError| {};

    let stream = match sample_format {
        SampleFormat::F32 => device.build_output_stream(
            &config,
            move |data: &mut [f32], _| synth_f32(data),
            err_fn,
            None,
        ),
        SampleFormat::I16 => device.build_output_stream(
            &config,
            move |data: &mut [i16], _| {
                let mut tmp = [0.0f32; 1024];
                let mut idx = 0;
                let ch = channels.max(1);
                while idx < data.len() {
                    let max_elems = (tmp.len() / ch) * ch;
                    let n = (data.len() - idx).min(max_elems);
                    synth_f32(&mut tmp[..n]);
                    for i in 0..n {
                        data[idx + i] = (tmp[i].clamp(-1.0, 1.0) * 32767.0) as i16;
                    }
                    idx += n;
                }
            },
            err_fn,
            None,
        ),
        SampleFormat::U16 => device.build_output_stream(
            &config,
            move |data: &mut [u16], _| {
                let mut tmp = [0.0f32; 1024];
                let mut idx = 0;
                let ch = channels.max(1);
                while idx < data.len() {
                    let max_elems = (tmp.len() / ch) * ch;
                    let n = (data.len() - idx).min(max_elems);
                    synth_f32(&mut tmp[..n]);
                    for i in 0..n {
                        data[idx + i] = ((tmp[i].clamp(-1.0, 1.0) + 1.0) * 0.5 * 65535.0) as u16;
                    }
                    idx += n;
                }
            },
            err_fn,
            None,
        ),
        other => {
            return Err(AudioError::Config(format!(
                "Unsupported output sample format: {other:?}"
            )));
        }
    }
    .map_err(|e| AudioError::Stream(format!("Failed to open test output stream: {e}")))?;

    stream
        .play()
        .map_err(|e| AudioError::Stream(format!("Failed to play test ping: {e}")))?;

    let start = std::time::Instant::now();
    while !done.load(Ordering::Relaxed)
        && start.elapsed()
            < std::time::Duration::from_secs_f32(total_frames as f32 / sample_rate as f32 + 1.0)
    {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }

    drop(stream);
    if !done.load(Ordering::Relaxed) {
        return Err(AudioError::Stream("Monitor playback timed out".into()));
    }
    Ok((device_name, is_virtual))
}
