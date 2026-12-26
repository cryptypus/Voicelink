pub const RETURN_RATE: u32 = 16000;
pub const RETURN_SAMPLES: usize = 160; // 10 ms, mono PCM16

pub fn encode_reply(samples: &[f32; RETURN_SAMPLES]) -> [u8; RETURN_SAMPLES * 2] {
    let mut pcm = [0; RETURN_SAMPLES * 2];
    let (words, _) = pcm.as_chunks_mut::<2>();
    for (out, sample) in words.iter_mut().zip(samples) {
        *out = ((sample.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes();
    }
    pcm
}

pub fn decode_reply(data: &[u8]) -> Option<[f32; RETURN_SAMPLES]> {
    if data.len() != RETURN_SAMPLES * 2 {
        return None;
    }
    Some(std::array::from_fn(|i| {
        i16::from_le_bytes([data[2 * i], data[2 * i + 1]]) as f32 / 32768.0
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn return_frame_preserves_samples_and_rejects_partial_frames() {
        let signal = std::array::from_fn(|i| (i as f32 - 80.0) / 80.0);
        let bytes = encode_reply(&signal);
        let decoded = decode_reply(&bytes).unwrap();
        assert!(signal
            .iter()
            .zip(decoded)
            .all(|(input, output)| (input - output).abs() < 0.0001));
        assert!(decode_reply(&bytes[..100]).is_none());
    }
}
