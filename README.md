<div align="center">

<img src="images/banner.png" alt="VoiceLink Banner" width="100%" />

<br />
<br />

<img src="images/logo.png" alt="VoiceLink Logo" width="112" height="112" />

# VoiceLink

**Ultra-low-latency, end-to-end encrypted virtual microphone studio console in Rust.**  
Stream your PC's microphone directly into a virtual microphone on another PC over **LAN, Tailscale, IPv6, or WAN**.

[![CI](https://img.shields.io/badge/CI-Windows%20%7C%20macOS%20%7C%20Linux-3B82F6?style=for-the-badge)](.github/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/Rust-2021%20Edition-F59E0B?style=for-the-badge&logo=rust&logoColor=white)](Cargo.toml)
[![Encryption](https://img.shields.io/badge/AEAD-ChaCha20--Poly1305%20%2B%20Argon2id-10B981?style=for-the-badge)](#security-architecture)
[![License: MIT](https://img.shields.io/badge/License-MIT-9CA3AF?style=for-the-badge)](LICENSE)

[Screenshots](#screenshots) • [Quick Setup](#setup-your-pcs-mic--other-pcs-mic) • [Tailscale & Networking](#networking-guide-tailscale-lan-ipv6--wan) • [Installers](#installation) • [Security](#security-architecture)

</div>

---

```text
Your PC's Mic ─► VoiceLink (Host) ─[ChaCha20-Poly1305 UDP]─► VoiceLink (Client) ─► VB-CABLE Input ─► VB-CABLE Output (Other PC's Mic)
```

---

## Screenshots

### Mixer Console (Default Home)
Real-time mirrored audio scope, 3 vertical studio channel strips (`Input`, `Processed / TX` with live Gain Reduction bar, and `Virtual Output` with 1-click `TEST PING`), and a clickable zero-allocation signal chain.

<p align="center">
  <img src="images/screenshot-mixer.png" alt="VoiceLink Mixer Console" width="100%" />
</p>

### Voice FX Rack & Connection Dashboard

<table>
  <tr>
    <td width="50%">
      <img src="images/screenshot-voice-fx.png" alt="Voice FX DSP Rack" width="100%" />
      <p align="center"><strong>Voice FX Rack</strong> — HPF, Noise Gate + Open LED, 3-Band EQ, Compressor + GR Bar &amp; Soft Limiter</p>
    </td>
    <td width="50%">
      <img src="images/screenshot-connection.png" alt="Connection & Tailscale Dashboard" width="100%" />
      <p align="center"><strong>Connection</strong> — Dual-Stack IPv6/IPv4, Tailscale Peers, LAN mDNS, UPnP &amp; STUN NAT Probe</p>
    </td>
  </tr>
</table>

### Real-Time Diagnostics & Security Log
<p align="center">
  <img src="images/screenshot-diagnostics.png" alt="Diagnostics & Telemetry" width="100%" />
</p>

---

## Key Features

- **Simple & Studio Modes:** Opens in a clean, one-screen **Simple Mode** (just Mode, Mic/VB-CABLE, IP/Tailscale peer, Passphrase, and Start) with a one-click toggle to the full 6-page **Studio Mode** (**Mixer**, **Voice FX**, **Audio Devices**, **Connection**, **Security**, **Diagnostics**), OLED Pure-Black / Dark Slate / Light themes, and working **Hide to System Tray**.
- **Zero-Allocation Real-Time Audio Engine:** `cpal` + lock-free SPSC `ringbuf` with zero locks and zero heap allocations inside audio callbacks. Supports `48 kHz` Mono/Stereo, `128 / 256 / 512` sample blocks (~2.7–10.7 ms), uncompressed `i16` PCM, and pure-Rust **Opus** voice compression (`rusty-opus`).
- **Modular Pro Voice FX Rack:** High-Pass Filter (`60–150 Hz`), Noise Gate (Threshold, Release, Open/Closed LED), 3-Band Voice EQ (`100 Hz` Low / `1.2 kHz` Mid / `6 kHz` High), Dynamics Compressor (Threshold, Ratio, Makeup + live GR meter), `tanh` Soft Limiter, and smooth fade-out Packet-Loss Concealment (PLC).
- **End-to-End Authenticated Encryption:** `Argon2id` key derivation, `ChaCha20-Poly1305` AEAD per packet, mutual challenge-response handshake, domain-separated 96-bit nonces, 128-packet sliding anti-replay window, per-IP rate limiting, OS Keyring storage, and `zeroize` key wiping on disconnect.
- **Seamless LAN, Tailscale, IPv6 & WAN:** Built-in **Tailscale** detection & online peer chips (with 1280-byte WireGuard MTU protection), dual-stack **IPv6 + IPv4** (`[::]` + Happy Eyeballs), **mDNS LAN discovery**, automatic **UPnP** mapping, and **RFC 5389 STUN** NAT/CGNAT reachability probe.
- **Built-In VB-CABLE Ping Tester:** One-click **TEST PING** chime routes directly into `CABLE Input` so you can verify your virtual mic immediately in Discord or Windows Sound Settings.

---

## Installation

### Windows — One-Line PowerShell Install (Recommended)
Open **PowerShell** and paste:
```powershell
irm https://raw.githubusercontent.com/cryptypus/Voicelink/main/installer/install.ps1 | iex
```
This downloads the latest `voicelink.exe` from [GitHub Releases](https://github.com/cryptypus/Voicelink/releases/latest), installs it to `%LOCALAPPDATA%\VoiceLink`, creates Start Menu & Desktop shortcuts, checks for VB-CABLE, and launches VoiceLink.

### macOS & Ubuntu — One-Line Install

The installer places the release binary in `~/.local/bin`. It supports Apple Silicon and Intel Macs, and x86-64 Ubuntu desktops.
```bash
curl -fsSL https://raw.githubusercontent.com/cryptypus/Voicelink/main/installer/install.sh | bash
```

### Prebuilt Installers & Portable ZIP Downloads
Download directly from [GitHub Releases](https://github.com/cryptypus/Voicelink/releases):
- **Windows:** `voicelink-windows-x64-portable.zip`, `VoiceLink-Setup-1.0.1-x64.exe`, or standalone `voicelink.exe`
- **macOS (Apple Silicon):** `voicelink-macos-arm64-portable.zip` (or `.tar.gz`)
- **macOS (Intel):** `voicelink-macos-x64-portable.zip` (or `voicelink-macos-x64.tar.gz`)
- **Linux (x64):** `voicelink-linux-x64-portable.zip` (or `.tar.gz`)

### Build From Source

Use stable Rust. On macOS, install the Xcode Command Line Tools with `xcode-select --install`. On Ubuntu, install the native build dependencies first.

```bash
sudo apt-get update
sudo apt-get install build-essential pkg-config libasound2-dev libdbus-1-dev libssl-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev
```

```bash
git clone https://github.com/cryptypus/Voicelink.git
cd Voicelink
cargo run --release --locked
```
To build the Windows Setup `.exe` installer with [Inno Setup 6](https://jrsoftware.org/isinfo.php):
```powershell
cargo build --release
iscc installer\voicelink.iss
```

---

## Two-way P2P calls and receiver talkback

Click **Call** beside **Studio** for the call controls. With the peer address, devices and passphrase configured, choose **Listen for call** on the receiver, then **Start call** on the sender. During a call, **Mute mic** controls outgoing audio and **Turn speaker off** silences incoming audio. Enable **Push to talk** and hold **Hold to talk** to transmit. **End call** closes both audio streams.

1. On both computers, expand **Peer calls & session profiles**, enable **Two-way P2P call**, select a microphone and headphones under **Audio Devices**, and enter the same session passphrase.
2. Start the receiver, then start the sender. Both microphones are open by default and both people can speak at the same time. To gate only your own microphone, enable **Push to talk** and hold the on-screen talk button or F8 while VoiceLink is focused.
3. Update both peers to this version. Both directions use the same UDP session. For direct WAN calls, forward the configured UDP port at the receiver. The receiver replies to the address and port from which the sender connected. With **Push to talk** enabled, hold the talk button while speaking. For hands-free conversation, switch it off on both computers.

Leave peer calls off for a one-way virtual microphone session. A named profile saves the peer, devices, codec, and mixer settings. Click its name while stopped to recall it. Passphrases stay outside the profile.

### Audio diagnostics

Expand **Audio path & last minute** to see microphone, send, receive, and playback activity. Updated peers exchange activity once per second. The history shows sequence gaps, out-of-order arrivals, playback underruns and audio device events measured on the local primary stream.

During playback, click **Record 5 seconds of receiver output**, select headphones, then click **Play on headphones**. The preview captures the local playback mix in mono and stays in memory. Use the buffer target display to see the receiver's current delay budget. Automatic buffering grows after underruns and shrinks after ten stable seconds. Disable **Adapt receiver jitter buffer** before starting for a fixed target.

## Setup: Your PC's Mic → Other PC's Mic

### Step 1 — Receiver PC (`Client (Receive)`)
1. **Install a Virtual Audio Cable:**
   - **Windows:** Install **[VB-CABLE](https://vb-audio.com/Cable/)** (`VBCABLE_Setup_x64.exe` as Administrator, then reboot).
   - **macOS:** `brew install blackhole-2ch`.
   - **Linux (PipeWire / PulseAudio):**
     ```bash
     pactl load-module module-null-sink sink_name=voicelink_sink sink_properties=device.description="VoiceLink_Input"
     pactl load-module module-remap-source master=voicelink_sink.monitor source_name=voicelink_mic source_properties=device.description="VoiceLink_Virtual_Mic"
     ```
2. Open **VoiceLink** and switch the top toggle to **Client (Receive)**.
3. In **Audio Devices**, select CABLE Input on Windows or BlackHole on macOS. On Ubuntu, select the PulseAudio playback device and route the VoiceLink stream to VoiceLink_Input in `pavucontrol` while the receiver is running.
4. Click **TEST PING** on the Mixer page and check the input meter in the receiving application.
5. Open **Security** → set a strong **Session Passphrase** (or click **Generate & Copy**).
6. Click **Start Receiver** in the bottom-left sidebar.
7. In Discord, OBS, Zoom, or Teams on the Receiver PC, choose **CABLE Output**, **BlackHole**, or **VoiceLink_Virtual_Mic** as the microphone for your platform.

### Step 2 — Sender PC (`Host (Send)`)
1. Open **VoiceLink** and keep the top toggle on **Host (Send)**.
2. Open **Audio Devices** → choose your physical microphone under **Host Input Microphone**.
3. Open **Connection** → click a discovered **Tailscale (`TS•P2P`)** or **LAN (`LAN`)** peer chip, or paste the Receiver's IP / IPv6 / MagicDNS address.
4. Open **Security** → paste the **same Session Passphrase**.
5. Click **Start Stream**.

---

## Networking Guide (Tailscale, LAN, IPv6 & WAN)

### Tailscale (Recommended for Internet — Zero Port Forwarding)
1. Install and sign into **Tailscale** on both PCs.
2. On the Receiver PC, allow UDP `48000` in Windows Firewall (below) and start the Receiver.
3. On the Sender PC, open **Connection** → click the Receiver's **TS** chip → click **Start Stream**.

### Windows Firewall UDP Rule (Receiver PC)
Run once in an **Administrator PowerShell** on the Receiver PC:
```powershell
New-NetFirewallRule -DisplayName "VoiceLink Encrypted Audio (UDP 48000)" `
  -Direction Inbound -Protocol UDP -LocalPort 48000 -Action Allow -Profile Any
```

### Direct IPv6 WAN & Manual IPv4 Forwarding
- **Direct IPv6:** VoiceLink listens dual-stack on `[::]:48000`. If both PCs have global IPv6 (`2000::/3`), copy the Receiver's **IPv6 Address** from the Connection tab, allow inbound UDP `48000` in your router's IPv6 firewall, and connect directly (bypasses IPv4 CGNAT).
- **Manual IPv4:** If UPnP is unavailable, forward **UDP `48000`** on your router to the Receiver's **LAN IPv4** and click **Test NAT** in VoiceLink to verify reachability and detect CGNAT.

---

## Lowering VB-CABLE's Internal Latency (Windows)

VB-CABLE defaults to `7168` samples (~149 ms). Cut that dramatically in 30 seconds:
1. Run `C:\Program Files\VB\CABLE\VBCABLE_ControlPanel.exe` **as Administrator**.
2. Set **Options → Internal Sampling Rate** to **`48000 Hz`**.
3. Set **Options → Max Latency** to **`2048 smp`** (or **`1024 smp`** on fast CPUs).
4. In Windows Sound Control Panel (`mmsys.cpl`), set both **CABLE Input** and **CABLE Output** to **`48000 Hz`** and disable audio enhancements.
5. Restart VoiceLink.

---

## Security Architecture

| Layer | Design |
| --- | --- |
| **Key Derivation** | `Argon2id` (19 MiB RAM, 2 iterations) + random 16-byte per-session salt |
| **Encryption & Auth** | `ChaCha20-Poly1305` AEAD over every audio & control frame with header AAD |
| **Handshake** | Mutual challenge-response (`Hello` → `Challenge` → `AuthResponse` → `AuthOk`) |
| **Nonces** | Domain-separated 96-bit nonces (`32-bit session prefix \|\| 64-bit seq`) |
| **Anti-Replay & DoS** | 128-packet sliding replay window (post-AEAD commit) + per-IP auth rate limiter |
| **Credential Hygiene** | `zeroize` key wiping on drop; opt-in OS Keyring (`keyring`), never plaintext TOML |

---

## Project Layout

```text
├── images/                # High-res logo (1024x1024), hero banner, and UI screenshots
├── installer/             # Windows Inno Setup (.iss), PowerShell & macOS/Linux installers
├── .github/workflows/     # CI (fmt, clippy, test) & cross-platform GitHub Releases
├── src/
│   ├── main.rs            # Entry point, 1120x720 window setup, Windows 11 Mica backdrop
│   ├── config.rs          # TOML settings persistence, presets, OS Keyring integration
│   ├── crypto.rs          # Argon2id, ChaCha20-Poly1305, handshake, replay window, rate limiter
│   ├── dsp.rs             # Zero-alloc HPF, Gate, 3-Band EQ, Compressor + GR, Limiter, PLC, Scope
│   ├── audio.rs           # Low-latency cpal capture/playback, lock-free ringbuf, VB-CABLE ping
│   ├── network.rs         # Dual-stack socket2 UDP, Happy Eyeballs, Opus/PCM16, Tailscale MTU guard
│   ├── tailscale.rs       # Tailscale adapter detection & silent `tailscale status --json` peer scan
│   ├── upnp.rs            # Automatic UPnP mapping + IPv4/IPv6 RFC 5389 STUN reachability tester
│   ├── discovery.rs       # Dual-stack mDNS LAN auto-discovery & receiver advertisement
│   └── ui/
│       ├── mod.rs         # Studio app shell, top bar, 200px nav rail, footer, Win32 tray thread
│       ├── theme.rs       # OLED Pure-Black / Dark Slate / Light design tokens
│       ├── widgets.rs     # Vertical faders, VU & GR meters, rotary knobs, scope, signal chain
│       ├── pages.rs       # Mixer, Voice FX, Audio Devices, Connection, Security, Diagnostics
│       └── icons.rs       # Crisp DPI-independent Fluent vector icon library
├── Cargo.toml
├── LICENSE
└── README.md
```

---

## License

MIT — see [LICENSE](LICENSE).
