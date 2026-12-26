use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{
    aead::{Aead, Payload},
    ChaCha20Poly1305, KeyInit, Nonce,
};
use zeroize::Zeroizing;

pub const MAGIC: &[u8; 4] = b"VLC2";
pub const PROOF: u8 = 3;
pub const ACCEPT: u8 = 4;
pub const VOICE: u8 = 5;
pub const PING: u8 = 6;
pub const PONG: u8 = 7;
pub const CHAT: u8 = 8;
pub const LEAVE: u8 = 9;
pub const ACK: u8 = 10;

// Fresh challenges from both parties bind each key to one attempt. A single
// counter covers every encrypted packet in one direction, including proofs.
pub struct Channel {
    key: Zeroizing<[u8; 32]>,
    outbound: u32,
    sent: u64,
    received: ReplayWindow,
}
impl Channel {
    pub fn new(pass: &str, challenges: &[u8; 32], creator: bool) -> Result<Self, String> {
        let params = Params::new(19456, 2, 1, Some(32)).map_err(|e| e.to_string())?;
        let mut key = Zeroizing::new([0; 32]);
        Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
            .hash_password_into(pass.as_bytes(), challenges, key.as_mut())
            .map_err(|e| e.to_string())?;
        Ok(Self {
            key,
            outbound: u32::from(creator),
            sent: 0,
            received: ReplayWindow::new(),
        })
    }
    fn cipher(&self) -> ChaCha20Poly1305 {
        ChaCha20Poly1305::new(self.key.as_ref().into())
    }
    fn nonce(direction: u32, sequence: u64) -> Nonce {
        let mut nonce = Nonce::default();
        nonce[..4].copy_from_slice(&direction.to_le_bytes());
        nonce[4..].copy_from_slice(&sequence.to_le_bytes());
        nonce
    }
    pub fn seal(&mut self, kind: u8, body: &[u8]) -> Result<Vec<u8>, String> {
        self.sent = self.sent.checked_add(1).ok_or("Start a fresh call")?;
        let mut packet = MAGIC.to_vec();
        packet.push(kind);
        packet.extend_from_slice(&self.sent.to_le_bytes());
        let data = self
            .cipher()
            .encrypt(
                &Self::nonce(self.outbound, self.sent),
                Payload {
                    msg: body,
                    aad: &packet,
                },
            )
            .map_err(|_| "Encryption failed")?;
        packet.extend_from_slice(&data);
        Ok(packet)
    }
    pub fn open(&mut self, packet: &[u8]) -> Option<(u8, Vec<u8>)> {
        if !packet.starts_with(MAGIC) {
            return None;
        }
        let seq = u64::from_le_bytes(packet.get(5..13)?.try_into().ok()?);
        if self.received.check(seq) != ReplayCheck::Accept {
            return None;
        }
        let body = self
            .cipher()
            .decrypt(
                &Self::nonce(self.outbound ^ 1, seq),
                Payload {
                    msg: &packet[13..],
                    aad: &packet[..13],
                },
            )
            .ok()?;
        self.received.commit(seq);
        Some((packet[4], body))
    }
}
/// 128-packet sliding anti-replay window (RFC 6479 / WireGuard style).
#[derive(Debug, Default, Clone)]
pub struct ReplayWindow {
    initialized: bool,
    highest_seq: u64,
    bitmap: u128,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplayCheck {
    Accept,
    Duplicate,
    TooOld,
}

impl ReplayWindow {
    pub const WINDOW_SIZE: u64 = 128;

    pub fn new() -> Self {
        Self::default()
    }

    /// Read-only pre-check before AEAD verification.
    pub fn check(&self, seq: u64) -> ReplayCheck {
        if !self.initialized {
            return ReplayCheck::Accept;
        }
        if seq > self.highest_seq {
            return ReplayCheck::Accept;
        }
        let diff = self.highest_seq - seq;
        if diff >= Self::WINDOW_SIZE {
            return ReplayCheck::TooOld;
        }
        if (self.bitmap >> diff) & 1 == 1 {
            return ReplayCheck::Duplicate;
        }
        ReplayCheck::Accept
    }

    /// Commit sequence number ONLY after AEAD authentication succeeds.
    pub fn commit(&mut self, seq: u64) {
        if !self.initialized {
            self.initialized = true;
            self.highest_seq = seq;
            self.bitmap = 1;
            return;
        }
        if seq > self.highest_seq {
            let shift = seq - self.highest_seq;
            if shift >= Self::WINDOW_SIZE {
                self.bitmap = 1;
            } else {
                self.bitmap = (self.bitmap << shift) | 1;
            }
            self.highest_seq = seq;
        } else {
            let diff = self.highest_seq - seq;
            if diff < Self::WINDOW_SIZE {
                self.bitmap |= 1u128 << diff;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn simultaneous_voice_and_chat() -> Result<(), String> {
        let mut a = Channel::new("room password", &[7; 32], true)?;
        let mut b = Channel::new("room password", &[7; 32], false)?;
        let mut wrong = Channel::new("other", &[7; 32], true)?;
        let x = a.seal(VOICE, b"first")?;
        let y = b.seal(VOICE, b"second")?;
        assert!(wrong.open(&y).is_none());
        assert_eq!(a.open(&y), Some((VOICE, b"second".to_vec())));
        let mut bad = x.clone();
        bad[4] = LEAVE;
        assert!(b.open(&bad).is_none());
        assert_eq!(b.open(&x), Some((VOICE, b"first".to_vec())));
        assert!(b.open(&x).is_none());
        let delayed = a.seal(CHAT, b"message")?;
        for _ in 0..128 {
            assert!(b.open(&a.seal(VOICE, b"")?).is_some());
        }
        assert!(b.open(&delayed).is_none());
        Ok(())
    }
}
