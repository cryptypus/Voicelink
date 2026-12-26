use crate::dsp::{Controls, Processor, FRAME, RATE};
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
};
use ringbuf::{
    traits::{Consumer, Observer, Producer, Split},
    HeapCons, HeapProd, HeapRb,
};
use std::sync::{
    atomic::{AtomicBool, Ordering::Relaxed},
    Arc,
};

pub enum Pipe {
    Mic(HeapCons<f32>),
    Speaker(HeapProd<f32>),
}

pub struct LiveStream {
    _stream: Stream,
    failed: Arc<AtomicBool>,
}
impl LiveStream {
    pub fn failed(&self) -> bool {
        self.failed.load(Relaxed)
    }
}
fn loopback(device: &Device) -> bool {
    let name = device.name().unwrap_or_default().to_lowercase();
    [
        "stereo mix",
        "monitor of",
        "loopback",
        "blackhole",
        "cable output",
        ".monitor",
    ]
    .iter()
    .any(|part| name.contains(part))
}
fn devices(input: bool) -> Result<Vec<Device>, String> {
    let host = cpal::default_host();
    let list = if input {
        host.input_devices()
    } else {
        host.output_devices()
    }
    .map_err(|e| e.to_string())?;
    Ok(list.filter(|d| !input || !loopback(d)).collect())
}
pub fn names(input: bool) -> Result<Vec<String>, String> {
    Ok(devices(input)?
        .into_iter()
        .filter_map(|d| d.name().ok())
        .collect())
}

pub fn start(
    input: bool,
    name: Option<&str>,
    controls: Arc<Controls>,
) -> Result<(LiveStream, Pipe), String> {
    let host = cpal::default_host();
    let dev = if let Some(name) = name {
        devices(input)?
            .into_iter()
            .find(|d| d.name().ok().as_deref() == Some(name))
    } else if input {
        host.default_input_device()
    } else {
        host.default_output_device()
    }
    .ok_or("Audio device unavailable. Refresh devices and choose another.")?;
    if input && loopback(&dev) {
        return Err("Choose a physical microphone to prevent audio feedback.".into());
    }
    let default = if input {
        dev.default_input_config()
    } else {
        dev.default_output_config()
    }
    .map_err(|e| e.to_string())?;
    let mut config = default.config();
    if config.channels == 0 || config.sample_rate.0 == 0 {
        return Err("Invalid hardware format".into());
    }
    if let cpal::SupportedBufferSize::Range { min, max } = default.buffer_size() {
        config.buffer_size = cpal::BufferSize::Fixed(240u32.clamp(*min, *max));
    }
    let failed = Arc::new(AtomicBool::new(false));
    let build = |cfg: &StreamConfig| match default.sample_format() {
        SampleFormat::F32 => open::<f32>(&dev, cfg, input, controls.clone(), failed.clone()),
        SampleFormat::I16 => open::<i16>(&dev, cfg, input, controls.clone(), failed.clone()),
        SampleFormat::U16 => open::<u16>(&dev, cfg, input, controls.clone(), failed.clone()),
        SampleFormat::I32 => open::<i32>(&dev, cfg, input, controls.clone(), failed.clone()),
        fmt => Err(format!("Unsupported audio format {fmt:?}")),
    };
    let (stream, pipe) = build(&config).or_else(|_| build(&default.config()))?;
    stream.play().map_err(|e| e.to_string())?;
    Ok((
        LiveStream {
            _stream: stream,
            failed,
        },
        pipe,
    ))
}

// Each device owns its callback state and a dedicated SPSC queue. The network
// worker gets the opposite endpoint only after the replacement stream plays.
fn open<T: SizedSample + FromSample<f32>>(
    dev: &Device,
    cfg: &StreamConfig,
    input: bool,
    c: Arc<Controls>,
    failed: Arc<AtomicBool>,
) -> Result<(Stream, Pipe), String>
where
    f32: FromSample<T>,
{
    let (mut tx, mut rx) = HeapRb::<f32>::new(FRAME * 8).split();
    let channels = usize::from(cfg.channels);
    let rate = cfg.sample_rate.0 as f32;
    let err = move |_| failed.store(true, Relaxed);
    let mut phase = 0.0f32;
    let mut prev = 0.0f32;
    if input {
        let mut processor = Processor::default();
        let step = rate / RATE as f32;
        let stream = dev
            .build_input_stream(
                cfg,
                move |data: &[T], _| {
                    for frame in data.chunks_exact(channels) {
                        let current = frame.iter().map(|s| s.to_sample::<f32>()).sum::<f32>()
                            / channels as f32;
                        while phase < 1.0 {
                            let sample = processor.sample(prev + (current - prev) * phase, &c);
                            if c.joined.load(Relaxed) {
                                let _ = tx.try_push(sample);
                            }
                            phase += step;
                        }
                        phase -= 1.0;
                        prev = current;
                    }
                },
                err,
                None,
            )
            .map_err(|e| e.to_string())?;
        Ok((stream, Pipe::Mic(rx)))
    } else {
        let step = RATE as f32 / rate;
        let mut next = 0.0;
        let mut ready = false;
        let mut tone = 0.0;
        let mut remaining = 0.0f32;
        let mut sample_gain = 0.0f32;
        let mut meter = 0.0f32;
        let stream = dev
            .build_output_stream(
                cfg,
                move |data: &mut [T], _| {
                    let frequency = c.cue.swap(0, Relaxed);
                    if frequency > 0 {
                        tone = frequency as f32 * std::f32::consts::TAU;
                        remaining = 0.09;
                    }
                    let gain = if c.deaf.load(Relaxed) || !c.joined.load(Relaxed) {
                        0.0
                    } else {
                        c.peer.get()
                    };
                    if rx.occupied_len() > FRAME * 5 {
                        let _ = rx.skip(FRAME * 2);
                    }
                    for frame in data.chunks_exact_mut(channels) {
                        phase += step;
                        while phase >= 1.0 {
                            phase -= 1.0;
                            prev = next;
                            ready |= rx.occupied_len() >= FRAME * 2;
                            next = if ready {
                                rx.try_pop().unwrap_or_else(|| {
                                    ready = false;
                                    0.0
                                })
                            } else {
                                0.0
                            };
                        }
                        sample_gain += (gain - sample_gain).clamp(-0.005, 0.005);
                        let mut value = (prev + (next - prev) * phase) * sample_gain;
                        meter = (meter * 0.9994).max(value.abs());
                        if remaining > 0.0 {
                            let t = 0.09 - remaining;
                            value += (tone * t).sin() * remaining * (t * 300.0).min(1.0);
                            remaining -= 1.0 / rate;
                        }
                        frame.fill(T::from_sample(value.clamp(-1.0, 1.0)));
                    }
                    c.output.set(meter);
                },
                err,
                None,
            )
            .map_err(|e| e.to_string())?;
        Ok((stream, Pipe::Speaker(tx)))
    }
}
