# VoiceLink Mobile (Expo React Native — Android)

Android port of **[VoiceLink](https://github.com/cryptypus/Voicelink)** (`voicelink.exe` v1.1.0, MIT License) built with **Expo React Native** and a local **native Kotlin Expo Module** (`modules/voicelink-native`).

Because a Windows `.exe` cannot run natively on Android, this app implements VoiceLink's exact **`VLK1` wire protocol** (`Argon2id` + `ChaCha20-Poly1305` AEAD over UDP `48000` / `48001`) so your phone connects directly to `voicelink.exe` on Windows, macOS, or Linux.

## What's Included

- **Virtual Mic Sender (`Host` — UDP `48000`):** Stream your Android microphone directly into `voicelink.exe` (`Client (Receive)`) + **VB-CABLE** on your PC.
- **Receiver (`Client` — UDP `48000`):** Listen dual-stack for `voicelink.exe` (`Host (Send)`) and play encrypted audio on your phone speaker/headphones.
- **Encrypted P2P Voice Calls (`UDP 48001`):** Full-duplex Discord-style voice calls with `voicelink://host:port` invite deep links, speaking rings, Mute/Deafen, Speakerphone toggle, Push-to-Talk hold pad, Auto/Manual VAD, synthesized call chimes, and pre-call Mic Check with loopback.
- **Studio Mode (6 Pages):** **Mixer** (live waveform scope + 3 channel strips + Test Ping), **Voice FX** (HPF, Noise Gate, 3-Band EQ, Compressor + GR meter, `tanh` Soft Limiter, presets), **Audio**, **Network** (Tailscale, IPv4/IPv6, mDNS `_voicelink._udp` discovery), **Security**, and **Diagnostics** (telemetry + event log).
- **Zero-NDK Native Engine:** Uses BouncyCastle (`bcprov-jdk18on:1.79`) for pure-JVM RFC 8439 `ChaCha20-Poly1305` and `Argon2id` (19 MiB, 2 iterations, 1 lane) — no Rust/CMake/NDK setup needed!

> **Android OS limitation:** Stock Android does not let third-party apps register a system-wide virtual microphone driver (like VB-CABLE on Windows) for other Android apps. Streaming **Android mic → PC virtual mic**, **PC → Android playback**, and **two-way P2P Voice Calls** all work.

## Build & Run (Android Dev Client)

Plain Expo Go cannot load native Kotlin UDP/Audio/Crypto modules (it will launch in UI preview mode). Build an Android **Development Client** or **APK**:

### Option 1 — Local Build (Android Studio / JDK 17 + Android SDK)
```bash
npm install
npx expo prebuild --platform android
npx expo run:android
```

### Option 2 — Cloud APK Build via EAS (No Android Studio needed)
```bash
npm install
npx eas login
npm run eas:apk          # Builds an installable Android APK
# or: npm run eas:dev    # Builds a Development Client APK
```

## Pairing With `voicelink.exe` on Windows

### 1. Android Mic → PC Virtual Mic (Discord/OBS/Zoom on PC)
1. On Windows, open `voicelink.exe`, switch to **Client (Receive)**, select **CABLE Input (VB-CABLE)**, set codec to **PCM16**, enter a passphrase, and click **Start Receiver**.
2. On Android, open **VoiceLink** → **Simple** → **Host (Send Mic)**.
3. Enter your PC's **LAN IP** or **Tailscale IP** (or tap a discovered mDNS chip), enter the same passphrase, and tap **Start Encrypted Stream**.

### 2. Full-Duplex P2P Call (Android ↔ PC)
1. On Windows, open `voicelink.exe` → **P2P Call** → **Start a Call**, copy the `voicelink://...` invite link and Room Secret Code, and ensure codec is **PCM16**.
2. On Android, open **P2P Call** → **Join a Call**, tap **Paste**, enter the Room Secret Code, and tap **Join Call**.

## Protocol Verification

Run the automated protocol consistency check (compares `VlkCrypto.kt` / `VlkP2pEngine.kt` constants against the original Rust `voicelink-ref` source):
```bash
python3 scripts/verify-protocol.py
```

## Project Structure

```text
voicelink-mobile/
├── App.tsx                                    # Root app shell & status bar
├── app.json                                   # Permissions, scheme `voicelink://`, plugins
├── eas.json                                   # EAS APK & dev-client profiles
├── modules/voicelink-native/                  # Local Expo Android Kotlin module
│   ├── src/                                   # TypeScript bridge & safe Expo Go fallback
│   └── android/src/main/java/expo/modules/voicelinknative/
│       ├── VoiceLinkNativeModule.kt           # Expo Module API & event emitter
│       ├── VlkCrypto.kt                       # Exact VLK1 Argon2id + ChaCha20-Poly1305
│       ├── VlkDsp.kt                          # Exact HPF, Gate, 3-Band EQ, Comp, Limiter, PLC
│       ├── VlkAudioEngine.kt                  # 48 kHz AudioRecord/AudioTrack, CueSynth, Test Ping
│       ├── VlkStreamEngine.kt                 # UDP:48000 Host/Client engine + Happy Eyeballs
│       ├── VlkP2pEngine.kt                    # UDP:48001 Full-duplex P2P engine + Mic Test
│       ├── VlkDiscovery.kt                    # NsdManager mDNS + local/Tailscale IP detection
│       └── VlkService.kt                      # Foreground microphone service
├── src/
│   ├── theme/palette.ts                       # OLED Pure-Black / Dark Slate / Light themes
│   ├── types/voicelink.ts                     # Config, presets, helpers
│   ├── utils/invite.ts                        # `voicelink://host:port` parser/builder
│   ├── state/useVoiceLinkStore.ts             # Persisted config, SecureStore, live state
│   ├── components/                            # TopBar, StatusBanner, WaveformScope, VuMeter, Slider
│   └── screens/                               # Simple, Studio (6 pages), P2P Call
└── scripts/verify-protocol.py                 # Automated wire-protocol parity check
```

## License

MIT — ported from [cryptypus/Voicelink](https://github.com/cryptypus/Voicelink).
