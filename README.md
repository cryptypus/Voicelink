<div align="center">

<img src="images/banner.png" alt="VoiceLink Banner" width="100%" />

<br />
<br />

<img src="images/logo.png" alt="VoiceLink Logo" width="96" height="96" />

# VoiceLink

**Low-latency, end-to-end encrypted virtual microphone relay and P2P voice calls in Rust.**  


[![Release](https://img.shields.io/badge/Release-v1.3.0-10B981?style=for-the-badge)](https://github.com/cryptypus/Voicelink/releases/tag/v1.3.0)
[![CI](https://img.shields.io/badge/CI-Windows%20%7C%20macOS%20%7C%20Linux-3B82F6?style=for-the-badge)](.github/workflows/ci.yml)
[![Encryption](https://img.shields.io/badge/E2EE-Argon2id%20%2B%20ChaCha20-10B981?style=for-the-badge)](#security)
[![License: MIT](https://img.shields.io/badge/License-MIT-9CA3AF?style=for-the-badge)](LICENSE)

[Installation](#installation) • [Screenshots](#screenshots) • [Features](#features) • [Quick Start](#quick-start) • [Security](#security)

</div>

---

```text
Audio Relay (UDP 48000):  Your Mic ─► VoiceLink Host ─[E2EE]─► VoiceLink Client ─► Virtual Mic (VB-CABLE / BlackHole)
P2P Call    (UDP 48001):  You ◄────────────────────[Full-Duplex E2EE]────────────────────► Friend
```

---

## Installation

### Quick Install

**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/cryptypus/Voicelink/main/installer/install.ps1 | iex
```

**macOS & Ubuntu:**
```bash
curl -fsSL https://raw.githubusercontent.com/cryptypus/Voicelink/main/installer/install.sh | bash
```

### Prebuilt Packages (`v1.3.0`)

| Platform | Downloads ([GitHub Releases](https://github.com/cryptypus/Voicelink/releases/tag/v1.3.0)) |
| --- | --- |
| **Windows (x64)** | `VoiceLink-Setup-1.3.0-x64.exe` • `voicelink-windows-x64-portable.zip` • `voicelink.exe` |
| **macOS (Apple Silicon)** | `voicelink-macos-arm64-portable.zip` • `voicelink-macos-arm64.tar.gz` |
| **macOS (Intel)** | `voicelink-macos-x64-portable.zip` • `voicelink-macos-x64.tar.gz` |
| **Linux (x64)** | `voicelink-linux-x64-portable.zip` • `voicelink-linux-x64.tar.gz` |
| **Android (APK)** | `voicelink-android-v1.3.0.apk` (pure Kotlin, liquid-glass UI, Android 7.0+) |

<details>
<summary><strong>Build from source</strong></summary>

```bash
# Ubuntu build dependencies
sudo apt-get update && sudo apt-get install -y build-essential pkg-config libasound2-dev libdbus-1-dev libssl-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev

# Build & run
git clone https://github.com/cryptypus/Voicelink.git
cd Voicelink
cargo run --release --locked
```

</details>

---

## Screenshots

### Audio Relay — Simple Mode & Studio Mixer

<table>
  <tr>
    <td width="50%">
      <img src="images/screenshot-simple.png" alt="Simple Mode" width="100%" />
      <p align="center"><strong>Simple Mode</strong> — One-screen virtual mic relay with Tailscale &amp; LAN peer chips</p>
    </td>
    <td width="50%">
      <img src="images/screenshot-mixer.png" alt="Studio Mixer Console" width="100%" />
      <p align="center"><strong>Studio Mixer</strong> — Live waveform scope, 3 channel strips, GR meter &amp; DSP chain</p>
    </td>
  </tr>
  <tr>
    <td width="50%">
      <img src="images/screenshot-voice-fx.png" alt="Voice FX Rack" width="100%" />
      <p align="center"><strong>Voice FX Rack</strong> — HPF, Noise Gate, 3-Band EQ, Compressor &amp; Soft Limiter</p>
    </td>
    <td width="50%">
      <img src="images/screenshot-audio-devices.png" alt="Audio Devices" width="100%" />
      <p align="center"><strong>Audio Devices</strong> — Mic &amp; virtual cable routing, Opus/PCM16, 128-smp &amp; PTT</p>
    </td>
  </tr>
  <tr>
    <td width="50%">
      <img src="images/screenshot-connection.png" alt="Connection Dashboard" width="100%" />
      <p align="center"><strong>Connection</strong> — Dual-stack IPv6/IPv4, Tailscale, LAN mDNS, UPnP &amp; STUN</p>
    </td>
    <td width="50%">
      <img src="images/screenshot-diagnostics.png" alt="Diagnostics" width="100%" />
      <p align="center"><strong>Diagnostics</strong> — Live latency/jitter graph, packet loss &amp; security event log</p>
    </td>
  </tr>
</table>

### P2P Voice Calls

<p align="center">
  <img src="images/screenshot-p2p-call.png" alt="P2P Call Stage" width="100%" />
</p>

<table>
  <tr>
    <td width="50%">
      <img src="images/screenshot-p2p-lobby.png" alt="P2P Call Lobby" width="100%" />
      <p align="center"><strong>Call Lobby</strong> — Invite links, device pickers, PTT keycap &amp; pre-call Mic Check</p>
    </td>
    <td width="50%">
      <img src="images/screenshot-p2p-popovers.png" alt="Live In-Call Controls" width="100%" />
      <p align="center"><strong>Live Controls</strong> — Zero-drop device hot-swap, sensitivity bar &amp; voice clarity</p>
    </td>
  </tr>
</table>

<details>
<summary><strong>Security Tab Screenshot</strong></summary>
<p align="center">
  <img src="images/screenshot-security.png" alt="Security Settings" width="100%" />
</p>
</details>

---

## Features

| Virtual Mic Audio Relay | Private P2P Voice Calls |
| --- | --- |
| Zero-allocation `cpal` + lock-free `ringbuf` pipeline (`48 kHz`, `128–512 smp`) | Dedicated top-level **P2P Call** tab (`UDP 48001`) with Discord-style stage |
| Pure-Rust **Opus** or uncompressed `PCM16` with Packet-Loss Concealment | Full-duplex encrypted audio with invite links (`voicelink://...`) |
| Full Studio DSP: HPF, Noise Gate, 3-Band EQ, Compressor & `tanh` Limiter | Zero-drop live mic/headphone hot-swap & unplugged headset fallback |
| One-click **Simple Mode** + 6-tab **Studio Mode** & System Tray | Mute, Deafen, per-peer volume (`0–200%`), Open Mic VAD & PTT (global `Mouse4/5` on Windows; in-window on macOS/Linux) |
| Tailscale peer chips (1280B MTU guard), IPv6 dual-stack, mDNS, UPnP & STUN | Speaking rings, ping/signal bars, live voice clarity toggles & call chimes |

---

## Quick Start

### 1. Virtual Mic Audio Relay (`Simple` / `Studio`)
1. **Receiver PC (`Client`):** Install **[VB-CABLE](https://vb-audio.com/Cable/)** (Windows) or `brew install blackhole-2ch` (macOS), select `CABLE Input` / `BlackHole`, verify with **Test Ping**, set a passphrase, and click **Start Receiver**. Select `CABLE Output` / `BlackHole` as your mic in Discord, OBS, or Zoom.
2. **Sender PC (`Host`):** Select your microphone, click a **Tailscale** or **LAN** peer chip (or enter an IP/hostname), enter the same passphrase, and click **Start Stream**.

### 2. P2P Voice Calls (`P2P Call`)
1. **Host:** Set your name and a shared **Room Secret Code**, click **Copy Invite Link**, and click **Start Call**.
2. **Friend:** Click **Paste** (or pick an online Tailscale peer), enter the same code, and click **Join Call**.

<details>
<summary><strong>Networking, Firewall &amp; Latency Tips</strong></summary>

- **Tailscale (Recommended):** Connect directly via `100.x.y.z` peer chips—no port forwarding needed.
- **IPv6 / Manual IPv4:** Listens dual-stack on `[::]:48000` (relay) and `[::]:48001` (P2P calls). Allow inbound UDP on your firewall/router if not using Tailscale.
- **Linux Virtual Mic (PipeWire/PulseAudio):**
  ```bash
  pactl load-module module-null-sink sink_name=voicelink_sink sink_properties=device.description="VoiceLink_Input"
  pactl load-module module-remap-source master=voicelink_sink.monitor source_name=voicelink_mic source_properties=device.description="VoiceLink_Virtual_Mic"
  ```
- **Windows Firewall (Admin PowerShell):**
  ```powershell
  New-NetFirewallRule -DisplayName "VoiceLink Audio (UDP 48000-48001)" -Direction Inbound -Protocol UDP -LocalPort 48000-48001 -Action Allow -Profile Any
  ```
- **Lower VB-CABLE Latency:** Open `VBCABLE_ControlPanel.exe` as Admin → set **48000 Hz** and **Max Latency** to `1024` or `2048 smp`.

</details>

---

## Security

| Layer | Implementation |
| --- | --- |
| **KDF** | `Argon2id` (19 MiB RAM, 2 iterations) + random 16-byte per-session salt |
| **AEAD** | `ChaCha20-Poly1305` per packet with authenticated header AAD & directional nonces |
| **Auth & Replay** | Mutual challenge-response handshake, 128-packet sliding replay window & IP rate limiting |
| **Key Hygiene** | `zeroize` wiping on drop; optional OS Credential Manager / Keychain (`keyring`) |

---

## License

MIT — see [LICENSE](LICENSE).
