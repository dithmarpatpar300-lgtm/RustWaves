# RustWaves

**English** · [Español](README.es.md)

**Your phone as your PC's microphone, over your own network and encrypted.**

Talk into your phone and Discord, WhatsApp, Meet, Zoom or any program on the PC receives it as one more microphone. Your voice never goes over the internet or through third-party servers.

**Version 0.1.0** · Free and open source ([MIT License](LICENSE)) · Android + Windows · Written in Rust and Kotlin

![RustWaves window with a voice coming in](docs/imagenes/voice.png)

## What it does

| | |
| --- | --- |
| Microphone in Windows | Goes in through the VB-CABLE virtual cable; in your programs pick **CABLE Output** |
| Pairing | Scan a QR code once |
| Reconnection | Comes back on its own if the Wi-Fi drops or the PC restarts |
| Screen off | Keeps sending, with a persistent notification to mute |
| Calls | A call on the phone mutes it and keeps it locked |
| Several phones | The PC remembers them; one plays at a time |
| Profiles | **Call**, **Recording** and **Custom** |
| Sound | Volume, capture (clean, natural or raw), voice levelling |
| Filters | Low and high cut, background noise, anti-howl and limiter |
| Effects | Radio, deep voice, high voice and echo |
| Link | Quality (Saver, Normal, High) and response (Fast, Medium, Stable) |
| Languages | English and Spanish, on the PC and on the phone |

Sound settings are shared: change one on the PC or on the phone and it shows on both.

![Filters and capture protection](docs/imagenes/filters.png)

## How it works

```
Phone                                       PC
microphone → Opus → encrypt ── Wi-Fi ──▶ decrypt → buffer → Opus → filters → CABLE Input
                                                                                  │
                                            your app  ◀── CABLE Output ───────────┘
```

- **Link:** QUIC with TLS 1.3. Audio travels in datagrams: a lost one does not hold back the next.
- **Sound:** Opus at 48 kHz, mono, in 10 ms frames.
- **Jitter buffer:** orders the packets and absorbs network hiccups; it only grows if the network gets worse.
- **Clocks:** the phone's clock and the sound card's never match; the PC corrects the drift so the delay does not grow.

## Requirements

- A PC with Windows 11.
- A phone with Android 10 or later, 64-bit (arm64).
- Both on the same router. It uses UDP port 47800.
- [VB-CABLE](https://vb-audio.com/Cable/); the RustWaves installer can download and install it.

## Install

| File | What it does |
| --- | --- |
| `setup-rustwaves.exe` | On the PC: installs RustWaves, allows the private network and, if you want, downloads and installs VB-CABLE from VB-Audio |
| `setup-rustwaves.msi` | On the PC: the program only, for command-line installs |
| `rustwaves.apk` | On the phone: the app. Android asks you to allow installs from your browser or file manager |

Download them from [Releases](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases). The Windows installers are not signed, so Windows may say "Windows protected your PC". Check what you download against `SHA256SUMS.txt`. VB-CABLE belongs to VB-Audio ([www.vb-cable.com](https://www.vb-cable.com)) and is *donationware*.

## Use

**Once**

1. Install RustWaves with the VB-CABLE box ticked and restart. Check that the Windows sound output is still your speakers.
2. Install the app on the phone.
3. Open RustWaves: it shows a QR code.
4. If you installed with the `.msi` or built it yourself and Windows asks about the firewall, allow **private networks only**.
5. On the phone tap **Scan QR code** and scan it. It expires in 2 minutes and works once. The first scan needs internet (Android downloads the scanner).

**Every time**

1. Open the program on the PC and the app on the phone.
2. Tap the microphone button.
3. In your PC app pick the **CABLE Output** microphone.

Wear headphones on the PC to avoid echo.

**Options:** `--salida NAME` (another sound output) and `--ip ADDRESS` (if there are several networks or a VPN). `rustwaves-consola.exe` does the same without a window; its commands are `emparejar` (pair), `equipos` (list), `olvidar N` (forget) and `salir` (quit), and `--salidas` lists the outputs. Do not open both at once.

## Security and privacy

- Everything is encrypted and only paired devices get in. The QR code carries the PC's address, its certificate fingerprint and a one-time code.
- The PC does not listen outside the local network.
- The microphone **only turns on with a tap on the phone**. The PC cannot turn it on.
- No audio is saved anywhere.
- The PC's key is stored encrypted by Windows; the phone's, in Android's secure store.
- Known limit: someone inside your network could get in the way of pairing. The encryption is not quantum-resistant.

The PC's data lives in `%LOCALAPPDATA%\RustWaves`. To forget a phone: **Phones** → **Forget**.

## Measured performance

With a phone on Wi-Fi and the PC on a cable (`laboratorio/mediciones/`):

| Situation | Result |
| --- | --- |
| Normal use | Almost no lost packets or dropouts |
| Screen off for 2 min | About 0.6 % dropouts; delay grows by some 20 to 30 ms |
| Wi-Fi off for 10 s | Comes back on its own; about 12 s of silence |

The window weighs about 8 MB, uses about 80 MB of memory, 11 to 13 % of one core while drawing the voice and about 1 % when idle (measured on 2026-12-23).

**Not measured:** the total voice delay and a one-hour endurance run.

## Scope

RustWaves' goal, using the phone as a microphone, is met in 0.1.0. No new features are planned.

Known limits:

- The window does not stay in the system tray: closing it stops the microphone.
- If the PC's address on the network changes, you have to pair again.
- Tested only on Windows 11 and on one phone model.
- It does not send the PC's sound to the phone.

## Build it yourself

You need Rust (the version is set in `rust-toolchain.toml`), CMake (`scripts\instalar-cmake.ps1`) and Android Studio with its SDK; `scripts\instalar-android.ps1` adds the NDK and the rest. `scripts\comprobar-entorno.ps1` says what is missing.

```powershell
. .\scripts\entorno.ps1
```

```powershell
cargo build --release --locked -p pc
```

```powershell
.\scripts\compilar-movil.ps1 -Apk
```

The PC program ends up in `target\release\rustwaves.exe` and the test build of the app in `android\app\build\outputs\apk\debug\app-debug.apk`.

To build the release files (they land in `dist\`):

```powershell
.\scripts\empaquetar.ps1
```

```powershell
.\scripts\compilar-movil.ps1 -Apk -Release
```

```powershell
.\scripts\firmar-apk.ps1
```

The last one signs the app with your own key; the first time it creates it and asks you for a password.

## Layout

The code, its comments and the script names are in Spanish.

| Folder | Holds |
| --- | --- |
| `crates/enlace` | Pairing and the encrypted connection |
| `crates/audio` | Compression, buffer and clocks |
| `crates/pc` | The Windows program |
| `crates/movil` | The phone side, called from Kotlin |
| `android/` | The Android app |
| `laboratorio/` | Test bench and measurements |
| `scripts/` | Set up the environment, build and package |

## Author, license and credits

Made by [dithmarpatpar300-lgtm](https://github.com/dithmarpatpar300-lgtm). Published under the [MIT License](LICENSE): you can use, copy and modify it freely, with no warranty.

- **VB-CABLE** belongs to VB-Audio ([www.vb-cable.com](https://www.vb-cable.com)). It is *donationware*: all participations are welcome. It is not included in this project. Professional use requires buying licenses.
- It uses, among others, the open source libraries `quinn`, `rustls`, `cpal`, `egui` and `libopus`, and Google's code scanner on Android. Each keeps its own license: see [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).
