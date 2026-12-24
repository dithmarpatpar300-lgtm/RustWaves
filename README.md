<p align="center"><img src="docs/imagenes/logo.svg" width="96" alt="RustWaves logo"></p>

<h1 align="center">RustWaves</h1>

<p align="center"><b>Your phone as your PC's microphone, over your own network and encrypted.</b><br>
Free and open source. No accounts, no ads and no cloud.</p>

<p align="center">
  <a href="https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest"><img src="https://img.shields.io/github/v/release/dithmarpatpar300-lgtm/RustWaves?label=release&color=d94300" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-d94300" alt="MIT license"></a>
  <img src="https://img.shields.io/badge/Windows-11-d94300" alt="Windows 11">
  <img src="https://img.shields.io/badge/Android-10%2B-d94300" alt="Android 10 or later">
  <img src="https://img.shields.io/badge/built_with-Rust-d94300" alt="Built with Rust">
</p>

<p align="center"><b>English</b> · <a href="README.es.md">Español</a></p>

<p align="center">
  <a href="#download">Download</a> ·
  <a href="#use">Use</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#security-and-privacy">Security</a> ·
  <a href="#faq">FAQ</a>
</p>

<p align="center"><img src="docs/imagenes/hilo.svg" width="100%" alt="Your voice travels from the phone to the PC"></p>

<p align="center">
  <a href="https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/setup-rustwaves.exe"><img src="docs/imagenes/boton-windows-en.svg" width="272" alt="Download for Windows"></a>
  <a href="https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/rustwaves.apk"><img src="docs/imagenes/boton-android-en.svg" width="272" alt="Download for Android"></a>
</p>

Talk into your phone and Discord, WhatsApp, Meet, Zoom or any program on the PC receives it as one more microphone.

<p align="center">
  <img src="docs/imagenes/voice.png" width="72%" alt="RustWaves window with a voice coming in">
  <img src="docs/imagenes/phone.png" width="21%" alt="The phone app, ready to talk">
</p>

## Download

| File | What it is for |
| :--- | :--- |
| [setup‑rustwaves.exe](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/setup-rustwaves.exe) | **Windows:** installs and, if you want, downloads VB-CABLE |
| [rustwaves.apk](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/rustwaves.apk) | **Android:** the phone app |
| [setup‑rustwaves.msi](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/setup-rustwaves.msi) | **Command line:** the program only; in the firewall allow private networks only |
| [RustWaves‑windows‑x64.zip](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/RustWaves-windows-x64.zip) | **All in one:** the installer and the VB-CABLE package |
| [RustWaves‑portable‑x64.zip](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/RustWaves-portable-x64.zip) | **Portable:** use RustWaves without installing it, VB-CABLE alongside |
| [SHA256SUMS.txt](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/SHA256SUMS.txt) | Checksums to verify your download |

> [!IMPORTANT]
> Download RustWaves only from [Releases](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases). The Windows installers are not signed: if "Windows protected your PC" shows up, check the file against `SHA256SUMS.txt` before going on.

## Use

1. On the PC, install with the **VB-CABLE** box ticked and restart.
2. On the phone, install the app, tap **Scan QR code** and scan the one the PC shows (the first time needs internet).
3. Tap the microphone and, in your program, pick **CABLE Output**.

> [!TIP]
> Wear headphones on the PC to avoid echo.

## What it does

| Feature | Detail |
| :--- | :--- |
| 🎙️ **Microphone in Windows** | In your programs you pick **CABLE Output** |
| 🎧 **Choose the microphone** | The phone's, a wired one or, from Android 12, your Bluetooth headset |
| 📷 **Pairing** | One QR code, once |
| 🔁 **Reconnection** | The link comes back on its own; after more than 30 s out, tap the microphone again |
| 🌙 **Screen off** | Keeps sending, with a persistent notification to mute |
| 📞 **Calls** | Muted and locked while a phone call lasts |
| 🎛️ **Sound** | Volume, capture, voice levelling and three profiles |
| 🧹 **Filters and effects** | Low and high cut, noise; anti-howl on natural or raw capture; radio, deep voice, high voice and echo |
| 📶 **Link** | Pick quality and response |
| 🌐 **Languages** | English and Spanish, on the PC and the phone |

## How it works

<p align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="docs/imagenes/cadena-en-movil.svg">
    <img src="docs/imagenes/cadena-en.svg" width="720" alt="Where your voice goes: the phone captures, compresses and encrypts it; the PC decrypts, orders and filters it and plays it into CABLE Input, and your program takes it from CABLE Output">
  </picture>
</p>

<p align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="docs/imagenes/pareo-en-movil.svg">
    <img src="docs/imagenes/pareo-en.svg" width="720" alt="Pairing: the PC shows a QR code, the phone connects and sends the code, the PC checks it and from then on they know each other by fingerprint">
  </picture>
</p>

## Security and privacy

- **Everything encrypted** (TLS 1.3) and only paired devices get in.
- **The microphone only turns on with a tap on the phone.** The PC cannot turn it on.
- **No audio is recorded** and the PC does not listen outside the local network.
- Keys are stored encrypted: by Windows on the PC and with Android's Keystore on the phone.
- Known limits: someone inside your network could get in the way of pairing, and the encryption is not quantum-resistant.

## FAQ

<details><summary><b>Discord or WhatsApp can't hear me</b></summary>

Pick **CABLE Output** as the microphone in that program. If it is missing, install VB-CABLE and restart the PC.

</details>

<details><summary><b>Does it work over the internet?</b></summary>

No. Phone and PC must be on the same router, and your voice never leaves your network.

</details>

<details><summary><b>Can I use a Bluetooth headset?</b></summary>

Yes: tap the pill above the microphone. Over Bluetooth the voice has call quality.

</details>

<details><summary><b>What do I need?</b></summary>

- A PC with Windows 11.
- A phone with Android 10 or later, 64-bit (Android 12 for Bluetooth headsets).
- Google Play services, to scan the QR code.
- Both on the same router, using UDP port 47800.
- [VB-CABLE](https://vb-audio.com/Cable/).

</details>

<details><summary><b>How big is it and what does it use?</b></summary>

The window weighs about 8 MB, uses about 80 MB of memory, 11 to 13 % of one core while drawing the voice and about 1 % when idle (measured on 2026-12-23).

| Situation | Result |
| :--- | :--- |
| Normal use | Almost no lost packets or dropouts |
| Screen off for 2 min | About 0.6 % dropouts; delay grows by some 20 to 30 ms |
| Wi-Fi off for 10 s | Comes back on its own; about 12 s of silence |

Not measured: the total voice delay and a one-hour endurance run.

</details>

<details><summary><b>How do I build it?</b></summary>

You need Rust, CMake and Android Studio with its SDK. `scripts\comprobar-entorno.ps1` says what is missing. The code, its comments and the script names are in Spanish.

```powershell
. .\scripts\entorno.ps1
```

```powershell
cargo build --release --locked -p pc
```

```powershell
.\scripts\compilar-movil.ps1 -Apk
```

| Folder | Holds |
| :--- | :--- |
| `crates/enlace` | Pairing and the encrypted connection |
| `crates/audio` | Compression, buffer and clocks |
| `crates/pc` | The Windows program |
| `crates/movil` | The phone side, called from Kotlin |
| `android/` | The Android app |

</details>

<details><summary><b>What doesn't it do?</b></summary>

- It does not send the PC's sound to the phone.
- The window does not stay in the system tray: closing it stops the microphone.
- If the PC's address on the network changes, you have to pair again.
- Tested only on Windows 11 and on one phone model.

</details>

## Author and credits

Made by [dithmarpatpar300-lgtm](https://github.com/dithmarpatpar300-lgtm) and published under the [MIT License](LICENSE).

**VB-CABLE** belongs to VB-Audio ([www.vb-cable.com](https://www.vb-cable.com)) and is *donationware*: all participations are welcome. Professional use requires buying licenses. The open source libraries in use are listed in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).
