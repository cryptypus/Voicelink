# VoiceLink `v1.3.0` Release Notes

> **Desktop Note:** There are **no functional code changes** for Windows, macOS, or Linux in `v1.3.0`. Desktop packages are rebuilt only to align all platforms to `v1.3.0` (replacing the previous mismatched `v2.1.0` version strings). All feature upgrades in this release are for **Android**.

## Android Highlights (`v1.3.0`, `versionCode = 19`)

### Liquid Mist Glass UI
- Redesigned dark and light themes around a calm translucent glass aesthetic:
  - **Dark:** Velvet graphite (`#0B0B10`), smoked translucent glass cards, subtle lavender/periwinkle/mauve ambient glows, soft periwinkle-iris accent (`#9BA5FF`), and muted sage-mint status dots.
  - **Light:** Pearl alabaster (`#F1F2F7`), frosted white glass cards, and soft iris accent (`#5B63E0`).
- Removed nested wireframe double-borders in favor of hairline outer rims and borderless tonal inner controls, with continuous diagonal glass sheen.
- Added real frosted window backdrop blur (`blurBehindRadius`) on modal sheets (Settings, Audio Devices, Call Controls) on Android 12+.
- Replaced the solid green call setup button with a minimalist transparent glass orb (`LiquidCallButton`) with upper refraction sheen and haptic spring press.
- Simplified the top header to a compact live-status pill on the left and a circular Settings button on the right (removing the redundant logo/title bar).
- Added a custom spring-animated `GlassSwitch`, peak-hold gradient `MeterBarView`, and cached zero-allocation custom `onDraw()` paths across views.

### Navigation & Responsiveness
- Replaced tab re-inflation with a persistent 3-page gesture pager (`Stream` ↔ `Studio` ↔ `Call`) driven by `translationX` with velocity-seeded critically damped spring settle and mid-flight grab support.
- Linked the floating bottom pill bar lens **1:1** to swipe drag position with elastic stretch and blended icon/label tinting.
- Added `OnBackPressedCallback` support to smoothly return to the `Call` tab before exiting.
- Eliminated full-screen rebuilds on typing, toggle flips, and telemetry ticks for smoother frame pacing.

### P2P Call, Invites & Streaming Fixes
- Listed **all** available local network interfaces vertically in Host setup (Tailscale, Wi-Fi/LAN, Ethernet, other IPv4, IPv6) with radio selection, Refresh button, and Invite Link preview with Copy & Share.
- Automatically strips `voicelink://` (and parses `host:port` / `[ipv6]:port`) on direct paste or clipboard Paste button across **both** Call → Join and Stream, syncing the UDP port field automatically.
- Fixed live streaming status reporting (`starting`, `handshaking`, `listening`, `live`, `disconnected`) with pulsing status dot across the top bar, Stream hero card, and foreground notification.
- Added lazy monitor-track creation in `VlkStreamEngine` and automatic foreground service / audio route cleanup when a call or stream ends naturally.
- Streamlined the active call stage to a single spacious 5-button glass bottom dock (`Mute`, `Cam`, `Speaker`, `Share`, `End`), header `•••` Call Controls sheet, and clickable RTT chip to peek at Studio without hanging up (with a Return-to-Call banner).

### Vertical Studio & Audio Device Routing
- Reorganized Studio into a purely vertical stack of glass cards (no horizontal chip rail):
  - **Live Signal Activity:** mirrored waveform scope (`WaveformScopeView`) + `IN` / `TX` / `OUT` peak-hold meters + `GATE`, `GR`, and `CLIP` badges.
  - **Audio Devices:** real Input & Output device picker powered by `VlkRouting` with `AudioDeviceCallback` auto-refresh, API 31+ `setCommunicationDevice`, and a 1-tap `Test Ping` button.
  - **Mixer & Levels:** Input Gain, TX Gain, Output/Peer Volume, Master Mute, Deafen, Monitor Self, Push-to-Talk pad (`NO_SWIPE`), and inline Mic Check + Loopback.
  - **Voice FX & DSP:** `Flat`, `Clean`, `Broadcast`, and `Crisp` presets plus expandable sliders for High-Pass Filter (60–150 Hz), Noise Gate, 3-Band EQ, Compressor, and Soft Limiter (`tanh`).
  - **Call Tuning:** Call Sound Cues toggle and Auto VAD toggle + threshold slider.
  - **Stats & Diagnostics:** smoothed RTT sparkline (`LatencyGraphView`), live telemetry counters, and Event & Security Log.

### Settings Sheet & Public Call Notification
- Replaced the top-right Light/Dark button with a **Settings** gear button opening a blurred modal sheet containing **Appearance**, **Network** (all local IPs + copy + mDNS peers), **Security** (cipher suite, active session key fingerprint, Remember Secret toggles), and **About & Device** (Stats remain strictly in Studio).
- Upgraded `VlkService` to a public phone-style ongoing call notification (`CATEGORY_CALL`, `VISIBILITY_PUBLIC`) with live chronometer and vector action buttons for **Mute/Unmute**, **Speaker/Earpiece**, and **Disconnect**.

## Desktop Changes (Version Alignment Only)
- **No `src/` or `build.rs` code changes** from `v1.2.1` (`09b23c1`).
- Aligned version strings from `2.1.0` → `1.3.0` in `Cargo.toml`, `Cargo.lock`, `installer/voicelink.iss`, `.github/workflows/release.yml`, and `README.md`.
- Note: The previous `v2.1.0` tag mismatch on GitHub was already corrected to `v1.2.1` with matching release asset filenames and `SHA256SUMS.txt`.

## Compatibility & Protocol
- Wire-compatible with VoiceLink desktop `VLK1` (48 kHz PCM16, Argon2id KDF, X25519 PFS, ChaCha20-Poly1305 AEAD, domain-separated screen `0x16` and camera `0x18` subkeys).
- Android minimum: Android 7.0 (`minSdk = 24`, `targetSdk = 34`).
