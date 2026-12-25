<p align="center"><img src="docs/imagenes/logo.svg" width="96" alt="RustWaves logo"></p>

<h1 align="center">RustWaves</h1>

<p align="center"><b>Your phone as your PC's microphone and speaker, over your own network and encrypted.</b><br>
Free and open source. No accounts, no ads and no cloud.</p>

<p align="center">
  <a href="https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest"><img src="https://img.shields.io/github/v/release/dithmarpatpar300-lgtm/RustWaves?label=release&color=d94300" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-d94300" alt="MIT license"></a>
  <img src="https://img.shields.io/badge/Windows-11-d94300" alt="Windows 11">
  <img src="https://img.shields.io/badge/Linux-experimental-d94300" alt="Linux, experimental">
  <img src="https://img.shields.io/badge/Android-10%2B-d94300" alt="Android 10 or later">
  <img src="https://img.shields.io/badge/built_with-Rust-d94300" alt="Built with Rust">
</p>

<p align="center"><b>English</b> · <a href="README.es.md">Español</a></p>

<p align="center">
  <a href="#download">Download</a> ·
  <a href="#use">Use</a> ·
  <a href="#your-pcs-sound-on-the-phone">Speaker</a> ·
  <a href="#your-phones-sound-on-the-pc">Send</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#security-and-privacy">Security</a> ·
  <a href="#faq">FAQ</a> ·
  <a href="CHANGELOG.md">What's new</a>
</p>

<p align="center"><img src="docs/imagenes/hilo.svg" width="100%" alt="Your voice travels from the phone to the PC"></p>

<p align="center">
  <a href="https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/setup-rustwaves.exe"><img src="docs/imagenes/boton-windows-en.svg" width="272" alt="Download for Windows"></a>
  <a href="https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/rustwaves.apk"><img src="docs/imagenes/boton-android-en.svg" width="272" alt="Download for Android"></a>
</p>

Talk into your phone and Discord, WhatsApp, Meet, Zoom or any program on the PC receives it as one more microphone. You can also hear your PC's sound on the phone, or your phone's sound on the PC.

<p align="center">
  <img src="docs/imagenes/voice.png" width="72%" alt="RustWaves window with a voice coming in">
  <img src="docs/imagenes/phone.png" width="21%" alt="The phone app sending its sound to the PC">
</p>

## Download

| File | What it is for |
| :--- | :--- |
| [setup‑rustwaves.exe](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/setup-rustwaves.exe) | **Windows:** installs and, if you want, downloads VB-CABLE |
| [rustwaves.apk](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/rustwaves.apk) | **Android:** the phone app |
| [setup‑rustwaves.msi](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/setup-rustwaves.msi) | **Command line:** the program only; in the firewall allow private networks only |
| [RustWaves‑windows‑x64.zip](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/RustWaves-windows-x64.zip) | **All in one:** the installer and the VB-CABLE package |
| [RustWaves‑portable‑x64.zip](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/RustWaves-portable-x64.zip) | **Portable:** use RustWaves without installing it, VB-CABLE alongside |
| [RustWaves‑linux‑x64.deb](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/RustWaves-linux-x64.deb) | **Linux (experimental):** Ubuntu, Linux Mint, Debian and Pop!_OS |
| [RustWaves‑linux‑x64.tar.gz](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/RustWaves-linux-x64.tar.gz) | **Linux (experimental):** just the program, to run without installing |
| [SHA256SUMS.txt](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/SHA256SUMS.txt) | Checksums to verify your download |

> [!IMPORTANT]
> Download RustWaves only from [Releases](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases). The Windows installers are not signed: if "Windows protected your PC" shows up, check the file against `SHA256SUMS.txt` before going on.

## Use

**Install (PC and phone) → Same Wi‑Fi → Scan the QR → Talk, listen or both**

1. On the PC, install with the **VB-CABLE** box ticked and restart (only the microphone needs it).
2. On the phone, install the app, tap **Scan QR code** and scan the one the PC shows (the first time needs internet).
3. **To talk:** tap the microphone and, in your program, pick **CABLE Output**.
4. **To hear the PC on the phone:** tap the speaker on the phone.
5. **To hear the phone on the PC:** on the phone, pick **Send** above that same button and tap it.

> [!TIP]
> With both on, wear headphones on the phone to avoid echo.

<p align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="docs/imagenes/flujo-en-movil.svg">
    <img src="docs/imagenes/flujo-en.svg" width="720" alt="From installing to using: same Wi-Fi, pair once with the QR code and, once connected, turn on the microphone, the speaker or sending the phone's sound; what each one lets you choose and what turns it off">
  </picture>
</p>

## Your PC's sound on the phone

<p align="center"><img src="docs/imagenes/speaker.png" width="72%" alt="RustWaves window with the PC's sound playing on the phone"></p>

- **All:** everything you would hear on the PC, in stereo. Keep it playing on both, or **Phone only** to mute the PC.
- **By app:** pick which apps go to the phone; the rest stays on the PC. Each app gets its volume back when you turn it off; if you closed it first, the next time it is open while RustWaves runs.
- It always starts off, also after reconnecting. Turn it on from the phone or from the PC, with the app open on the phone.

## Your phone's sound on the PC

<p align="center"><img src="docs/imagenes/send.png" width="72%" alt="RustWaves window with the phone's sound playing on the PC"></p>

- **Everything or only the apps you pick,** in stereo. Turn it on with **Send** on the phone; on the PC you choose the volume and where it plays.
- The phone goes silent and its volume keys turn the PC up and down. To hear it on both, untick **Mute this phone**.
- Android asks for permission every time, with the same dialog it uses for recording the screen. RustWaves only copies the sound.
- It is meant for music and podcasts: it arrives with some delay, which you will notice in a video. Some apps don't let their sound be copied.
- It does not run at the same time as hearing the PC on the phone. The microphone can stay on.

## Linux (experimental)

> [!WARNING]
> Tried only inside Windows (WSL, Ubuntu 22.04), where a real phone paired and its voice reached the microphone. Nobody has tried it yet on a real Linux PC.

- **Microphone only:** your phone's voice reaches your apps. The speaker is Windows only for now, and the phone's sound on the PC is untested on Linux.
- No VB-CABLE: RustWaves creates a microphone called **RustWaves** while it is open. It needs PipeWire or PulseAudio.
- Install the `.deb` with `sudo apt install ./RustWaves-linux-x64.deb`, or extract the `.tar.gz` and follow its `LEEME.txt`.
- With a firewall on, open UDP port 47800 to your local network only.
- The key is not encrypted on Linux: the file permission protects it.

## What it does

| Feature | Detail |
| :--- | :--- |
| 🎙️ **Microphone in Windows** | In your programs you pick **CABLE Output** |
| 🔊 **Speaker** | The PC's sound on the phone, all of it or app by app |
| 📲 **Send** | The phone's sound on the PC, everything or only the apps you pick |
| 〰️ **Live waves** | Bass, mids and treble drawn from what is really sounding, on both screens |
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

Your voice, the PC's sound and the phone's sound travel over the same encrypted link.

**Your voice, from the phone to the PC**

<p align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="docs/imagenes/cadena-en-movil.svg">
    <img src="docs/imagenes/cadena-en.svg" width="720" alt="Where your voice goes: the phone captures, compresses and encrypts it; the PC decrypts, orders and filters it and plays it into CABLE Input, and your program takes it from CABLE Output">
  </picture>
</p>

**The PC's sound, to the phone**

<p align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="docs/imagenes/sonido-en-movil.svg">
    <img src="docs/imagenes/sonido-en.svg" width="720" alt="Where the sound goes: the Windows PC captures what is playing, compresses it in stereo and encrypts it; the phone decrypts it, orders it and plays it on its speaker or headphones">
  </picture>
</p>

**The phone's sound, to the PC**

<p align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="docs/imagenes/envio-en-movil.svg">
    <img src="docs/imagenes/envio-en.svg" width="720" alt="Where the sound goes: the phone copies what is playing, compresses it in stereo and encrypts it; the PC decrypts it, orders it and plays it on the speakers or headphones you pick">
  </picture>
</p>

**Pairing**

<p align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="docs/imagenes/pareo-en-movil.svg">
    <img src="docs/imagenes/pareo-en.svg" width="720" alt="Pairing: the PC shows a QR code, the phone connects and sends the code, the PC checks it and from then on they know each other by fingerprint">
  </picture>
</p>

## Security and privacy

- **Everything encrypted** (TLS 1.3) and only paired devices get in.
- **The microphone only turns on with a tap on the phone.** The PC cannot turn it on.
- **The PC's sound only goes to your paired phone** and starts off on every connection.
- **The phone's sound is only sent when you tap Send,** and only to your paired PC. The PC cannot turn it on or choose what is sent; it can only stop it.
- **No audio is recorded** and the PC does not listen outside the local network.
- **On its own, RustWaves only uses the internet to look for new versions:** once a day, one small file is read from GitHub. GitHub sees your IP address, as when you open this page; nothing of yours is sent. Turn it off under **Settings → Look → Updates**.
- Keys are stored encrypted: by Windows on the PC and with Android's Keystore on the phone. On Linux the key is only protected by file permissions.
- Known limits: someone inside your network could get in the way of pairing, and the encryption is not quantum-resistant.

## FAQ

<details><summary><b>Discord or WhatsApp can't hear me</b></summary>

Pick **CABLE Output** as the microphone in that program. If it is missing, install VB-CABLE and restart the PC.

</details>

<details><summary><b>I hear nothing on the phone</b></summary>

Keep RustWaves open on the phone and tap the speaker. If the PC is playing through **CABLE Input**, pick your speakers as the Windows output; otherwise your calls would hear all the PC's sound through your microphone.

</details>

<details><summary><b>Does it work over the internet?</b></summary>

No. Phone and PC must be on the same router, and no sound ever leaves your network.

</details>

<details><summary><b>How do I update?</b></summary>

RustWaves tells you when there is a newer version, and nothing is downloaded or installed until you tap. On Windows (installed with `setup-rustwaves.exe`, or portable) and on Android, **Update** downloads it, checks our signature and installs it. Android asks you to confirm, and Play Protect may warn that it does not know the developer, or block it: if it does, try again and choose **More details → Install anyway**. Copies installed with the `.msi`, and Linux, open the download page instead. Coming from 0.4.0 or earlier, update by hand once.

</details>

<details><summary><b>Can I use a Bluetooth headset?</b></summary>

Yes: tap the pill above the microphone. Over Bluetooth the voice has call quality.

</details>

<details><summary><b>What do I need?</b></summary>

- A PC with Windows 11 (Linux x64 is experimental).
- A phone with Android 10 or later, 64-bit (Android 12 for Bluetooth headsets).
- Google Play services, to scan the QR code.
- Both on the same router, using UDP port 47800.
- [VB-CABLE](https://vb-audio.com/Cable/), on Windows.

</details>

<details><summary><b>How big is it and what does it use?</b></summary>

The window weighs about 8 MB, uses about 80 MB of memory, 11 to 13 % of one core while drawing the voice and about 1 % when idle (measured on 2026-12-23, version 0.1.0, microphone only).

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

- It does not send the phone's calls, notifications or alarms to the PC.
- The window does not stay in the system tray: closing it stops the microphone and the speaker.
- If the PC's address on the network changes, you have to pair again.
- On Linux there is no speaker, and it is untested on a real PC.
- Tested only on Windows 11 and on one phone model.

</details>

## Author and credits

Made by [dithmarpatpar300-lgtm](https://github.com/dithmarpatpar300-lgtm) and published under the [MIT License](LICENSE).

**VB-CABLE** belongs to VB-Audio ([www.vb-cable.com](https://www.vb-cable.com)) and is *donationware*: all participations are welcome. Professional use requires buying licenses. The open source libraries in use are listed in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).
