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

<p align="center">
  <a href="https://www.producthunt.com/products/rustwaves"><picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.producthunt.com/widgets/embed-image/v1/featured.svg?post_id=1382916&theme=dark">
    <img src="https://api.producthunt.com/widgets/embed-image/v1/featured.svg?post_id=1382916&theme=light" width="250" height="54" alt="RustWaves on Product Hunt">
  </picture></a>
</p>

<p align="center"><b>English</b> · <a href="README.es.md">Español</a></p>

<p align="center">
  <a href="#download">Download</a> ·
  <a href="#use">Use</a> ·
  <a href="#your-pcs-sound-on-the-phone">Speaker</a> ·
  <a href="#your-phones-sound-on-the-pc">Send sound</a> ·
  <a href="#control-your-pcs-music">Control</a> ·
  <a href="#send-files-photos-and-links">Files</a> ·
  <a href="#if-the-connection-drops">Reconnect</a> ·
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

Talk into your phone and Discord, WhatsApp, Meet, Zoom or any program on the PC receives it as one more microphone. You can also hear your PC's sound on the phone, or your phone's sound on the PC. And you run the PC's music from the phone: pause, change songs, move through them and turn the volume up or down. It works the other way too: from the PC you pause the phone's music, change songs and move its volume. And between the two you pass files, photos, links and text.

<p align="center">
  <img src="docs/imagenes/voice.png" width="72%" alt="RustWaves window with a voice coming in">
  <img src="docs/imagenes/phone.png" width="21%" alt="The phone app sending the voice to the PC, with the PC's music on a disc">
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

### Tested phones

| Phone | What was tested | PC |
| :--- | :--- | :--- |
| Samsung Galaxy S26 Ultra | Everything: microphone, speaker, sending the sound and passing files | Windows 11 LTSC |
| Honor X6 | Works | Windows 11 Pro |
| Samsung Galaxy S25 FE | Microphone, speaker and sending the sound | Windows 11 LTSC |

Tried it on another one? [Tell us here](https://github.com/dithmarpatpar300-lgtm/RustWaves/issues), whether it works or not.

## Use

**Install (PC and phone) → Same Wi‑Fi → Scan the QR and type the number → Talk, listen or both**

1. On the PC, install with the **VB-CABLE** box ticked and restart (only the microphone needs it).
2. On the phone, install the app, tap **Scan QR code** and scan the one the PC shows (the first time needs internet). The phone shows four digits: type them on the PC.
3. **To talk:** tap the microphone and, in your program, pick **CABLE Output**.
4. **To hear the PC on the phone:** tap the speaker on the phone.
5. **To hear the phone on the PC:** on the phone, pick **Send** above that same button and tap it.
6. **To run the PC's music:** on the PC, turn on **Can control this PC** in the **Phones** tab; on the phone, tap the disc next to your PC.
7. **To run the phone's music:** on the phone, turn on **Control my music** in Settings › **From the PC**; on the PC, use the buttons in **Speaker**.
8. **To send files, photos or links:** on the phone, tap the disc next to your PC or use **Share** in another app; on the PC, press **Send to phone** or drag them onto the window. Files are accepted on the other device.

> [!TIP]
> With the microphone and the speaker on, wear headphones on the phone to avoid echo. No Wi-Fi? [Connect them by cable](#no-wi-fi-by-usb-cable).

<p align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="docs/imagenes/flujo-en-movil.svg">
    <img src="docs/imagenes/flujo-en.svg" width="720" alt="From installing to using: same Wi-Fi, pair once with the QR code and its number and, once connected, turn on the microphone, the speaker or sending the phone's sound, what each one lets you choose and what turns it off; and send files, photos and links both ways">
  </picture>
</p>

## Your PC's sound on the phone

<p align="center"><img src="docs/imagenes/speaker.png" width="72%" alt="RustWaves window with the PC's sound playing on the phone"></p>

- **All:** everything you would hear on the PC, in stereo. Keep it playing on both, or **Phone only** to mute the PC.
- **By app:** pick which apps go to the phone; the rest stays on the PC. Each app gets its volume back when you turn it off; if you closed it first, the next time it is open while RustWaves runs.
- It always starts off. If you were hearing it and the connection drops for under 30 s, it carries on by itself. Turn it on from the phone or from the PC, with the app open on the phone.

## Your phone's sound on the PC

<p align="center"><img src="docs/imagenes/send.png" width="72%" alt="RustWaves window with the phone's sound playing on the PC"></p>

- **Everything or only the apps you pick,** in stereo. Turn it on with **Send** on the phone; on the PC you choose the volume and where it plays.
- The phone goes silent and its volume keys turn the PC up and down. To hear it on both, untick **Mute this phone**.
- Android asks for permission every time, with the same dialog it uses for recording the screen. RustWaves only copies the sound.
- It is meant for music and podcasts: it arrives with some delay, which you will notice in a video. Some apps don't let their sound be copied.
- It does not run at the same time as hearing the PC on the phone. The microphone can stay on.

## Control your PC's music

<p align="center">
  <img src="docs/imagenes/control-en.png" width="30%" alt="The Your PC sheet on the phone: the song, the bar to move through it and the volumes">
</p>

- **A disc next to your PC** shows what is playing, and its edge follows the music. Tap it to open the controls; hold it to pause or resume.
- **Pause, change songs and move through them** with your finger. You can also change the volume of the whole PC or of a single program.
- **The PC decides:** nobody controls anything until you turn on **Can control this PC** for that phone. Take it back at any time.
- **In Android's system bar,** if you turn it on in the settings: see and run the music without opening the app. The title, artist and cover show while the phone is locked.
- Windows only, and only with programs that tell Windows what is playing. Some don't let you move through the song or don't say how long it is.

## Control your phone's music

<p align="center"><img src="docs/imagenes/manage.png" width="72%" alt="RustWaves window with the song playing on the phone, its buttons and its volume"></p>

- **From the PC,** in **Speaker**: pause, previous, next and the phone's volume. **Microphone** keeps pause and next at hand.
- **On Windows, also without opening the window:** in the menu of the icon next to the clock, in Windows' own media controls and with the keyboard's media keys.
- **The phone decides:** it comes turned off and can only be turned on there, in Settings › **From the PC** › **Control my music**. It goes on when you leave the app, with a silent notification to stop it, and leaves by itself after 30 min without the PC. It uses some battery.
- **What is playing:** with Spotify you see the title, the artist and how far along it is, if you turn on "Device Broadcast Status" in its settings. With other apps, their name if they tell it (Samsung Music does, YT Music does not). Not the cover, nor moving through the song: Android requires a permission for that, and Play Protect may block apps from outside the store that ask for it: in our test it did.
- **The waves are of what is really playing.** RustWaves must already have the microphone permission; the microphone is not turned on.
- **You start the music on the phone.** YT Music without Premium goes silent when it is no longer on screen: there, only the volume moves.
- Both need 0.6.5 or later; to see what is playing, 0.6.6.

## Send files, photos and links

<p align="center">
  <img src="docs/imagenes/files.png" width="72%" alt="RustWaves window with the question before saving what the phone sends">
  <img src="docs/imagenes/files-phone.png" width="21%" alt="The same question on the phone, when the PC sends">
</p>

- **From the phone:** tap the disc next to your PC and, under **Files and links**, pick photos, files, a photo you take right there or **What I copied**. From another app too, with **Share** › RustWaves.
- **Scan a code:** in that same list, scan a QR code or a barcode with the phone and send what it says to the PC. From a Wi-Fi code only the password goes, hidden. Scanning a code never opens anything or pairs.
- **From the PC:** press **Send to phone**, drag onto the window or press Ctrl + V, also with a screenshot. On Windows, from the menu of the icon next to the clock as well.
- **With your own keys, on Windows:** choose them in Settings › **Keyboard shortcut** and send what you copied from any program. It always shows you what is about to go out before sending it.
- **Phone not connected?** What you drag or pick waits for it for 10 minutes and goes out when you open RustWaves on it. One transfer waits at a time and, if you close RustWaves on the PC, it is forgotten.
- **Whoever receives decides:** no file is saved without **Accept**, and there are 60 s to do it. It goes to **Downloads › RustWaves**, without replacing another, and RustWaves never opens it by itself. On Windows, **Copy** leaves photos, videos, music, PDFs and documents ready to paste.
- **Programs** go through too, with a separate warning. So does a type of file RustWaves does not know. Shortcuts do not go through.
- **A link or a short text** does not ask: it shows on the other device, and you decide whether to open or copy it. It is not saved.
- **The sound goes first:** if voice or music is passing at the same time, the file goes slower.
- Up to 100 files at a time, 2 GB each and 4 GB in total. Both need 0.7.0 or later; what is new in 0.8.0 only asks you to update the side where you use it.

> [!NOTE]
> This is not the same as **Send**, above the speaker button: that one sends [the phone's sound](#your-phones-sound-on-the-pc).

## If the connection drops

<p align="center">
  <img src="docs/imagenes/find.png" width="52%" alt="The phone with no signal and the Find my PC button and, once back, the card that says what happened">
</p>

- **It comes back on its own.** If the router gave your PC another address, the phone looks for it by name on your network, without scanning the code again. **Find my PC** looks right away.
- **It tells you what happened:** the PC was asleep, it was off, it changed address, or how long the drop lasted. With no Wi-Fi, or on another network, it says so too.
- **Searching never turns the microphone on.** After more than 30 s out, tap it again. If you were hearing the PC, that also comes back by itself when the drop lasts under 30 s; after that, tap the speaker again.
- Both need 0.6.4 or later, and to have connected once with it. Some networks, such as guest or work ones, do not let the question through.

## No Wi-Fi: by USB cable

<p align="center"><img src="docs/imagenes/cable-en.png" width="72%" alt="RustWaves window with the phone connected by cable"></p>

- On the PC, open **?** → **Not connecting?** → **Connect by cable**. The page takes you step by step and shows what is missing.
- The first time you scan a QR code and type on the PC the number the phone shows. When you go back to Wi-Fi, the phone reconnects on its own.

> [!WARNING]
> While the phone shares its internet over USB, the PC uses that internet even if it has its own, and it can use up your mobile data.

## With Radixdot, the island for Windows

Radixdot is a dynamic island for Windows 11 by the same author. It is not published yet; RustWaves is already prepared for it. With both apps open, the island shows when you can be heard and its waves follow your voice. From there you can mute and unmute yourself, send the PC's sound to the phone, stop the phone's music and open RustWaves.

The island can never turn the microphone on. The two apps talk inside your PC, without the network and without passing sound to each other. It is optional: each one works without the other.

## Linux (experimental)

> [!WARNING]
> Tried only inside Windows (WSL, Ubuntu 22.04), where a real phone paired and its voice reached the microphone. Nobody has tried it yet on a real Linux PC.

- **What was tried is the microphone:** your phone's voice reaches your apps. The speaker and the control of the PC's music are Windows only for now. The phone's sound on the PC, the buttons for its music and sending files are untested on Linux.
- **To send files** you drag them onto the window: there is no button to pick them, no Ctrl + V and no notifications. What arrives carries no mark and goes through no antivirus, and a text is saved instead of copied.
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
| 🎵 **Control the PC** | Pause, song, position and volume of the PC's music, from the phone (Windows) |
| ⏯️ **Control the phone** | Pause, song and volume of the phone's music, from the PC. On Windows, also with the media keys |
| 📁 **Files and links** | Files, photos, programs, links and text, from the phone to the PC and back. Files are saved only if you accept them |
| 🔌 **By cable** | Without Wi-Fi, over USB, with a page that guides you |
| 〰️ **Live waves** | Bass, mids and treble drawn from what is really sounding, on both screens |
| 🎧 **Choose the microphone** | The phone's, a wired one or, from Android 12, your Bluetooth headset |
| 📷 **Pairing** | One QR code and a four-digit number, once |
| 🔁 **Reconnection** | The link comes back on its own, even if the PC changes address, and says why it dropped; after more than 30 s out, tap the microphone again |
| 🔋 **Batteries** | The phone's, its headphones' and its watch's show on the PC. On Windows it warns if the phone or the headphones are low while you use them. A laptop's shows on the phone |
| 🌙 **Screen off** | Keeps sending, with a persistent notification to mute |
| 🕒 **Next to the clock** | On Windows, the X hides it and the sound goes on; its icon has a menu |
| ⌨️ **Shortcut** | Ctrl + Alt + M mutes you from any Windows program. It comes turned off: turn it on, or change the keys, in Settings › **Keyboard shortcut**. Right there you choose other keys to send what you copied to the phone |
| ⚡ **Quick button** | Turns the microphone on from Android's quick settings, without looking for the app |
| 🩺 **Not connecting?** | Checks the network, the firewall and the virtual cable, fixes what it can and copies a report to ask for help |
| 📞 **Calls** | You keep hearing the PC; your microphone toward it turns off and stays locked. When the call ends, tap it to come back |
| 🎛️ **Sound** | Volume, capture, voice levelling (also from far away) and three profiles |
| 🧹 **Filters and effects** | Clean up while you talk; low and high cut, noise; anti-howl on natural or raw capture; radio, deep voice, high voice and echo |
| 📶 **Link** | Pick quality and response |
| 🔤 **Text** | Font, size, weight and italics to your taste, also with the fonts you have |
| 🌐 **Languages** | English and Spanish, on the PC and the phone |

## How it works

Your voice, the PC's sound, the phone's sound, the music control and the files travel over the same encrypted link.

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

**The control of the PC's music**

<p align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="docs/imagenes/mando-en-movil.svg">
    <img src="docs/imagenes/mando-en.svg" width="720" alt="Where a command goes: the phone sends it encrypted; the Windows PC checks that it comes from the paired phone and that it has permission, and hands it to the program that is playing">
  </picture>
</p>

**The control of the phone's music**

<p align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="docs/imagenes/manejo-en-movil.svg">
    <img src="docs/imagenes/manejo-en.svg" width="720" alt="Where a command goes: the PC sends it encrypted; the phone checks that it comes from its paired PC and that it has permission, and sends the key to the music app, as headphones do">
  </picture>
</p>

**A file, in either direction**

<p align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="docs/imagenes/archivos-en-movil.svg">
    <img src="docs/imagenes/archivos-en.svg" width="720" alt="Where a file goes: the sender picks and confirms it, and only its name and size go first; the receiver has 60 seconds to accept it; then it travels encrypted and is saved in Downloads › RustWaves, on Windows with the mark that it came from outside, and it does not open by itself">
  </picture>
</p>

**Finding your PC after a drop**

<p align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="docs/imagenes/busca-en-movil.svg">
    <img src="docs/imagenes/busca-en.svg" width="720" alt="Finding the PC: the phone tries the addresses it remembers and asks for the PC's name on the local network; it only keeps the one with the paired fingerprint, and then says what happened">
  </picture>
</p>

**Pairing**

<p align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="docs/imagenes/pareo-en-movil.svg">
    <img src="docs/imagenes/pareo-en.svg" width="720" alt="Pairing: the PC shows a QR code, the phone connects and sends the code, the PC sends it four digits, you type them on the PC and from then on they know each other by fingerprint">
  </picture>
</p>

## Security and privacy

- **The sound, the controls, the files and everything the two devices tell each other are encrypted** (TLS 1.3), and only paired devices get in.
- **Scanning the QR code is not enough to get in.** The phone that scans it shows a four-digit number, and it is only paired once you type it on the PC: you get one minute and three tries. So whoever takes a photo of the code does not get in. Type only the number you see on your own phone; if it shows none, press **Not my phone**. Both need 0.9.0: an earlier PC does not ask for the number, and an earlier phone cannot pair with a new PC.
- **The microphone only turns on with a tap on the phone.** The PC cannot turn it on.
- **The PC's sound only goes to your paired phone** and starts off; it only carries on by itself after a drop of under 30 s, if you were already hearing it.
- **The phone's sound is only sent when you tap the speaker button with Send picked,** and only to your paired PC. The PC cannot turn it on or choose what is sent; it can only stop it.
- **The phone only controls the PC's music if you allow it on the PC.** The permission covers music and volume, nothing else. Without it, the PC does not even send the titles.
- **The PC only controls the phone's music if you allow it on the phone.** It covers pause, song change and volume, and only for that PC. The phone tells whether something is playing, its volume, the name of the app and, with Spotify, the song; the waves are six numbers, not the sound. None of it leaves your network.
- **No file is saved unless you accept it on the device that receives it.** After three refusals in a row, that device stops asking for 10 min. If you do not want to receive, turn it off on the PC, in **Phones**, and on the phone, in Settings › **From the PC**.
- **On Windows, what arrives is marked as coming from outside,** like what you download from the internet; on a disk that does not take that mark, a program is not saved. Programs, compressed files, documents with macros and unknown types are handed to Windows so your antivirus can look at them. None of that promises a file is harmless: save only what you expect.
- **To find your PC, the phone asks for its name on whatever Wi-Fi it is on,** away from home too. That question is not encrypted: anyone on that Wi-Fi can see your PC's name. Only the paired PC gets in: its fingerprint is checked.
- **They tell each other only what is needed, encrypted:** the PC, its name, its addresses on your network, how long it has been on and when it slept; and each one, its battery. The phone also tells the name and battery of the devices connected to it, never their address: only if you tap **See battery** and, from Android 12 on, give permission. It never leaves your network.
- **No audio is recorded** and the PC does not listen outside the local network.
- **On its own, RustWaves only uses the internet to look for new versions:** once a day, one small file is read from GitHub. GitHub sees your IP address, as when you open this page; nothing of yours is sent. Turn it off under **Settings → About RustWaves → Check once a day**, on the PC and on the phone.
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

No. Phone and PC must be on the same router or joined by a USB cable, and neither the sound nor the files leave your network.

</details>

<details><summary><b>How do I update?</b></summary>

RustWaves tells you when there is a newer version, and nothing is downloaded or installed until you tap. On Windows (installed with `setup-rustwaves.exe`, or portable) and on Android, **Update** downloads it, checks our signature and installs it. Android asks you to confirm, and Play Protect may warn that it does not know the developer, or block it: if it does, try again and choose **More details → Install anyway**. Copies installed with the `.msi`, and Linux, open the download page instead. Coming from 0.4.0 or earlier, update by hand once.

</details>

<details><summary><b>Can I use a Bluetooth headset?</b></summary>

Yes: tap the pill above the microphone. Over Bluetooth the voice has call quality.

</details>

<details><summary><b>I'm in a Discord room, how do I use it?</b></summary>

- **With Discord on the phone,** you keep hearing the PC in your headphones, along with the room.
- **To hear your friends on the PC,** join the room from Discord on the PC and pick **CABLE Output** as the microphone (on Linux, **RustWaves**). If it is missing, install VB-CABLE. This way they play on the PC and you talk through the phone. The voice of a call on the phone cannot be sent to the PC, because Android gives it to no app.

</details>

<details><summary><b>I can't control the PC's music</b></summary>

On the PC, open **Phones** and turn on **Can control this PC** for your phone. Both need version 0.6.0 or later. If a program does not show up, it is not telling Windows what is playing.

</details>

<details><summary><b>I can't control the phone's music</b></summary>

On the phone, turn on **Control my music** in Settings › **From the PC**. Both need version 0.6.5 or later. If you tapped **Stop**, or more than 30 min went by without the PC, open the app again. With YT Music without Premium, the buttons only work while it is on screen.

</details>

<details><summary><b>I can't send a file</b></summary>

Both need version 0.7.0 or later. From the PC, what you drag or pick waits 10 minutes for you to open RustWaves on the phone; what you copied, and what you send from the phone, needs them to be connected. The receiving device has 60 s to accept; if the PC is locked, it answers that nobody is there. If it says it doesn't receive, turn it on in **Phones** (PC) or in Settings › **From the PC** (phone). Only one transfer runs at a time. If it is cut off, what already arrived stays, and **Send the rest** sends what is missing. Send a folder as a `.zip`.

</details>

<details><summary><b>What do I need?</b></summary>

- A PC with Windows 11 (Linux x64 is experimental).
- A phone with Android 10 or later, 64-bit (Android 12 for Bluetooth headsets).
- Google Play services, to scan codes: the pairing QR and the ones you send.
- Both on the same router or joined by a USB cable, using UDP port 47800.
- [VB-CABLE](https://vb-audio.com/Cable/), on Windows.

</details>

<details><summary><b>How big is it and what does it use?</b></summary>

The Windows program weighs about 13 MB. Single readings on one PC:

| Situation on the PC | Memory | Processor |
| :--- | :--- | :--- |
| Window open, phone paired (0.6.0) | about 100 MB | about 3.5 % of one core |
| Hidden next to the clock, no phone (0.5.1) | about 83 MB | next to nothing: 16 ms in 10 s |
| Drawing the voice (0.1.0) | about 80 MB | 11 to 13 % of one core |

The link, measured with 0.1.0 and the microphone only:

| Situation | Result |
| :--- | :--- |
| Normal use | Almost no lost packets or dropouts |
| Screen off for 2 min | About 0.6 % dropouts; delay grows by some 20 to 30 ms |
| Wi-Fi off for 10 s | Comes back on its own; about 12 s of silence |

Since 0.7.1, RustWaves goes one step ahead of normal programs on Windows, so that its window responds even when the PC is busy. Whether a game notices was not measured.

Not measured: the total voice delay, a one-hour endurance run and how much battery it uses.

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
| `crates/novedad` | Versions and the signed announcement of a new one |
| `crates/paquete` | The Windows installer |
| `android/` | The Android app |

</details>

<details><summary><b>What doesn't it do?</b></summary>

- It does not send the phone's calls, notifications or alarms to the PC.
- On Linux it does not stay in the system tray: closing the window stops the microphone. On Windows, the X hides it, and you quit by right-clicking its icon.
- If the PC changes address on a network that does not let the phone look for it by name, you have to scan the code again. The phone remembers the last four.
- It does not control the music of a Linux PC.
- It does not show the cover of what is playing on the phone, nor let you move through the song. The title, only with Spotify.
- In the PC window, titles in Japanese, Chinese, Korean or Arabic show as boxes.
- It does not send folders, does not resume a file cut off halfway, keeps no history of transfers and does not accept files without asking.
- On Linux there is no speaker, and it is untested on a real PC.
- Tested only on Windows 11 and on [these phones](#tested-phones).

</details>

## Author and credits

Made by [dithmarpatpar300-lgtm](https://github.com/dithmarpatpar300-lgtm) and published under the [MIT License](LICENSE).

**VB-CABLE** belongs to VB-Audio ([www.vb-cable.com](https://www.vb-cable.com)) and is *donationware*: all participations are welcome. Professional use requires buying licenses. The open source libraries in use are listed in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).
