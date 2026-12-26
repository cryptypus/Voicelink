<div align="center">

<img src="images/banner.png" alt="VoiceLink Banner" width="100%" />

<br />
<br />

<img src="images/logo.png" alt="VoiceLink Logo" width="112" height="112" />

# VoiceLink

**Ultra-low-latency, end-to-end encrypted virtual microphone & P2P voice calls in Rust.**  
Stream your PC's microphone into a virtual mic on another PC—or hop into a private Discord-style voice call—over **LAN, Tailscale, IPv6, or WAN**.

[![Release](https://img.shields.io/badge/Release-v1.1.0-10B981?style=for-the-badge)](https://github.com/cryptypus/Voicelink/releases/tag/v1.1.0)
[![CI](https://img.shields.io/badge/CI-Windows%20%7C%20macOS%20%7C%20Linux-3B82F6?style=for-the-badge)](.github/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/Rust-2021%20Edition-F59E0B?style=for-the-badge&logo=rust&logoColor=white)](Cargo.toml)
[![Encryption](https://img.shields.io/badge/AEAD-ChaCha20--Poly1305%20%2B%20Argon2id-10B981?style=for-the-badge)](#security-architecture)
[![License: MIT](https://img.shields.io/badge/License-MIT-9CA3AF?style=for-the-badge)](LICENSE)

[Screenshots](#screenshots) • [P2P Calls](#p2p-voice-calls) • [Install](#installation) • [Virtual Mic Setup](#setup-your-pcs-mic--other-pcs-mic) • [Networking](#networking-guide-tailscale-lan-ipv6--wan) • [Security](#security-architecture)

</div>

---

```text
Virtual Mic:  Your Mic ─► VoiceLink (Host) ─[ChaCha20-Poly1305 UDP:48000]─► VoiceLink (Client) ─► VB-CABLE ─► Other PC's Mic
P2P Call:     You ◄─────────────────────────[Full-Duplex E2EE UDP:48001]─────────────────────────► Friend
```

---

## Screenshots

### P2P Voice Call Stage (Discord-Style)
Dedicated **P2P Call** tab with glowing speaking rings, live call timer, signal quality bars, friend volume control, inline Push-to-Talk keycap rebinding, and circular Mute, Deafen, Settings, and End Call dock controls.

<p align="center">
  <img src="images/screenshot-p2p-call.png" alt="VoiceLink P2P Voice Call Stage" width="100%" />
</p>

### P2P Call Lobby & Live Mid-Call Controls

<table>
  <tr>
    <td width="50%">
      <img src="images/screenshot-p2p-lobby.png" alt="P2P Call Lobby & Pre-Call Mic Check" width="100%" />
      <p align="center"><strong>P2P Call Lobby</strong> — Invite links, LAN/Tailscale/IPv6 chips, full-width mic/headphone pickers &amp; live Mic Check</p>
    </td>
    <td width="50%">
      <img src="images/screenshot-p2p-popovers.png" alt="Live Device Hot-Swap & Voice Settings Popovers" width="100%" />
      <p align="center"><strong>Zero-Drop Live Popovers</strong> — Hot-swap input/output devices, tune sensitivity, rebind hotkeys &amp; toggle Voice Clarity</p>
    </td>
  </tr>
</table>

### Simple Mode (One-Screen Virtual Mic)
Clean one-screen dashboard for fast virtual-microphone streaming with one-click Tailscale & LAN peer chips.

<p align="center">
  <img src="images/screenshot-simple.png" alt="VoiceLink Simple Mode" width="100%" />
</p>

### Studio Mode — Mixer Console
Live mirrored waveform scope, 3 vertical channel strips (`Input`, `Processed / TX` with live Gain Reduction bar, and `Virtual Output` with 1-click `TEST PING`), and a clickable zero-allocation DSP signal chain.

<p align="center">
  <img src="images/screenshot-mixer.png" alt="VoiceLink Studio Mixer Console" width="100%" />
</p>

### Studio Mode — Voice FX Rack & Audio Devices

<table>
  <tr>
    <td width="50%">
      <img src="images/screenshot-voice-fx.png" alt="Voice FX DSP Rack" width="100%" />
      <p align="center"><strong>Voice FX Rack</strong> — HPF, Noise Gate + Open LED, 3-Band EQ, Dynamics Compressor &amp; Soft Limiter</p>
    </td>
    <td width="50%">
      <img src="images/screenshot-audio-devices.png" alt="Audio Devices & Transport Settings" width="100%" />
      <p align="center"><strong>Audio Devices</strong> — Mic &amp; VB-CABLE routing, 48 kHz Opus/PCM16, 128-smp low latency &amp; global PTT</p>
    </td>
  </tr>
</table>

### Studio Mode — Connection & Security

<table>
  <tr>
    <td width="50%">
      <img src="images/screenshot-connection.png" alt="Connection & Tailscale Dashboard" width="100%" />
      <p align="center"><strong>Connection</strong> — Dual-Stack IPv6/IPv4, Tailscale Peers, LAN mDNS, UPnP &amp; STUN NAT Probe</p>
    </td>
    <td width="50%">
      <img src="images/screenshot-security.png" alt="Security & Keyring Settings" width="100%" />
      <p align="center"><strong>Security</strong> — Passphrase generator, strength meter, OS Credential Manager &amp; E2EE architecture</p>
    </td>
  </tr>
</table>

### Studio Mode — Real-Time Diagnostics & Event Log

<p align="center">
  <img src="images/screenshot-diagnostics.png" alt="Diagnostics & Telemetry" width="100%" />
</p>

---

## Key Features

- **Simple, Studio & P2P Call Tabs:** Switch instantly between the one-screen **Simple** dashboard, the full 6-page **Studio** console (**Mixer**, **Voice FX**, **Audio Devices**, **Connection**, **Security**, **Diagnostics**), and the dedicated Discord-style **P2P Call** tab. Includes OLED Pure-Black / Dark Slate / Light themes and **Hide to System Tray**.
- **Dedicated P2P Voice Calls:** Full-duplex encrypted peer-to-peer calls on a single dual-stack UDP socket (`48001`) with invite links (`voicelink://...`), speaking rings, zero-drop live mic/headphone hot-swap, clickless Mute & Deafen, global rebindable PTT/Mute hotkeys (keyboard + `Mouse4`/`Mouse5`, works while gaming), auto/manual VAD sensitivity, and synthesized call sounds.
- **Zero-Allocation Real-Time Audio:** `cpal` + lock-free SPSC `ringbuf` with zero locks and zero heap allocations inside audio callbacks. Supports `48 kHz` Mono/Stereo, `128 / 256 / 512` sample blocks (~2.7–10.7 ms), uncompressed `i16` PCM, and pure-Rust **Opus** (`rusty-opus`).
- **Modular Pro Voice FX Rack:** High-Pass Filter (`60–150 Hz`), Noise Gate (Threshold, Release, Open/Closed LED), 3-Band Voice EQ (`100 Hz` / `1.2 kHz` / `6 kHz`), Dynamics Compressor + live GR meter, `tanh` Soft Limiter, and smooth Packet-Loss Concealment (PLC).
- **End-to-End Authenticated Encryption:** `Argon2id` key derivation, `ChaCha20-Poly1305` AEAD per packet, mutual challenge-response handshake, directional/domain-separated nonces, 128-packet anti-replay window, per-IP rate limiting, OS Keyring storage, and `zeroize` key wiping.
- **LAN, Tailscale, IPv6 & WAN Ready:** Built-in **Tailscale** peer chips (with 1280B WireGuard MTU guard), dual-stack **IPv6 + IPv4** (`[::]` + Happy Eyeballs), **mDNS LAN auto-discovery**, **UPnP**, and **STUN** NAT/CGNAT checks.
- **VB-CABLE Ping Tester:** One-click **TEST PING** chime directly into `CABLE Input` to verify routing in Discord, OBS, or Windows Sound Settings.

---

## Installation

### Windows — PowerShell (Recommended)
```powershell
irm https://raw.githubusercontent.com/cryptypus/Voicelink/main/installer/install.ps1 | iex
```
Installs `voicelink.exe` to `%LOCALAPPDATA%\VoiceLink`, creates desktop/Start Menu shortcuts, checks for VB-CABLE, and launches VoiceLink.

### macOS & Ubuntu
Installs the release binary to `~/.local/bin` (Apple Silicon, Intel Mac, and x86-64 Ubuntu):
```bash
curl -fsSL https://raw.githubusercontent.com/cryptypus/Voicelink/main/installer/install.sh | bash
```

### Prebuilt Downloads (`v1.1.0`)
Download installers or portable packages from [GitHub Releases](https://github.com/cryptypus/Voicelink/releases/tag/v1.1.0):
- **Windows (x64):** `VoiceLink-Setup-1.1.0-x64.exe` (installer), `voicelink-windows-x64-portable.zip`, or `voicelink.exe`
- **macOS (Apple Silicon `arm64`):** `voicelink-macos-arm64-portable.zip` or `voicelink-macos-arm64.tar.gz`
- **macOS (Intel `x64`):** `voicelink-macos-x64-portable.zip` or `voicelink-macos-x64.tar.gz`
- **Linux (`x64`):** `voicelink-linux-x64-portable.zip` or `voicelink-linux-x64.tar.gz`

### Build From Source
Requires stable Rust (`xcode-select --install` on macOS; native dev libs on Ubuntu):

```bash
# Ubuntu dependencies
sudo apt-get update && sudo apt-get install -y build-essential pkg-config libasound2-dev libdbus-1-dev libssl-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev
```

```bash
git clone https://github.com/cryptypus/Voicelink.git
cd Voicelink
cargo run --release --locked
```

Build the Windows Setup installer via [Inno Setup 6](https://jrsoftware.org/isinfo.php):
```powershell
cargo build --release --locked
iscc installer\voicelink.iss
```

---

## P2P Voice Calls

Open the **P2P Call** tab (`Simple | Studio | P2P Call`) for a private, Discord-style encrypted call on UDP `48001` (completely independent of virtual-mic streaming on `48000`).

### Starting or Joining
1. **Start a Call (Host):** Enter your name and a shared **Room Secret Code** (or click **Generate**), choose your microphone & headphones, click **Copy Invite Link** (or a `LAN` / `Tailscale` / `IPv6` chip), and click **Start Call**.
2. **Join a Call (Friend):** Click **Paste** (or click an online Tailscale peer chip), enter the same **Room Secret Code**, and click **Join Call**.

### Live In-Call Controls
- **Mute / Deafen:** Clickless ramp mute (with live rebindable global Mute hotkey) and Deafen (silences incoming audio & auto-mutes mic, restoring prior mute state on undeafen).
- **Zero-Drop Device Hot-Swap:** Click the `^` chevron beside **Mute** or **Deafen** to switch microphones or headphones mid-call without dropping; unplugged headsets fall back automatically.
- **Open Mic & Push-to-Talk:** Toggle live between **Open Mic** (auto or draggable sensitivity bar) and **Push-to-Talk** directly on the dock. Click the keycap (`[V]`) to rebind any keyboard key or `Mouse4`/`Mouse5` globally (works in games), with `0–500 ms` release delay.
- **Voice Clarity & Call Sounds:** Toggle **Reduce Background Rumble (`80 Hz`)**, **Noise Gate**, **Auto Volume & Soft Limiter**, and synthesized **Call Sounds** live inside **Settings**.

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
2. Open **VoiceLink**, select **Receive as Mic** / **Client (Receive)**, and choose `CABLE Input` / `BlackHole` (or route to `VoiceLink_Input` in `pavucontrol` on Linux).
3. Click **TEST PING** to verify routing, set a **Session Passphrase**, and click **Start Receiver**.
4. Select **CABLE Output**, **BlackHole**, or **VoiceLink_Virtual_Mic** as your microphone in Discord, OBS, Zoom, or Teams.

### Step 2 — Sender PC (`Host (Send)`)
1. Keep **Send My Mic** / **Host (Send)** selected and pick your physical microphone.
2. Click a discovered **Tailscale** or **LAN** peer chip (or enter IP / IPv6 / MagicDNS), enter the same passphrase, and click **Start Stream**.

---

## Networking Guide (Tailscale, LAN, IPv6 & WAN)

- **Tailscale (Recommended):** Sign into Tailscale on both PCs, allow UDP in Windows Firewall, click your peer's chip, and connect—no router port forwarding required.
- **Direct IPv6:** Listens dual-stack on `[::]:48000` (streaming) and `[::]:48001` (P2P calls). Allow inbound UDP in your router's IPv6 firewall to bypass IPv4 CGNAT directly.
- **Manual IPv4:** If UPnP is unavailable, forward UDP `48000` (streaming) or `48001` (P2P calls) to your LAN IPv4 and click **Test NAT** to check CGNAT.

### Windows Firewall Rule (Admin PowerShell)
```powershell
New-NetFirewallRule -DisplayName "VoiceLink Encrypted Audio (UDP 48000-48001)" `
  -Direction Inbound -Protocol UDP -LocalPort 48000-48001 -Action Allow -Profile Any
```

---

## Lowering VB-CABLE Latency (Windows)

VB-CABLE defaults to `7168` samples (~149 ms). To cut latency:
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
| **Anti-Replay & DoS** | 128-packet sliding replay window (post-AEAD commit) + per-IP auth rate limiter |
| **Credential Hygiene** | `zeroize` key wiping on drop; opt-in OS Keyring (`keyring`), never plaintext TOML |

---

## Project Layout

```text
├── images/                # Logo, hero banner, and full v1.1.0 UI screenshots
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
