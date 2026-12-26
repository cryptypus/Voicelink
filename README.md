# VoiceLink

VoiceLink is a Rust desktop app for direct, encrypted, one-to-one voice calls and text chat on Windows, macOS and Linux. Both people can speak at once. Voice, chat, and connection checks share one UDP socket. The application uses no signaling server or relay.

## Start a call

1. Use this version on both computers. Choose a display name, microphone and headphones. Use **Mic test** to check input level and **Test sound** to verify playback.
2. Select **Create call** and set a room passphrase. The default UDP port is **48001**. Click the LAN, IPv6 or Tailscale address chip to copy an invite. Share the passphrase separately.
3. On the other computer, choose **Join call**. Paste the invite or type the peer’s IPv4 address, IPv6 address, Tailscale address or DNS name. Enter the same passphrase and join.
4. Use **Mute** to silence your microphone. **Deafen** silences incoming and outgoing audio and preserves your previous mute setting. **Leave call** ends the session.

An invite looks like `voicelink://[2001:db8::1]:48001/1234567890abcdef`. The last component identifies this room and changes after hang-up. For direct Internet connections the creator needs a reachable address and inbound UDP access on the selected port. With NAT, forward the port or use a shared Tailscale network.

## During a call

- Use the menus beside **Mute** and **Deafen** to change one device at a time. If a stream fails, VoiceLink tries the system default while keeping the session connected. Refresh devices after reconnecting a headset.
- **Settings** includes voice sensitivity, the audio filters, both gains, optional call sounds, and global shortcuts. Click a shortcut and press a key or side button. Push-to-talk release delay ranges from 0 to 500 ms.
- Global shortcuts use Windows key state, macOS Input Monitoring, or X11 on Linux. On Ubuntu choose an Xorg session for global shortcuts. On macOS allow microphone access and enable Input Monitoring for the launching app when prompted.
- The speaking indicators follow local and remote voice activity. Use headphones to prevent acoustic feedback. The app keeps microphone capture and playback queues separate.
- **Chat** accepts plain text and HTTP(S) links. Messages are encrypted, acknowledged and retried during the call. VoiceLink keeps the most recent 200 messages in memory and clears them on leave.

Settings live in `calls.toml` in the platform’s VoiceLink configuration directory. The passphrase can be saved through **Remember in system keyring**. For Linux this requires an available Secret Service provider.

## Build and test

Install stable Rust with Cargo. macOS also requires Xcode Command Line Tools. On Ubuntu install the native libraries first.

```bash
sudo apt-get update
sudo apt-get install build-essential pkg-config libasound2-dev libdbus-1-dev libssl-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev
```

```bash
cargo run --release --locked
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The duplex integration test uses IPv6 loopback and synthetic microphone samples. To verify hardware, speak simultaneously from two computers and switch one headset during the call. Check that the timer continues, both speaking indicators move, and a message arrives at each end.

## Transport

VoiceLink uses 10 ms frames of 48 kHz mono audio, Opus encoding with a PCM16 fallback, and one lock-free ring buffer per audio stream. Each party contributes fresh random challenge bytes for Argon2id key derivation. Both peers demonstrate possession of the session key through authenticated handshake messages. ChaCha20-Poly1305 authenticates voice, chat and control packets with directional 96-bit nonces. Each receiving peer checks a 128-packet replay window. Session key bytes use zeroizing storage.

## License

[MIT](LICENSE)
