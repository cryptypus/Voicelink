<div align="center">

<img src="images/banner.png" alt="VoiceLink Banner" width="100%" />

<br />
<br />

<img src="images/logo.png" alt="VoiceLink Logo" width="96" height="96" />

# VoiceLink

**Encrypted voice calls and a virtual microphone over the network, built in Rust.**

[![Release](https://img.shields.io/badge/Release-v2.1.0-10B981?style=for-the-badge)](https://github.com/cryptypus/Voicelink/releases/latest)
[![CI](https://img.shields.io/badge/CI-Windows%20%7C%20macOS%20%7C%20Linux-3B82F6?style=for-the-badge)](.github/workflows/ci.yml)
[![Encryption](https://img.shields.io/badge/E2EE-Argon2id%20%2B%20ChaCha20-10B981?style=for-the-badge)](#security)
[![License: MIT](https://img.shields.io/badge/License-MIT-9CA3AF?style=for-the-badge)](LICENSE)

[Installation](#installation) • [Screenshots](#screenshots) • [Features](#features) • [Quick Start](#quick-start) • [Security](#security)

</div>

---

## Installation

**Windows**
```powershell
irm https://raw.githubusercontent.com/cryptypus/Voicelink/main/installer/install.ps1 | iex
```

**macOS and Ubuntu**
```bash
curl -fsSL https://raw.githubusercontent.com/cryptypus/Voicelink/main/installer/install.sh | bash
```

### Prebuilt Packages (`v1.3.0`)

| Platform | Downloads ([GitHub Releases](https://github.com/cryptypus/Voicelink/releases/tag/v1.3.0)) |
Or download from [Releases](https://github.com/cryptypus/Voicelink/releases/latest):

| Platform | File |
| --- | --- |
| **Windows (x64)** | `VoiceLink-Setup-1.3.0-x64.exe` • `voicelink-windows-x64-portable.zip` • `voicelink.exe` |
| **macOS (Apple Silicon)** | `voicelink-macos-arm64-portable.zip` • `voicelink-macos-arm64.tar.gz` |
| **macOS (Intel)** | `voicelink-macos-x64-portable.zip` • `voicelink-macos-x64.tar.gz` |
| **Linux (x64)** | `voicelink-linux-x64-portable.zip` • `voicelink-linux-x64.tar.gz` |
| **Android** | `voicelink-android-v1.2.1.apk` (Android 7.0+) |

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

### Audio relay

<table>
  <tr>
    <td width="50%">
      <img src="images/screenshot-simple.png" alt="Simple Mode" width="100%" />
      <p align="center"><strong>Simple Mode</strong></p>
    </td>
    <td width="50%">
      <img src="images/screenshot-mixer.png" alt="Studio Mixer Console" width="100%" />
      <p align="center"><strong>Studio Mixer</strong></p>
    </td>
  </tr>
  <tr>
    <td width="50%">
      <img src="images/screenshot-voice-fx.png" alt="Voice FX Rack" width="100%" />
      <p align="center"><strong>Voice FX Rack</strong></p>
    </td>
    <td width="50%">
      <img src="images/screenshot-audio-devices.png" alt="Audio Devices" width="100%" />
      <p align="center"><strong>Audio Devices</strong></p>
    </td>
  </tr>
  <tr>
    <td width="50%">
      <img src="images/screenshot-connection.png" alt="Connection Dashboard" width="100%" />
      <p align="center"><strong>Connection</strong></p>
    </td>
    <td width="50%">
      <img src="images/screenshot-diagnostics.png" alt="Diagnostics" width="100%" />
      <p align="center"><strong>Diagnostics</strong></p>
    </td>
  </tr>
</table>

### Voice calls

<p align="center">
  <img src="images/screenshot-p2p-call.png" alt="P2P Call Stage" width="100%" />
</p>

<table>
  <tr>
    <td width="50%">
      <img src="images/screenshot-p2p-lobby.png" alt="P2P Call Lobby" width="100%" />
      <p align="center"><strong>Call Lobby</strong></p>
    </td>
    <td width="50%">
      <img src="images/screenshot-p2p-popovers.png" alt="Live In-Call Controls" width="100%" />
      <p align="center"><strong>Live Controls</strong></p>
    </td>
  </tr>
</table>

<details>
<summary><strong>Security tab</strong></summary>
<p align="center">
  <img src="images/screenshot-security.png" alt="Security Settings" width="100%" />
</p>
</details>

---

## Features

| | |
| --- | --- |
| **Audio relay** | Use a microphone on one PC as a virtual mic on another |
| **Voice calls** | Direct calls with an invite link, per-person volume and push-to-talk |
| **Sound** | Noise gate, EQ, compressor and limiter. Opus or uncompressed |
| **Devices** | Switch microphone or headphones during a call |
| **Connection** | Tailscale, LAN discovery, IPv6 and IPv4 |

Push-to-talk works in the background on Windows only.

---

## Quick Start

### Audio relay

1. **Receiver:** install [VB-CABLE](https://vb-audio.com/Cable/) (Windows) or `brew install blackhole-2ch` (macOS). Select `CABLE Input` or `BlackHole`, set a passphrase and click **Start Receiver**.
2. **Sender:** select your microphone and the receiver, enter the same passphrase and click **Start Stream**.
3. In Discord, OBS or Zoom, choose `CABLE Output` or `BlackHole` as the microphone.

### Voice calls

1. **Host:** set a **Room Secret Code**, click **Copy Invite Link**, then **Start Call**.
2. **Friend:** click **Paste**, enter the same code, then **Join Call**.

<details>
<summary><strong>Network and latency</strong></summary>

- **Tailscale** is easiest: no port forwarding.
- **Without Tailscale,** allow inbound UDP 48000 (relay) and 48001 (calls).
- **Virtual mic on Linux:**
  ```bash
  pactl load-module module-null-sink sink_name=voicelink_sink sink_properties=device.description="VoiceLink_Input"
  pactl load-module module-remap-source master=voicelink_sink.monitor source_name=voicelink_mic source_properties=device.description="VoiceLink_Virtual_Mic"
  ```
- **Windows Firewall,** as administrator:
  ```powershell
  New-NetFirewallRule -DisplayName "VoiceLink Audio (UDP 48000-48001)" -Direction Inbound -Protocol UDP -LocalPort 48000-48001 -Action Allow -Profile Any
  ```
- **Lower VB-CABLE latency:** in `VBCABLE_ControlPanel.exe`, set 48000 Hz and a max latency of 1024 or 2048.

</details>

---

## Security

| | |
| --- | --- |
| **Encryption** | ChaCha20-Poly1305 for every packet |
| **Key** | Argon2id from your passphrase |
| **Protection** | Both sides prove the passphrase. Replayed packets are dropped |

---

## License

[MIT](LICENSE)
