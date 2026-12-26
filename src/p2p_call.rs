use crate::{
    audio::Pipe,
    crypto::{ACK, CHAT, LEAVE, PING, PONG, VOICE},
    dsp::{Controls, FRAME, RATE},
    network::{connect, Link, Request},
};
use ringbuf::{
    traits::{Consumer, Observer, Producer},
    HeapCons, HeapProd,
};
use rusty_opus::{Application, OpusDecoder, OpusEncoder};
use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

pub enum Command {
    Replace(Pipe),
    Message(String),
}
pub enum Event {
    Joined(String),
    Health { ping: u32, loss: f32, flags: u8 },
    Message(String),
    End(String),
}
pub struct Call {
    pub commands: Sender<Command>,
    pub events: Receiver<Event>,
    stop: Arc<AtomicBool>,
}
impl Drop for Call {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}
impl Call {
    pub fn start(request: Request, controls: Arc<Controls>) -> Result<Self, String> {
        let (commands, rx) = mpsc::channel();
        let (tx, events) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = stop.clone();
        thread::Builder::new()
            .name("VoiceLink UDP".into())
            .stack_size(8 * 1024 * 1024)
            .spawn(move || {
                let result = connect(request, &cancel).and_then(|link| {
                    if cancel.load(Relaxed) {
                        return Ok(());
                    }
                    link.socket
                        .set_nonblocking(true)
                        .map_err(|e| e.to_string())?;
                    let _ = tx.send(Event::Joined(link.name.clone()));
                    run(link, &controls, &cancel, rx, &tx)
                });
                let _ = tx.send(Event::End(
                    result.err().unwrap_or_else(|| "Peer left the call".into()),
                ));
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            commands,
            events,
            stop,
        })
    }
}
impl Link {
    fn send(&mut self, kind: u8, body: &[u8]) -> Result<(), String> {
        let packet = self.channel.seal(kind, body)?;
        match self.socket.send_to(&packet, self.peer) {
            Err(e) if e.kind() != std::io::ErrorKind::WouldBlock => Err(e.to_string()),
            _ => Ok(()),
        }
    }
}

struct Codec {
    encoder: Option<OpusEncoder>,
    decoder: Option<OpusDecoder>,
}
impl Codec {
    fn new() -> Self {
        let mut encoder = OpusEncoder::new(RATE as i32, 1, Application::Voip).ok();
        if let Some(enc) = &mut encoder {
            enc.bitrate_bps = 48000;
        }
        Self {
            encoder,
            decoder: OpusDecoder::new(RATE as i32, 1).ok(),
        }
    }
    fn encode(&mut self, samples: &[f32; FRAME], flags: u8, seq: u64) -> Vec<u8> {
        let mut data = seq.to_le_bytes().to_vec();
        data.push(flags);
        let mut buf = [0; 1100];
        if let Some(Ok(n)) = self
            .encoder
            .as_mut()
            .map(|enc| enc.encode(samples, FRAME, &mut buf))
        {
            data.push(1);
            data.extend_from_slice(&buf[..n]);
        } else {
            data.push(0);
            for s in samples {
                data.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
            }
        }
        data
    }
    fn decode(&mut self, body: &[u8]) -> Option<[f32; FRAME]> {
        let (&kind, data) = body.split_first()?;
        let mut out = [0.0; FRAME];
        match kind {
            1 if !data.is_empty() => {
                let n = self.decoder.as_mut()?.decode(data, FRAME, &mut out).ok()?;
                if n != FRAME {
                    return None;
                }
            }
            0 if data.len() == FRAME * 2 => {
                for (s, pair) in out.iter_mut().zip(data.as_chunks::<2>().0) {
                    *s = i16::from_le_bytes(*pair) as f32 / 32768.0;
                }
            }
            _ => return None,
        }
        Some(out)
    }
}

fn run(
    mut link: Link,
    c: &Controls,
    stop: &AtomicBool,
    commands: Receiver<Command>,
    events: &Sender<Event>,
) -> Result<(), String> {
    let mut mic: Option<HeapCons<f32>> = None;
    let mut speaker: Option<HeapProd<f32>> = None;
    let mut codec = Codec::new();
    let mut wire = [0u8; 1536];
    let mut frame = [0.0; FRAME];
    let start = Instant::now();
    let mut last_packet = start;
    let mut next_ping = start;
    let mut next_voice = start;
    let mut next_chat = start;
    let mut outbox: VecDeque<Vec<u8>> = VecDeque::new();
    let mut chat_id = 0u64;
    let mut last_chat = 0;
    let mut sent = 0u64;
    let mut last_voice = 0u64;
    let mut lost = 0u64;
    let mut ping = 0;
    let mut flags = 0;
    let mut report = start;
    while !stop.load(Relaxed) {
        for command in commands.try_iter().take(16) {
            match command {
                Command::Replace(Pipe::Mic(pipe)) => mic = Some(pipe),
                Command::Replace(Pipe::Speaker(pipe)) => speaker = Some(pipe),
                Command::Message(text) => {
                    if text.len() <= 1024 {
                        chat_id += 1;
                        let mut msg = chat_id.to_le_bytes().to_vec();
                        msg.extend_from_slice(text.as_bytes());
                        outbox.push_back(msg);
                    }
                }
            }
        }
        let now = Instant::now();
        if now >= next_voice {
            // A missing device transmits silence and never stalls incoming playback.
            frame.fill(0.);
            if let Some(input) = &mut mic {
                let extra = input.occupied_len().saturating_sub(FRAME * 3);
                if extra > 0 {
                    let _ = input.skip(extra);
                }
                if input.occupied_len() >= FRAME {
                    let _ = input.pop_slice(&mut frame);
                }
            }
            sent += 1;
            link.send(VOICE, &codec.encode(&frame, c.flags(), sent))?;
            next_voice += Duration::from_millis(10);
            if now.saturating_duration_since(next_voice) > Duration::from_millis(20) {
                next_voice = now + Duration::from_millis(10);
            }
        }
        if now >= next_ping {
            link.send(PING, &(start.elapsed().as_micros() as u64).to_le_bytes())?;
            next_ping = now + Duration::from_secs(1);
        }
        if let Some(text) = outbox.front().filter(|_| now >= next_chat) {
            link.send(CHAT, text)?;
            next_chat = now + Duration::from_millis(350);
        }
        for _ in 0..16 {
            let (n, from) = match link.socket.recv_from(&mut wire) {
                Ok(pair) => pair,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(e) => return Err(e.to_string()),
            };
            if from != link.peer {
                continue;
            }
            if let Some((proof, accept)) = &link.retry {
                if proof.as_slice() == &wire[..n] {
                    let _ = link.socket.send_to(accept, from);
                    continue;
                }
            }
            let Some((kind, body)) = link.channel.open(&wire[..n]) else {
                continue;
            };
            link.retry = None;
            last_packet = Instant::now();
            if kind == LEAVE {
                return Ok(());
            }
            let Some(prefix) = body.first_chunk::<8>() else {
                continue;
            };
            let value = u64::from_le_bytes(*prefix);
            match kind {
                VOICE if value > last_voice && body.len() >= 10 => {
                    let Some(samples) = codec.decode(&body[9..]) else {
                        continue;
                    };
                    lost += value - last_voice - 1;
                    last_voice = value;
                    flags = body[8];
                    if let Some(output) = &mut speaker {
                        if output.vacant_len() >= FRAME {
                            let _ = output.push_slice(&samples);
                        }
                    }
                }
                PING => link.send(PONG, prefix)?,
                PONG => {
                    ping =
                        ((start.elapsed().as_micros() as u64).saturating_sub(value) / 1000) as u32
                }
                CHAT if body.len() <= 1032 => {
                    if value > last_chat {
                        last_chat = value;
                        let _ = events.send(Event::Message(
                            String::from_utf8_lossy(&body[8..]).into_owned(),
                        ));
                    }
                    link.send(ACK, prefix)?;
                }
                ACK if outbox.front().is_some_and(|msg| msg.starts_with(prefix)) => {
                    outbox.pop_front();
                    next_chat = now;
                }
                _ => {}
            }
        }
        if now >= report {
            let loss = 100.0 * lost as f32 / last_voice.max(1) as f32;
            let _ = events.send(Event::Health { ping, loss, flags });
            report = now + Duration::from_millis(80);
        }
        if last_packet.elapsed() > Duration::from_secs(8) {
            return Err("Lost contact with peer".into());
        }
        thread::sleep(Duration::from_millis(1));
    }
    for _ in 0..3 {
        link.send(LEAVE, &[])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_codecs_round_trip_10ms() {
        let mut codec = Codec::new();
        let source = std::array::from_fn(|i| (i as f32 * 0.05).sin() * 0.5);
        for expected in [1, 0] {
            let frame = codec.encode(&source, 0, 1);
            assert_eq!(frame[9], expected);
            assert!(codec
                .decode(&frame[9..])
                .is_some_and(|s| s.iter().any(|x| x.abs() > 0.0001)));
            codec.encoder = None;
        }
    }
    // Exercise the real call workers without opening physical audio devices.
    #[test]
    fn duplex_voice_chat_and_live_replacement() -> Result<(), String> {
        use ringbuf::{traits::Split, HeapRb};
        let port = std::net::UdpSocket::bind("[::1]:0")
            .and_then(|s| s.local_addr())
            .map_err(|e| e.to_string())?
            .port();
        let launch = |target: Option<String>| {
            Call::start(
                Request {
                    name: "Test peer".into(),
                    target,
                    port,
                    room: 123,
                    password: "passphrase".to_owned().into(),
                },
                Arc::new(Controls::default()),
            )
        };
        let left = launch(None)?;
        let right = launch(Some("::1".into()))?;
        for call in [&left, &right] {
            match call.events.recv_timeout(Duration::from_secs(15)) {
                Ok(Event::Joined(name)) => assert_eq!(name, "Test peer"),
                Ok(Event::End(e)) => return Err(e),
                _ => return Err("Handshake timed out".into()),
            }
        }
        let attach = |call: &Call| -> Result<_, String> {
            let (mic, source) = HeapRb::<f32>::new(FRAME * 12).split();
            let (sink, speaker) = HeapRb::<f32>::new(FRAME * 32).split();
            for pipe in [Pipe::Mic(source), Pipe::Speaker(sink)] {
                call.commands
                    .send(Command::Replace(pipe))
                    .map_err(|e| e.to_string())?;
            }
            Ok((mic, speaker))
        };
        let (mut a, mut x) = attach(&left)?;
        for round in 0..2 {
            let (mut b, mut y) = attach(&right)?;
            let frame = std::array::from_fn::<_, FRAME, _>(|i| (i as f32 * 0.2).sin() * 0.5);
            let mut heard = [false; 2];
            let message = format!("round {round}");
            left.commands
                .send(Command::Message(message.clone()))
                .map_err(|e| e.to_string())?;
            let mut delivered = false;
            for _ in 0..150 {
                for input in [&mut a, &mut b] {
                    if input.vacant_len() >= FRAME {
                        let _ = input.push_slice(&frame);
                    }
                }
                for (idx, output) in [&mut x, &mut y].into_iter().enumerate() {
                    while let Some(sample) = output.try_pop() {
                        heard[idx] |= sample.abs() > 0.001;
                    }
                }
                delivered |= right
                    .events
                    .try_iter()
                    .any(|e| matches!(e,Event::Message(t) if t==message));
                if delivered && heard == [true, true] {
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
            assert!(delivered && heard == [true, true]);
        }
        Ok(())
    }
}
