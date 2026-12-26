<div align="center">

<img src="images/banner.png" alt="VoiceLink Banner" width="100%" />

<br />
<br />

<img src="images/logo.png" alt="VoiceLink Logo" width="112" height="112" />

# VoiceLink

**Ultra-low-latency, end-to-end encrypted virtual microphone & P2P voice calls in Rust.**  
Stream your mic to another PC's virtual microphone—or start a direct private voice call—over **LAN, Tailscale, IPv6, or WAN**.

[![CI](https://img.shields.io/badge/CI-Windows%20%7C%20macOS%20%7C%20Linux-3B82F6?style=for-the-badge)](.github/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/Rust-2021%20Edition-F59E0B?style=for-the-badge&logo=rust&logoColor=white)](Cargo.toml)
[![Encryption](https://img.shields.io/badge/AEAD-ChaCha20--Poly1305%20%2B%20Argon2id-10B981?style=for-the-badge)](#security-architecture)
[![License: MIT](https://img.shields.io/badge/License-MIT-9CA3AF?style=for-the-badge)](LICENSE)

[Screenshots](#screenshots) • [P2P Calls](#p2p-voice-calls) • [Virtual Mic Setup](#setup-your-pcs-mic--other-pcs-mic) • [Networking](#networking-guide-tailscale-lan-ipv6--wan) • [Install](#installation) • [Security](#security-architecture)

</div>

---

```text
Virtual Mic:  Your Mic ─► VoiceLink (Host) ─[ChaCha20-Poly1305 UDP:48000]─► VoiceLink (Client) ─► VB-CABLE ─► Other PC's Mic
P2P Call:     You ◄─────────────────────────[Full-Duplex E2EE UDP:48001]─────────────────────────► Friend
```

---

## Screenshots

### Mixer Console (Studio Mode)
Live mirrored waveform scope, 3 vertical channel strips (`Input`, `Processed / TX` with Gain Reduction bar, and `Virtual Output` with 1-click `TEST PING`), and a clickable zero-allocation DSP chain.

<p align="center">
  <img src="images/screenshot-mixer.png" alt="VoiceLink Mixer Console" width="100%" />
</p>

### Voice FX Rack & Connection Dashboard

<table>
  <tr>
    <td width="50%">
      <img src="images/screenshot-voice-fx.png" alt="Voice FX DSP Rack" width="100%" />
      <p align="center"><strong>Voice FX Rack</strong> — HPF, Noise Gate, 3-Band EQ, Compressor &amp; Soft Limiter</p>
    </td>
    <td width="50%">
      <img src="images/screenshot-connection.png" alt="Connection & Tailscale Dashboard" width="100%" />
      <p align="center"><strong>Connection</strong> — Dual-Stack IPv6/IPv4, Tailscale Peers, mDNS, UPnP &amp; STUN</p>
    </td>
  </tr>
</table>

### Real-Time Diagnostics & Security Log
<p align="center">
  <img src="images/screenshot-diagnostics.png" alt="Diagnostics & Telemetry" width="100%" />
</p>

---

## Key Features

- **Simple, Studio & P2P Call Tabs:** Clean one-screen **Simple Mode**, full 6-page **Studio Mode** (**Mixer**, **Voice FX**, **Audio Devices**, **Connection**, **Security**, **Diagnostics**), and a dedicated Discord-style **P2P Call** tab. Includes OLED Pure-Black / Dark Slate / Light themes and **Hide to System Tray**.
- **Encrypted P2P Voice Calls:** Direct full-duplex calls over a single dual-stack UDP socket (`48001`), invite links (`voicelink://...`), speaking rings, live mic/headphone hot-swap, Mute/Deafen, global rebindable PTT & Mute hotkeys (keyboard + `Mouse4`/`Mouse5`), auto/manual VAD sensitivity, and synthesized call sounds.
- **Zero-Allocation Real-Time Audio:** `cpal` + lock-free SPSC `ringbuf` with zero locks or allocations inside callbacks. Supports `48 kHz` Mono/Stereo, `128 / 256 / 512` sample blocks, `i16` PCM, and pure-Rust **Opus** (`rusty-opus`).
- **Modular Voice FX Rack:** High-Pass Filter (`60–150 Hz`), Noise Gate, 3-Band EQ, Dynamics Compressor + live GR meter, `tanh` Soft Limiter, and Packet-Loss Concealment (PLC).
- **End-to-End Encryption:** `Argon2id` key derivation, `ChaCha20-Poly1305` AEAD, mutual handshake, domain-separated nonces, 128-packet anti-replay window, per-IP rate limiting, OS Keyring support, and `zeroize` key wiping.
- **LAN, Tailscale, IPv6 & WAN:** Built-in **Tailscale** peer chips (with 1280B WireGuard MTU guard), dual-stack **IPv6 + IPv4** (`[::]` + Happy Eyeballs), **mDNS LAN discovery**, **UPnP**, and **STUN** NAT/CGNAT checks.
- **VB-CABLE Ping Tester:** One-click **TEST PING** chime into `CABLE Input` to verify routing in Discord or Windows Sound Settings.

---

## Installation

### Windows — PowerShell (Recommended)
```powershell
irm https://raw.githubusercontent.com/cryptypus/Voicelink/main/installer/install.ps1 | iex
```
Installs `voicelink.exe` to `%LOCALAPPDATA%\VoiceLink`, creates shortcuts, checks for VB-CABLE, and launches VoiceLink.

### macOS & Ubuntu
Installs the release binary to `~/.local/bin` (Apple Silicon, Intel Mac, and x86-64 Ubuntu):
```bash
curl -fsSL https://raw.githubusercontent.com/cryptypus/Voicelink/main/installer/install.sh | bash
```

### Prebuilt Downloads
Grab installers or portable ZIPs from [GitHub Releases](https://github.com/cryptypus/Voicelink/releases):
- **Windows:** `VoiceLink-Setup-1.0.1-x64.exe`, `voicelink-windows-x64-portable.zip`, or `voicelink.exe`
- **macOS:** `voicelink-macos-arm64-portable.zip` / `voicelink-macos-x64-portable.zip`
- **Linux (x64):** `voicelink-linux-x64-portable.zip`

### Build From Source
Requires stable Rust (`xcode-select --install` on macOS; native dev libs on Ubuntu):

```bash
# Ubuntu dependencies
sudo apt-get update && sudo apt-get install build-essential pkg-config libasound2-dev libdbus-1-dev libssl-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev
```

```bash
git clone https://github.com/cryptypus/Voicelink.git
cd Voicelink
cargo run --release --locked
```

Windows Setup installer via [Inno Setup 6](https://jrsoftware.org/isinfo.php):
```powershell
cargo build --release
iscc installer\voicelink.iss
```

---

## P2P Voice Calls

Open the **P2P Call** tab at the top (`Simple | Studio | P2P Call`) for a private, Discord-style encrypted call on UDP `48001` (independent of virtual-mic streaming on `48000`).

### Starting or Joining
1. **Host (`Start a Call`):** Set your name and a shared **Room Secret Code** (or click **Generate**), pick your microphone/headphones, click **Copy Invite Link** (or a LAN / Tailscale / IPv6 chip), and click **Start Call**.
2. **Friend (`Join a Call`):** Click **Paste** (or click an online Tailscale peer chip), enter the same **Room Secret Code**, and click **Join Call**.

### Live In-Call Controls
- **Mute / Deafen:** Clickless ramp mute (with global rebindable Mute hotkey) and Deafen (silences incoming audio & auto-mutes mic, restoring prior mute state on undeafen).
- **Zero-Drop Device Hot-Swap:** Click the `^` chevron beside **Mute** or **Deafen** to switch microphones or headphones mid-call without disconnecting; unplugged headsets fall back gracefully.
- **Open Mic & Push-to-Talk:** Switch between **Open Mic** (auto or draggable VAD threshold) and **Push-to-Talk** live from the dock. Click the keycap (`[V]`) to rebind any keyboard key or `Mouse4`/`Mouse5` globally (works in games), with `0–500 ms` release delay.
- **Voice Settings:** Live **Reduce Rumble (80 Hz)**, **Noise Gate**, **Auto Volume & Limiter**, and optional synthesized **Call Sounds**.

---

## Setup: Your PC's Mic → Other PC's Mic

### Step 1 — Receiver PC (`Client (Receive)`)
1. **Install a Virtual Audio Cable:**
   - **Windows:** Install **[VB-CABLE](https://vb-audio.com/Cable/)** (`VBCABLE_Setup_x64.exe` as Admin, then reboot).
   - **macOS:** `brew install blackhole-2ch`
   - **Linux (PipeWire / PulseAudio):**
     ```bash
     pactl load-module module-null-sink sink_name=voicelink_sink sink_properties=device.description="VoiceLink_Input"
     pactl load-module module-remap-source master=voicelink_sink.monitor source_name=voicelink_mic source_properties=device.description="VoiceLink_Virtual_Mic"
     ```
2. Open **VoiceLink**, switch to **Client (Receive)**, and pick `CABLE Input` / `BlackHole` (or route to `VoiceLink_Input` in `pavucontrol` on Linux).
3. Click **TEST PING** to confirm routing, set a **Session Passphrase**, and click **Start Receiver**.
4. Select **CABLE Output**, **BlackHole**, or **VoiceLink_Virtual_Mic** as your microphone in Discord, OBS, Zoom, or Teams.

### Step 2 — Sender PC (`Host (Send)`)
1. Keep **Host (Send)** selected and choose your physical microphone.
2. Pick a discovered **Tailscale** or **LAN** peer chip (or enter IP / IPv6 / MagicDNS), enter the same passphrase, and click **Start Stream**.

---

## Networking Guide (Tailscale, LAN, IPv6 & WAN)

- **Tailscale (Recommended):** Sign into Tailscale on both PCs, allow UDP in Windows Firewall, click your peer's chip, and connect—no port forwarding needed.
- **Direct IPv6:** Listens dual-stack on `[::]:48000` (streaming) and `[::]:48001` (P2P calls). Allow inbound UDP in your router's IPv6 firewall to bypass IPv4 CGNAT.
- **Manual IPv4:** If UPnP is unavailable, forward UDP `48000` (or `48001` for P2P calls) to your LAN IPv4 and run **Test NAT** to check CGNAT.

### Windows Firewall Rule (Admin PowerShell)
```powershell
New-NetFirewallRule -DisplayName "VoiceLink Encrypted Audio (UDP 48000-48001)" `
  -Direction Inbound -Protocol UDP -LocalPort 48000-48001 -Action Allow -Profile Any
```

---

## Lowering VB-CABLE Latency (Windows)

VB-CABLE defaults to `7168` samples (~149 ms). To reduce it:
1. Run `C:\Program Files\VB\CABLE\VBCABLE_ControlPanel.exe` as **Administrator**.
2. Set **Internal Sampling Rate** to **`48000 Hz`** and **Max Latency** to **`2048 smp`** (or **`1024 smp`**).
3. In Windows Sound (`mmsys.cpl`), set **CABLE Input** and **CABLE Output** to **`48000 Hz`** with enhancements off, then restart VoiceLink.

---

## Security Architecture

| Layer | Design |
| --- | --- |
| **Key Derivation** | `Argon2id` (19 MiB RAM, 2 iterations) + random 16-byte per-session salt |
| **Encryption & Auth** | `ChaCha20-Poly1305` AEAD per packet with authenticated header AAD |
| **Handshake** | Mutual challenge-response (`Hello` → `Challenge` → `AuthResponse` → `AuthOk`) |
| **Nonces** | Domain-separated & directional 96-bit nonces (`32-bit prefix \|\| 64-bit seq`) |
| **Anti-Replay & DoS** | 128-packet sliding replay window + per-IP auth rate limiter |
| **Credential Hygiene** | `zeroize` key wiping on drop; opt-in OS Keyring (`keyring`), never plaintext TOML |

---

## Project Layout

```text
├── images/                # Logo, hero banner, and UI screenshots
├── installer/             # Windows Inno Setup (.iss), PowerShell & macOS/Linux scripts
├── .github/workflows/     # CI (fmt, clippy, test) & cross-platform Releases
├── src/
│   ├── main.rs            # Entry point, window setup, Windows 11 Mica backdrop
│   ├── config.rs          # TOML persistence, presets, P2P call config, OS Keyring
│   ├── crypto.rs          # Argon2id, ChaCha20-Poly1305, handshake, replay window, rate limiter
│   ├── dsp.rs             # Zero-alloc HPF, Gate, 3-Band EQ, Compressor + GR, Limiter, PLC, Scope
│   ├── audio.rs           # Low-latency cpal capture/playback, ringbuf, VB-CABLE ping
│   ├── network.rs         # Dual-stack UDP stream engine, Happy Eyeballs, Opus/PCM16, MTU guard
│   ├── p2p_call.rs        # Full-duplex E2EE P2P call engine, live hot-swap, global hotkeys, chimes
│   ├── tailscale.rs       # Tailscale adapter detection & peer discovery
│   ├── upnp.rs            # Automatic UPnP mapping + IPv4/IPv6 STUN reachability check
│   ├── discovery.rs       # Dual-stack mDNS LAN discovery
│   └── ui/
│       ├── mod.rs         # App shell, Simple/Studio/P2P Call top bar, nav rail, Win32 tray
│       ├── theme.rs       # OLED Pure-Black / Dark Slate / Light palette
│       ├── widgets.rs     # Faders, VU & GR meters, knobs, waveform scope, signal chain
│       ├── pages.rs       # Simple dashboard + 6 Studio pages
│       ├── p2p_page.rs    # Discord-style P2P Call lobby, stage tiles, circular dock & popovers
│       └── icons.rs       # DPI-independent Fluent vector icons
├── Cargo.toml
├── LICENSE
└── README.md
```

---

## License

MIT — see [LICENSE](LICENSE).
