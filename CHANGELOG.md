<h1 align="center">Changelog</h1>

<p align="center"><b>English</b> · <a href="CHANGELOG.es.md">Español</a></p>

What changed in each version of [RustWaves](README.md), what was measured and what is still untested. Newest first.

The first five versions came out on the same day, 2026-12-24, 0.5.0 one day later, 0.6.0 and 0.6.1 two days later, 0.6.2, 0.6.3, 0.6.4 and 0.6.6 three, 0.7.0 four, 0.7.1 and 0.8.0 five, and 0.9.0 six. None of them had weeks of use before the next one. Times are UTC−5.

## 0.9.0 · 2026-12-30

Scanning the code is no longer enough to pair.

**New**

- **The number when pairing.** When you scan the QR code, the phone shows four digits and you type them on the PC. Until then it does not get in: no voice, no sound, no control, no files. Before, whoever scanned the code during the 2 minutes it is on screen got paired, even from a photo. You get one minute and three tries.
- **“Not my phone”.** If the PC asks and your phone shows no number, someone else scanned the code: press it and they do not get in.
- **Messages that say what happened.** If the PC does not let you in, time runs out, the connection drops or the code no longer works, the phone says so and tells you what to do.

**Changed**

- **For the number to be asked, both need 0.9.0.** With the new PC, a phone on an earlier version cannot be paired, and the PC says so; with an earlier PC, the new phone pairs without a number. Phones that were already paired carry on as before, with nothing to type.
- Hiding the PC window cancels the code that was on screen.
- The text on the light buttons of the PC reads more cleanly, above all with another font.

**Check your list**

- The number only protects you from now on. On the PC, open **Phones** and forget any you do not recognise.

**Not yet**

- The number does not help if you type one that somebody else reads out to you: type only the one you see on your phone.
- If you switch to another app while the phone is showing the number, Android may cut the connection, and you have to scan the new code.
- It was tried on one Windows 11 PC with a Galaxy S26 Ultra, and in an Android emulator. On Linux only the code tests were run.

## 0.8.0 · 2026-12-29

Sending takes fewer steps.

**New**

- **Copy what arrives (Windows).** When the PC saves what the phone sent, **Copy** leaves it ready to paste into another program. It shows with photos, videos, music, PDFs and documents. It does not show with programs, compressed files, documents that may carry macros (.doc, .xls and .ppt too) or types RustWaves does not know; with one of those in the transfer, it does not show for any.
- **Scan a code (phone).** Under **Files and links**: scan a QR code or a barcode and, once you confirm it, it goes to the PC. From a Wi-Fi code only the password goes, hidden; two-step verification codes are hidden too. The QR code that pairs a PC is neither sent nor paired from there.
- **Keys to send what you copied (Windows).** You choose them in Settings › **Keyboard shortcut**; none are set at first. From any program they open the usual confirmation: nothing goes out until you accept it. If the window was hidden or minimized, it goes back to that afterwards.
- **The transfer waits for the phone.** What you drag or pick while the phone is not connected waits for 10 minutes and goes out when you open RustWaves on it. It only goes to that phone, one waits at a time, and it is not saved to disk: closing RustWaves forgets it, and it asks you first.

**Changed**

- Ctrl + C, Ctrl + V and Ctrl + X can no longer be chosen as the shortcut that mutes you: copying and pasting would stop working on the whole PC.

**Not yet**

- On Linux there is no **Copy** and there are no keys.
- What you copied, with Ctrl + V or with the keys, does not wait for the phone: it needs to be connected.
- It was tried on one Windows 11 PC with a Galaxy S26 Ultra, and in an Android emulator. How each program pastes what **Copy** leaves depends on that program.

## 0.7.1 · 2026-12-29

The window does not stall when the PC is busy, and the phone uses less.

**Improved**

- **On Windows, the window responds with the processor at 100 %.** RustWaves goes one step ahead of normal programs, and animations draw at most about 200 frames per second. In a test copy, the slowest frame of an animation went from 122 to 7 ms.
- **With the microphone on, nobody talking and the app on screen, the phone app uses less than half:** it only redraws when something changes. In an emulator it went from 35 to 14.5 % of one core. While you talk, the difference is smaller and was not measured. With the app off screen it uses the same as before.
- **Your voice arrives more evenly when the phone is busy:** sending it now has audio priority. In an emulator at 100 %, waits longer than 40 ms went from 13 to 1 in 44 s.
- **Turning the microphone off cuts your voice on that same tap,** and neither turning it on nor off freezes the screen while Android gets it ready.
- **With 100 files,** the window that asks whether you accept them draws about eight times faster.
- The PC's list of fonts and the phone's list of apps are remembered, and brought up to date in the background.

**Fixed**

- When you reopened the app right away, it could stay on "Looking for PC" with the PC on.
- With the PC busy, the phone could say the program "didn't respond" even though the song had changed: now the PC waits 2 s instead of 1.
- Seeking in foobar2000 from the phone could cut your voice for a moment.
- When the PC woke up with **By app** on, it could start sending silence for the whole time it had been asleep.

**Not yet**

- Opening RustWaves is no faster, on the PC or on the phone.
- When the PC is full, RustWaves goes ahead of other programs. It uses little, but whether a game notices was not measured.
- The figures come from a single Windows 11 PC and an Android emulator. The only phone it was tried on is a Galaxy S26 Ultra with that PC, without measuring: foobar2000 and waking the PC included.

## 0.7.0 · 2026-12-28

Files, photos, links and text between the phone and the PC, both ways.

**New**

- **From the phone:** tap the disc next to your PC. **Files and links** has **Photos and videos**, **Files**, **Take a photo** and **What I copied**. Also with **Share** from another app. Nothing goes out until you confirm it.
- **From the PC:** **Send to phone**, in the window and in the menu of the icon next to the clock; dragging onto the window, or Ctrl + V, also with a screenshot. With more than three files, a program or something you copied, it shows it to you first.
- **No file is saved unless you accept it** on the device that receives it, within 60 s. It goes to **Downloads › RustWaves**: a repeated name gets a number and replaces nothing. RustWaves never opens it by itself.
- **Programs and types RustWaves does not know** carry their own warning. Among other files they go apart and switched off: **Accept** saves the rest. Shortcuts, and files Windows can use without you opening them, do not go through.
- **On Windows, what arrives is marked as coming from outside.** Programs, compressed files, documents with macros and unknown types are handed to Windows so your antivirus can look at them.
- **A link or a text of up to 1000 characters** shows on the other device and is not saved: you open or copy it there. A longer one travels as a text file. What an app marked as a password arrives hidden and never becomes a file. An address with unusual letters shows without **Open**.
- **The sound goes first:** if voice or music is passing, the file goes slower and says so. The phone keeps sending when you leave the app; if you swipe it away from recents, it stops.
- **If it is cut off,** what already arrived stays and **Send the rest** sends what is missing.
- **Receiving can be turned off:** on the PC, in **Phones**, for each phone; on the phone, in Settings › **From the PC**. After three refusals in a row, that device stops asking for 10 min.
- Up to 100 files at a time, 2 GB each and 4 GB in total. The receiving device must be left with 1 GB free.

**Fixed**

- If you turned on **Control my music** without having given the notification permission, its silent notification did not show. Now the app asks for it right then; if you say no, it turns on anyway.
- On Windows, RustWaves opened web pages by calling another program by name. Now it asks Windows directly.

**Not yet**

- **Folders:** send them as a `.zip`. It does not resume a file cut off halfway either, keeps no history and does not accept without asking.
- One transfer at a time, counting both directions. With RustWaves closed on the phone, the PC cannot send it anything.
- Update both: with an earlier version on either one, nothing can be sent.
- **On Linux** you send by dragging onto the window: there is no button to pick, no Ctrl + V and no notifications. What arrives carries no mark and goes through no antivirus. A text can be saved, not copied; a password, only seen.
- **Tried on one phone only.** With the finished app, on a Galaxy S26 Ultra and a Windows 11 PC, these worked: sharing photos, the photo taken on the spot, dragging a file and pasting a screenshot, a large video with sound and the screen off, accepting from the notification, and sending a program. Before building it, a trial program moved more than 1 GB each way with that phone near the router: none of the voice was lost, 0.19 % of the music was missing in one direction, and the sound was delayed by 41 ms at worst.
- Untested: Android 10 to 16, a real Linux PC, Downloads on OneDrive or a USB drive, and far from the router.

## 0.6.6 · 2026-12-27

The PC says what is playing on your phone, and the volume keeps in step.

**New**

- **Which song is playing, with Spotify:** title and artist in **Speaker**, in **Microphone** and in the menu of the icon next to the clock; how far along it is, in **Speaker** and in that menu. The title and artist also show in Windows' own media controls. Turn on "Device Broadcast Status" in Spotify's settings; on the phone, Settings › **From the PC** tells you whether it is arriving.
- **With other apps, their name,** if they tell Android they are playing. Samsung Music does. YT Music does not: there it only says that music is playing on your phone.
- **Waves of what plays on the phone,** really measured, and still when nothing plays. The phone sends six numbers, not the sound. RustWaves must already have the microphone permission; the microphone is not turned on.
- **"Your phone didn’t respond":** the PC says so if you ask it to resume and nothing starts playing, as with YT Music and the screen off.
- **While hearing the PC, a drop of up to 30 s no longer turns the sound off:** the phone waits in silence and carries on by itself. If you took your headphones off meanwhile, it does not play through the phone's speaker.

**Fixed**

- **The phone's volume from the PC** did not move at some points of the bar and jumped at others. Now the bar only stops where the phone can. On Samsung phones that allow it, it goes 1 by 1.
- If you pressed another button before the phone answered, that press could be lost.
- On Windows, turning a VPN on or off on the PC cut the connection even if the Wi-Fi had not changed.
- If VB-CABLE disappeared for a moment, your voice stayed on the speakers. Now it goes back to the cable by itself.
- On Windows, the voice output stayed open with no phone or microphone, and that can keep the PC from sleeping. Now it opens when you talk and is released afterwards.
- When the PC woke up, its overdue tasks ran all at once.
- On Android 10 to 13, the Wi-Fi could save power with the screen off while sound was going through.

**Not yet**

- **The cover, moving through the song from the PC,** or the title from other apps. All of that needs "notification access", and Play Protect may block apps from outside the store that ask for it: in our test it did.
- In the PC window, titles in Japanese, Chinese, Korean, Arabic and other scripts show as boxes.
- If you turn on **Control my music** without having given RustWaves the notification permission, the silent notification does not show. You can still turn it off in Settings or by swiping the app away from recents.
- Spotify only tells when something changes: if you connect mid-song, the title arrives with the next one, or when you pause and resume.
- Update both: with an earlier version on either one you do not see what is playing. Coming from 0.6.4 you also get what 0.6.5 brought, which was not published on its own.
- **Tried only on one Galaxy S26 Ultra with Windows 11:** the song from Spotify, the volume from 0 to 10, YT Music with the screen off and a Wi-Fi drop. Other phones and other apps are untested. The Android 10 to 13 fix, the PC going to sleep, the VPN and VB-CABLE coming back have not been seen on real devices. How much battery the waves use has not been measured.

## 0.6.5 · came with 0.6.6

The PC controls the music on your phone.

**New**

- **Pause, resume and change songs on the phone without touching it.** On the PC, **Speaker** has the buttons and the phone's volume, and **Microphone** has pause and next. While nothing is playing, **Speaker** says so.
- **Outside the window too, on Windows:** in the menu of the icon next to the clock, in Windows' own media controls and with the keyboard's media keys. Those have pause, previous and next; the volume is only in **Speaker**.
- **You allow it, on the phone:** Settings › **From the PC** › **Control my music**. It comes turned off and the PC cannot turn it on. It is only for that PC: if you pair again, it is off again.
- **It goes on when you leave the app,** with a silent notification. **Stop** ends it until you open the app again; if you tap it with the app on screen, it also turns the permission off, just like in Settings. It leaves by itself after 30 min without the PC, or if you swipe the app away from recents.

**Fixed**

- On Android 10 and 11, the name and battery of your headphones and watch showed on the PC without you asking. Now you have to tap **See battery** there too.
- A watch you had already taken off its charger could still show as "charging" when you came back to the app.
- The Galaxy Buds case was forgotten on every connection. Now it is remembered for up to an hour, without the charging bolt: it may have changed meanwhile.
- If the PC came back with another address while the phone was waiting for it in the background, opening the app did not look for it by name again. Now it does.
- On Linux, changing networks could briefly show that RustWaves was already open when it was not.

**Not yet**

- Both devices need 0.6.5. If the PC has an earlier one, the phone asks you to update it and spends no battery waiting for it.
- **YT Music without Premium** goes silent when it is no longer on screen, and the PC cannot wake it up: there, only the volume moves.
- Start the music on the phone yourself: the PC does not pick songs or open apps. Android does not say whether a song change got through, either.
- While **Speaker** shows a notice in the right column, like the one about echo when you talk and hear the PC at once, its buttons and the volume are not there. The ones in **Microphone**, the menu and the keys remain.
- If music is playing on both, Windows decides which one gets the keyboard's keys.
- If the phone is hearing the PC and has the PC's music in the system bar, the buttons are greyed out: those keys would reach RustWaves instead. They stay that way after you stop hearing it, until you play music on the phone again. While the phone sends its sound to the PC, its volume moves with the usual bar.
- **Tried only on one Galaxy S26 Ultra:** with the screen off, Samsung Music and Spotify obeyed everything. YT Music, without Premium, only while on screen. Other apps and other phones are untested.
- Staying connected uses some battery; how much has not been measured.
- On Linux the window's buttons are there, but not the clock menu, the system's media controls or the keys, and nobody has used it on a real Linux desktop.

## 0.6.4 · 2026-12-27

The phone finds your PC even if its address changes, and tells you why the link dropped.

**New**

- **Finds your PC without scanning the code again.** If the router gives the PC another address, the phone looks for it by name on your network. It does so by itself on every drop; with **Find my PC** you do it right away. Only the PC you paired gets in.
- **When it comes back, it says what happened:** your PC was asleep, it was off, it changed address, or how long the drop lasted. If the Wi-Fi was weak, that too.
- **With no Wi-Fi, or on another network,** it says so instead of just "No signal". With no Wi-Fi, one tap opens its settings. Meanwhile it keeps trying on its own.
- **The phone's battery shows on the PC,** next to its name. At 15% or less, not charging and in use, the PC warns you once. If your PC is a laptop, its battery shows on the phone.
- **So does the battery of your headphones and watch,** the ones linked to the phone over Bluetooth, up to four. From Android 12 on, first tap **See battery** in Settings › **From the PC**: it needs the "Nearby devices" permission. On Android 10 and 11 they show by themselves, without asking. RustWaves does not look for other devices. With Galaxy Buds you also see the case. If your headphones are at 10% or less and could cut out, the PC warns you.
- **While the phone or a Galaxy Fit3 is charging, it says how long is left.** Android works it out for the phone and RustWaves for the watch, which is why it says "about". Without enough data, it only says it is charging.

**Changed**

- With the phone locked, the card with the PC's music always shows the title, artist and cover, even if Android hides the content of your notifications there. If you do not want that, turn it off in Settings.
- In **Phones**, the ⏯ symbol next to the phone is gone: it looked as if something was playing, and only meant that it can control the PC.

**Fixed**

- When the phone came back from another address, the PC sometimes told it that another phone had taken its place, and it stopped trying.
- When a QR code was rejected, technical text showed up before the reason.

**Not yet**

- Both devices need 0.6.4 and to have connected once with it: that is when the phone learns your PC's name.
- Some networks do not let that question through, such as guest or work networks. There, if the address changes, you have to scan the code.
- The phone asks for your PC's name on whatever Wi-Fi it is on, away from home too, and that question is not encrypted: anyone on that Wi-Fi can see it. It lets nobody in.
- Tested on one Windows 11 PC and one Galaxy S26 Ultra: the phone's, headphones' and watch's batteries on the PC, the cover with the phone locked, losing Wi-Fi and coming back, and closing RustWaves on the PC and opening it again. Windows answering to its name was measured from that phone: 20 out of 20.
- **Not tested on real devices:** reconnecting after an address change, the "was asleep" and "was off" reasons, and a laptop's battery. They passed their automatic tests, and their screens were seen in an emulator.
- **Headphones and watches:** how to read them was measured with Galaxy Buds Core, a Galaxy Fit3 and a Galaxy S26 Ultra. Other brands are untested; a device that does not report its charge shows as "connected". The case and the watch come from undocumented Samsung messages, which may change.
- The Fit3 only reports when its charge changes: after opening the app it can take hours to show. The time left was compared with a single charge: from 85% it was off by 3 min or less; before that it falls short.
- The Galaxy Buds case also shows only when something changes, so it may take a while after opening the app.
- The Linux program passed its automatic tests, but this version was not used on a real Linux desktop. For the phone to find it by name, that Linux needs Avahi, and a laptop with two batteries only shows one. Batteries show there, but there are no low-battery warnings.

## 0.6.3 · 2026-12-27

Your fonts stay with you, even while you try others.

**Better**

- **Text has a third option, Custom,** on the PC and the phone. It shows up when you change something in **By part**, and it says which font you used. Before, "System" stayed selected even with almost everything in another font.
- **Trying another option no longer erases your changes.** Your custom one stays saved and comes back with one tap, with its sizes, weights and italics. To erase it, use **Reset to defaults**.
- What you had already changed in 0.6.2 becomes **Custom** by itself.

**Not yet**

- There is a single custom one on each device: you cannot save several, and it does not travel between the PC and the phone.
- Tested on one Windows 11 PC and one Galaxy S26 Ultra. The Linux program passed its automatic tests, but this version was not used on a real Linux desktop.

## 0.6.2 · 2026-12-27

The app is written in the font you like, and a call no longer cuts the PC's sound.

**New**

- **Text,** in the settings of the PC and the phone: pick your device's own font, which is the default, or a serif one. **By part** you change the font, size, weight and italics of the titles, the text, the notes and the rest. On the PC the whole window can also grow, up to 150%.
- **Your fonts, on the PC:** **By part → Other…** has the fonts you have installed, each one written in itself, with a search box. Symbol fonts and those without an ñ are left out.
- **Your fonts, on the phone:** open a .ttf or .otf file and use it. The app keeps its own copy and asks for no permission.

**Better**

- **You keep hearing the PC during a call,** whether it is Discord, WhatsApp or a phone call. Before, joining a room from the phone stopped the PC's sound in your headphones. A user told us, and was right. It goes quiet only while it rings, and one tap turns it off.
- What you send from the phone to the PC is not cut either.
- The microphone toward the PC turns off and stays locked during the call, as before: it belongs to the call. When the call ends, tap it to come back.
- **If Bluetooth makes it sound worse, the app says so.** Tap **Why?** and it tells you what is going on and how to get the quality back. It needs Android 12 or newer.
- **By app, on the PC, is calmer:** one list with no border around each app, so they never bump into each other. Only the icon of what goes to the phone dances. Four apps fit whole; with more, the edge darkens where the list goes on, and you scroll with the wheel or the bar.
- **foobar2000 now has its progress bar** on the phone, and you can move it. It does not tell Windows where the song is, so RustWaves reads it from its window, also when minimized. It needs its status bar and its seek bar visible.

**Not yet**

- The voice of a call cannot be sent to the PC: Android gives it to no app. To hear your friends on the PC, join the room from the PC and use the phone as the microphone.
- Tested on an emulator, with phone calls and with an imitation of an app call. With the real Discord, on a Galaxy S26 Ultra with wired and Bluetooth headphones, the PC kept playing. On a real phone, WhatsApp and a regular phone call are still untested.
- **With Bluetooth headphones,** everything sounds worse during a call if it uses their microphone: Bluetooth switches to its call mode, for all apps. RustWaves cannot avoid it. To keep the quality, join the room from the PC and talk through the phone's microphone: tested with Discord and a pair of Galaxy Buds. With wired headphones the quality barely changes: only the volume drops a little.
- Your fonts do not travel between the PC and the phone: each one has its own.

## 0.6.1 · 2026-12-26

Your voice comes through cleaner, also when you talk far from the phone.

**New**

- **Clean up while you talk:** removes fans and street noise while you speak too, not only in the pauses. It may change your voice a little. Off by default; it is in **Noise and howling**.
- **Far away,** in **Even out the voice:** raises a voice that arrives quiet, because you are far or because the phone's microphone picks up little. It turns the clean-up on, so the noise is not raised too.
- **Copy report,** in **Not connecting?:** copies what the PC checked, to paste where you ask for help. It has no names, addresses or codes, and RustWaves does not send it anywhere.

**Better**

- The **Call** profile turns the clean-up on when you pick it. If you already had it picked, nothing changes until you tap it again.
- With the phone's screen reader you can now use the choices and sliders in the settings.
- When you stop the sound between the PC and the phone, in either direction, its wave fades from the side that stopped it, like the microphone's. It used to vanish at once.

**Fixed**

- If you took your headphones off while sending your music, the volume key made the phone's speaker play. It now stays quiet and the key keeps moving the PC.
- With very large text, the “PC and phone” button was cut off. It now says “Both”.

**Not yet**

- It does not remove room echo or another person talking, and it does not promise to remove the keyboard.
- Measured with synthetic English voices and a simulated room: a far voice went up about 21 dB. With a deep voice and a fan almost as loud, some noise stays in the pauses.

**When you update**

- Everything new is off: people hear you as they did with 0.6.0.
- To clean your voice and use “Far away” from the phone, update **both the PC and the phone**. From the PC it works even if the phone has 0.6.0.

## 0.6.0 · 2026-12-26

The phone also controls what is playing on the PC, and connecting by USB cable now has its own page.

**New**

- **Control the PC's music from the phone:** pause, change tracks and move the volume, for the whole PC or for a single program. You see the title, the cover and how far along it is. Windows only, and only with programs that tell Windows what is playing.
- **The PC decides.** Nobody controls anything until you turn on **Can control this PC** for that phone, and you can take it back at any time.
- **A disc with what is playing** next to the drawing of your PC. Its edge follows the music. Tap it to see the controls; hold it to pause or resume.
- **Move through the song** with your finger, if the program on the PC allows it. Some don't, or don't say how long the song is.
- **PC music in the system bar,** off by default. Android and each brand decide where it shows. With it on, the title can be seen while the phone is locked, unless you hide the content of your notifications there.
- **Connect by USB cable:** a page takes you through it step by step. Note: while you share over USB, the PC uses the phone's internet, even if it has its own.

**Fixed**

- The phone remembered a single address for the PC, so it did not come back by itself when you went from the cable to Wi-Fi. It now remembers up to four.

**Not yet**

- Tried by hand on one Windows 11 PC and one Galaxy S26 Ultra: the disc, the song bar, the system bar, and connecting by cable and going back to Wi-Fi.
- Moving through the song depends on each program. On that PC, Chrome allows it; foobar2000, while paused, neither allowed it nor said how long the song was.
- **Untested:** headset buttons, two phones at once, one hour in a row, the screen reader, battery use, and this version on other phones.
- On Linux the phone does not control the music.

**When you update**

- To control the music, update **both the PC and the phone**. With an older version on one side, the disc says so and the rest should work as before; that mix was only checked with automated tests.
- Coming from 0.5.0 you also get what is in 0.5.1, 0.5.2 and 0.5.3, which were not released separately.

## 0.5.3 · came with 0.6.0

RustWaves works together with Radixdot, the island for Windows by the same author, which is not published yet. If you don't use it, nothing changes.

- The island says they can hear you when your microphone is on, and its waves follow your voice. You can mute yourself from it. **It can never turn the microphone on.**
- The two programs talk inside Windows, without using the network and without passing sound.

## 0.5.2 · came with 0.6.0

**New**

- **A shortcut to mute yourself** from any program, Ctrl + Alt + M. You can change it or turn it off in the settings.
- **Why won't it connect?** A page checks the network, the firewall and the virtual cable, and says what is missing. What it can, it fixes with one button.
- **An Android quick button** to turn the microphone on without looking for the app.

## 0.5.1 · came with 0.6.0

The **X** no longer stops RustWaves on Windows: it hides it next to the clock and the sound goes on. On the phone, only the version number changes.

**New**

- **The X hides the window** and RustWaves keeps working. The first time, a notice says where it went.
- **An icon next to the clock.** One click opens the window. A right-click opens a menu to mute the microphone, hear the PC on the phone, stop the phone's music, open the settings and update.
- **To close it completely:** right-click the icon and choose **Quit RustWaves**.
- **Start with Windows** now opens it hidden.
- Opening it again shows the one that was already open, instead of an error.

**Measured**

On a single PC, with no phone connected: hidden, it barely uses the processor (16 ms in 10 s) and takes about 83 MB of memory, the same as with the window in view.

**Not yet**

- Tried on a single Windows 11 PC: by hand with the phone connected, and installing over 0.5.0 with `setup-rustwaves.exe`.
- **Untested:** starting hidden after restarting the PC, the `.msi` while the window is hidden, running it as administrator, and several monitors with different scaling.
- There is no icon on Linux: closing the window still stops RustWaves.

**If you go back to 0.5.0**

- Turn off **Start with Windows** first. 0.5.0 does not understand starting hidden and shows an error when you sign in. If that already happened, turn it off and on again in its settings.

## 0.5.0 · 2026-12-25

The phone also plays on the PC, as if the PC were its speaker. The first try on a real phone did not go well; after the fixes, the second one did, but it was **short: two sends, of 42 and 4 seconds, on one phone**.

**New**

- **Hear on the PC what is playing on the phone,** in stereo: everything, or only the apps you pick. You turn it on with **Send** on the phone. On the PC you choose the volume and the output, and you can tap **Stop**.
- The PC cannot turn sending on or choose what is sent. The sound never goes out through the microphone's cable.
- While you send, the phone goes silent and its volume keys turn the PC up and down. To hear it on both, untick **Mute this phone**. When you stop, it gets its volume back.
- Android asks for permission every time, with the same dialog it uses for recording the screen. RustWaves only copies the sound, not the screen. The microphone permission is needed too, because Android requires it; sending does not turn the microphone on.
- No sound is saved. The phone remembers which apps you picked and tells your PC their names so it can show them.
- **Settings and help, redesigned** on the PC and the phone, with a new **About RustWaves** page. On the phone, the panels follow your finger when you drag their handle.

**Fixed**

- After a short Wi-Fi dropout, your voice and the PC's sound stayed silent even though the network was fine again. This happens in 0.4.1. On a simulated network they now come back almost at once.
- After more than 5 seconds with nothing arriving, the first half second of sound was lost.
- On the phone, turning off **Hear PC** could freeze the screen for 1 second. It no longer waits for the sound to finish, and it did not freeze in the second try on a real phone.

**Measured**

On a simulated network inside a single PC, not on real Wi-Fi.

| Situation | 0.4.1 | 0.5.0 | |
| :--- | :--- | :--- | :--- |
| Dropout of 0.5 to 6 s: the voice is back in | 0.6 to 2.4 s | 8 to 37 ms | Better * |
| Same, the PC's sound | up to 2 s; with 4 and 6 s dropouts it did not come back during the test | 3 to 49 ms | Better * |
| Network very slow to answer (400 ms round trip): voice delay | 210 ms | 308 ms | **Worse** * |
| Network extremely slow to answer (500 ms), with the music at its peak | everything arrives | 83 % of the voice and 80 % of the music arrive | **Worse** |
| Wi-Fi almost down (25 KB/s): voice that arrives | 90 to 92 % | 100 % in one test and 77 % in another | Depends on the network |

\* Measured before the last network adjustment and not repeated since.

- **Phone to PC:** 260 to 270 ms of delay over one simulated hour, with no silences; 320 to 390 ms with 1 to 5 % loss and stalls of up to 300 ms. That is only the network and the PC's wait, not the total delay.
- **Copying the sound with the phone locked and silent:** 6 min 40 s without gaps, once, on a real phone but with a test app.

**Not yet**

- **First try on a real phone, with an earlier build:** the phone started playing again when its volume was turned up, and there were dropouts. One of them lost about 0.8 seconds: Samsung froze the app when switching to the recent apps, and RustWaves cannot prevent that.
- **Second try, with this version:** the volume-up key went to the PC and the phone went back to silent at each step; its volume came back when stopping. Dropouts were not measured.
- **Untested while sending, on a real phone:** the volume-down key, the screen off, switching to the recent apps, **Stop** on the PC, Bluetooth headsets and a Wi-Fi dropout. Also one hour in a row, Android 10 to 16, other models, and sound output on Linux.
- Some apps don't let their sound be copied. Calls, notifications and alarms are not sent.
- **Send** and **Hear PC** don't run at the same time. The microphone can stay on.
- A call stops the sending, and so do about 30 seconds without signal. It does not come back on its own: you have to tap **Send** and accept the permission again.
- The PC waits at least 250 ms so the sound does not break up. Fine for music and podcasts; with a video, the sound will be late.
- If the only app you picked can't be copied and the phone is silent, you hear nothing anywhere. There is a new warning for that case, tested only on the emulator.
- If Android force-closes the app while you send, the phone stays silent until you open it again. If you had also unplugged your headphones by then, you may have to touch the volume.
- With all the sound selected, a video that an app shows muted could be heard on the PC. This has not been checked.

**Updating**

- To send the phone's sound, update **both the PC and the phone**. With 0.4.1 on one side, your voice and the PC's sound keep working (tested on a PC, not with devices, and before the Wi-Fi dropout fixes).
- Even if you don't use **Send**, it is best to update both. Coming back sooner after a dropout depends on the device that sends: the phone for your voice, the PC for its sound. If the one that receives is still on 0.4.1 and the Wi-Fi holds more than about 4 seconds and releases them all at once, new sound could take up to about 1 second, longer than today. This comes from reading the code; it was not measured with mixed versions.

## 0.4.1 · 2026-12-24, 22:35

RustWaves tells you when there is a new version and updates from the app. The sound and the connection did not change.

**New**

- It looks for a new version once a day and tells you. You can turn that off. Nothing is downloaded or installed until you tap.
- **Update** works on Windows (installed with `setup-rustwaves.exe`, or portable) and on Android. Copies installed with the `.msi`, and Linux, open the download page.
- Every download is checked against our own signature.
- On Windows, if the new version does not open, the previous one comes back. On Android there is no way back.
- The download bar draws three waves that move with the speed.
- From this version on, RustWaves reads one small file from GitHub on its own once a day. GitHub sees your IP address; nothing of yours is sent.

**Better**

- The PC and the phone share their version and say which one needs updating.

**Fixed**

- With the `.msi`, if installing a new version failed, you could be left with none. It was found by reading the code, not from a real case, and it has not been tried with an install that fails. It was not in the release notes.

**Not yet**

- Updating was rehearsed with test versions on a PC, on the emulator and on a real phone, always with Android 17. A real update from GitHub has not happened yet: the next version will be the first.
- Play Protect blocked the update on the emulator and on the real phone. It only installed with **More details → Install anyway**.
- Not rehearsed: the portable version on a FAT32 or exFAT drive, and updating from a Windows account without administrator rights.
- After updating on Windows, the downloaded file is left behind: about 4.6 MB for the installed copy. The portable version leaves its own too, according to the code.
- If you open the portable version through a folder link, two copies may be left open after updating.
- The Windows programs are still not signed.
- After a short Wi-Fi dropout, the sound takes a while to come back, as in 0.4.0. This was found after publishing it.

**Updating**

- Coming from 0.4.0 or earlier, update **both the PC and the phone** by hand, just this once.
- 0.4.1 and 0.4.0 work together in both directions: tested with a real phone and an early build of 0.4.1. With 0.1.0 to 0.3.0 there are only automatic tests and a reading of the code.

## 0.4.0 · 2026-12-24, 18:49

The phone is also the PC's speaker, and there is an experimental version for Linux.

**New**

- **Speaker:** listen on the phone to what is playing on your Windows PC, in stereo. It starts off on every connection.
- **By app:** you pick which programs go to the phone and the rest stays on the PC. When you turn it off, each one gets its volume back; if you closed it earlier, it gets it back once it is open again together with RustWaves.
- **Phone only:** the PC goes quiet while the phone plays it. Its sound comes back when you turn it off, lose the phone or close RustWaves; after a crash, when you open RustWaves again.
- A warning if Windows is playing through **CABLE Input**: in that case your calls would hear everything on the PC.
- A setup guide inside the app, on the PC and on the phone, with VB-CABLE detection.
- **Linux x64, experimental:** the phone as the microphone, with no extra driver.

**Better**

- The waves are drawn from the bass, mids and treble of what is really sounding, the same way on the PC and on the phone.
- New phone screen: listening on one side and talking on the other.
- When the network is jammed, the oldest sound is dropped instead of being sent late. This applies to your voice too. It was not measured against 0.3.0.

**Fixed**

- **Copy** on the PC did not reach the Windows clipboard: pasting gave you nothing new. The fault had been there since 0.1.0.
- If the PC changed networks with the phone connected and you tapped **Forget**, the phone could keep sending voice until it left. It was found by reading the code, not from a real case. It was not in the release notes.

**Measured**

- **Speaker, 10.5 minutes:** 1 skip of 210 ms, when a notification arrived, and about 0.15 s without sound in total. One real phone, home Wi-Fi, screen off almost all the time, a single run and with a build older than the published one.
- There is no measurement of what the speaker or the new waves use.

**Not yet**

- Linux was tried only inside Windows (WSL), with a real phone. The voice arrived, but in the automatic test the sound comes out with gaps. Nobody has tried it on a real Linux PC. On Linux there is no speaker, and the key is not stored encrypted: the file permission protects it.
- Untested on the speaker: the pause with a real call, wired, USB-C or Bluetooth headphones, and Wi-Fi that goes away and comes back.
- Untested: the first steps from scratch with the new guide.
- With **By app**, if you pick a program that opens others (a game store, for example) and a game opened from it is playing, the store may arrive with no sound; if you pick both, the game may arrive doubled. This comes from reading the code.
- After a short Wi-Fi dropout, your voice and the PC's sound take a while to come back even though the network is fine again. This was found after publishing it; earlier versions were not checked.
- Tested only on Windows 11 and one phone model.

**Updating**

- To use the speaker, update **both the PC and the phone**. With an earlier version on one side, your voice keeps working; that comes from reading the code, not from a test with devices.

## 0.3.0 · 2026-12-24, 11:14

A portable version, and everything in one download. The sound did not change.

**New**

- **Portable:** extract it and it runs without installing, also from a USB stick. Its data stays in the `datos` folder, next to the program. It was tried on a single PC, also from a USB stick.
- A `.zip` with the installer and the VB-CABLE package together.

**Better**

- **Start with Windows** only refers to the copy you are using: the installed one and the portable one don't overwrite each other.
- If another RustWaves is already open, it says so.

**Not yet**

- VB-CABLE has to be installed once on each PC, as administrator, also with the portable version.
- The portable version has to be paired again on each PC and for each Windows user.
- Anyone who can write to the portable folder can change the program and authorize another phone: don't lend that drive.
- Untested at the time: wired headsets, uninstalling, the `.msi`, VB-CABLE on a clean PC, the portable version on a second PC, **Start with Windows** with both copies, and the 0.3.0 app on a phone.
- No new measurements were made.

**Updating**

- Updating **the PC** is enough. On the phone it is optional: the app is the same as in 0.2.0, except for the version number.

## 0.2.0 · 2026-12-24, 10:39

You choose which of the phone's microphones listens, and part of the voice lost on the network is recovered.

**New**

- Choose the phone's microphone, a wired one or, from Android 12, the one in your Bluetooth headset. RustWaves never switches to Bluetooth on its own.
- The PC and the phone show which microphone is really listening. In 0.1.0, with a Bluetooth headset on, it could be listening through the phone's without saying so.
- If the chosen microphone drops out while you talk, it carries on with the phone's and tells you. From then on, whatever is around the phone is transmitted.

**Better**

- A lost piece of voice is recovered from the next one, at **Normal** and **High** quality. Not at **Saver**.

**Measured**

- **Recovered voice:** in an automatic test with a generated signal, the error in the lost piece drops to half or less. How many dropouts it avoids on a real Wi-Fi was not measured.
- How much detail the voice loses by carrying that copy, and whether the phone uses more, was not measured either.

**Not yet**

- Over Bluetooth the voice has call quality, the headset's noise cancelling may switch off, and **Raw** capture does not work: **Natural** is used instead. Seen with a single headset model.
- Untested at the time: wired headsets, uninstalling, the `.msi`, and VB-CABLE on a clean PC. Tested only on Windows 11 and one phone model.

**Updating**

- Update **both the PC and the phone**. It installs over the previous version and keeps your pairing.
- If you update only one, your voice should keep working, but you won't see which microphone is listening and lost voice may not be recovered. This comes from reading the code and from automatic tests, not from a test with devices.

## 0.1.0 · 2026-12-24, 01:02

First public version: the phone as the PC's microphone.

**New**

- Discord, WhatsApp, Meet, Zoom or another program receives your voice when you pick **CABLE Output**. It needs VB-CABLE, a driver by another author.
- You pair by scanning a QR code once; the first scan needs internet. The PC remembers several phones and plays one at a time.
- Everything travels encrypted over the local network and only paired devices get in. The microphone only turns on with a tap on the phone. No audio is saved.
- The connection comes back on its own after a dropout. If it lasts more than about 30 seconds, you have to tap the microphone again.
- It keeps sending with the screen off, with a persistent notification to mute.
- If a call comes in, the microphone is muted and locked. It does not come back on its own when you hang up.
- Volume, three kinds of capture, voice levelling, filters, effects and three profiles, shared between the PC and the phone.
- Protection against howling. It cuts it sooner and it lasts less; it does not guarantee there will be none with the speakers very loud.
- Choice of quality and response. English and Spanish.
- A Windows installer that can also download VB-CABLE, an `.msi` with the program only, and the Android app.

**Measured**

On December 22 and 23, almost everything only once, with builds slightly older than the published one. Unless stated otherwise: one phone with Android 17 on Wi-Fi and the PC on a cable, on the same router.

| Situation | Result |
| :--- | :--- |
| Normal use, about 55 s | 2 pieces lost and 4 dropouts; each piece lasts 10 ms and about 100 arrive per second |
| Screen off for 2 min, with the phone connected by USB | Nothing lost; about 70 brief dropouts (around 0.6 % of the time) and 20 to 30 ms more delay |
| Phone's Wi-Fi off for 10 s | Comes back on its own; about 12 s of silence |
| PC at 100 % load, without phone or Wi-Fi | 1 or 2 gaps in 30 s and 3 in 60 s; the goal was none |
| PC speaker | Adds about 32 ms. This is not the total delay |
| PC window | Weighs about 8 MB; about 80 MB of memory; 11 to 13 % of one core while drawing the voice and about 1 % when idle. How it was measured was not written down. Another reading on the 23rd, with no phone connected: 71 MB and 0.3 % |

**Not yet**

- Not measured: the total voice delay, one hour of continuous use, and the phone's battery and temperature.
- Closing the PC window stops the microphone.
- If the PC's address on the network changes, you have to pair again.
- Someone inside your network could get in the way of pairing, and the encryption is not quantum-resistant.
- The Windows programs are not signed: Windows may say "Windows protected your PC".
- Untested at the time: uninstalling, the `.msi`, and VB-CABLE on a clean PC. Tested only on Windows 11 and one phone model.
- The **Copy** button on the PC did not work. We did not say so at the time; it was fixed in 0.4.0.

## Download sizes

In MB (one million bytes), from the files published on GitHub. This is what you download, not what it takes up once installed.

| Version | Installer | Portable | All in one | `.msi` | Android | `.deb` | `.tar.gz` |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0.4.1 | 4.60 | 6.10 | 5.76 | 3.78 | 8.20 | 3.96 | 4.78 |
| 0.4.0 | 4.52 | 6.02 | 5.68 | 3.72 | 8.11 | 3.92 | 4.73 |
| 0.3.0 | 4.26 | 5.72 | 5.42 | 3.50 | 7.92 | – | – |
| 0.2.0 | 4.26 | – | – | 3.50 | 7.92 | – | – |
| 0.1.0 | 4.25 | – | – | 3.49 | 7.89 | – | – |

## How we measure, and what we can't promise

- **These are few tests.** Almost everything was measured once, on one Windows 11 PC and with one phone model. On your devices and your Wi-Fi it may be different.
- **A simulated network is not your Wi-Fi.** It is good for comparing two versions under the same conditions, not for promising a figure.
- **There is no measured performance improvement between the published versions.** The usage figures are from 0.1.0, with the microphone only, and were not repeated.
- **"Untested" does not mean it fails.** It means we don't know.
- **Security was reviewed by the project itself,** mostly by reading the code. There is no external audit, and several of the fixes that came out of those reviews were not reviewed again.
- **If you build it yourself:** the published code of 0.2.0 and 0.3.0 did not build the Android app on a clean machine, and that of 0.4.0 did not build the Linux package. The downloads were not affected.
- If something does not match what you see, tell us in [Issues](https://github.com/dithmarpatpar300-lgtm/RustWaves/issues).
