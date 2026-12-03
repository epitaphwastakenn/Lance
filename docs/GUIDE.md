# Lance user guide

[Português](GUIA.md)

Lance records clips and recordings of your screen with the NVIDIA GPU encoder (NVENC). It keeps the last few minutes all the time (the replay buffer) and saves a clip when you press a hotkey, click the tray icon or say "Jarvis, clip that".

The same guide ships in the program folder as `README.txt` (Portuguese: `LEIA-ME.txt`).

## Contents

- [Requirements](#requirements)
- [Installing](#installing)
- [First run](#first-run)
- [Language](#language)
- [Closing the window](#closing-the-window)
- [Updates](#updates)
- [Default hotkeys](#default-hotkeys)
- [Voice commands](#voice-commands)
- [Audio on separate tracks](#audio-on-separate-tracks)
- [Video defaults](#video-defaults)
- [Clips, editor and export](#clips-editor-and-export)
- [Appearance](#appearance)
- [Performance](#performance)
- [Anti-cheat](#anti-cheat)
- [Tray](#tray)
- [Where things are](#where-things-are)
- [Common problems](#common-problems)
- [How to remove](#how-to-remove)
- [Licenses](#licenses)

## Requirements

- Windows 10/11 x64 and an NVIDIA GPU with a recent driver (HEVC: GTX 10xx or newer; AV1: RTX 40xx or newer).
- .NET Desktop Runtime 10 (x64) for the app window (`Lance.exe`). The installer checks for it and, if it is missing, shows a button to Microsoft's download page ("Download .NET 10.0 Desktop Runtime x64"). The engine (`lance-core.exe`) works without it.
- No Visual C++ Redistributable needed.
- Windows N editions: install the Media Feature Pack (it provides the AAC audio encoder).
- Disk space: the default buffer (10 min at 50 Mbps) takes up to about 3.75 GB in `%LOCALAPPDATA%\Lance\buffer`.

## Installing

Download `Lance-Setup.exe` from the [Releases](https://github.com/epitaphwastakenn/Lance/releases) page and run it.

- It does not ask for administrator rights. It installs to `%LOCALAPPDATA%\Programs\Lance` (you can pick another folder), adds a Start menu shortcut, a desktop shortcut if you leave it checked, and starts Lance with Windows.
- It is shown in English or Portuguese, following the Windows display language, and has buttons to switch. If you switch it to Português on a new install, Lance itself also starts in Portuguese.
- Running it over an existing copy updates that copy and keeps settings, clips and hotkeys.
- The files are not code-signed, so Windows SmartScreen may warn before the first run.

**Portable version** (no install): download `Lance-<version>-portable.zip`, put the `Lance` folder anywhere (for example `C:\Apps\Lance`) and open `Lance.exe`. It also updates itself, in its own folder.

## First run

1. At the end of the installation Lance opens and starts the engine, which lives in the tray icon (next to the clock).
2. In **Settings > Video**, check the monitor. The default is the Windows primary monitor; pick your game's monitor if it is another one. Lance records only the chosen monitor.
3. In **Settings > Audio and tracks**, check the tracks (see [below](#audio-on-separate-tracks)).
4. Start with Windows: the installer turns it on (change it in **Settings > General > Startup**). Lance then starts hidden in the tray.

## Language

The app is in English by default. Choose **Português (Brasil)** in **Settings > General > App language**; the window, the tray menu and Lance's messages switch right away.

Voice commands follow the app language. To speak the other language, change **Settings > Voice > Voice command language**. Copies updated from Lance 0.1.x keep Portuguese voice commands.

## Closing the window

The first time you close the window, Lance asks whether to **Minimize to tray** (hotkeys, voice and the buffer keep working) or **Quit completely**, and can remember the answer (**Don't ask again**). Change it later in **Settings > General > When you close the window**: Ask, Minimize to tray or Quit Lance. If a recording is running, quitting stops and saves it.

To stop everything at any time: right-click the tray icon > **Exit**. Lance waits for pending clips to finish saving.

## Updates

Lance updates itself from its GitHub releases page ([github.com/epitaphwastakenn/Lance/releases](https://github.com/epitaphwastakenn/Lance/releases)):

- It checks a few times a day and downloads a new version in the background. The download is checked against the SHA-256 published with the release.
- The update installs the next time Lance starts in the background (for example when you sign in to Windows), before recording begins, or right away when you click **Update now** (the update notice in the window, **What's new**, or **Update to x.y.z** in the tray menu).
- It never installs while you are recording, saving a clip or testing voice.
- Settings, clips, recordings and hotkeys are kept. Portable copies are updated in place.
- **Settings > General > Updates**: turn **Check for new versions** or **Automatic updates** off, **Check for updates** now, **Skip this version**, or open the **Release page**. With automatic updates off, Lance only tells you a new version exists; **Update now** still installs it.
- **What's new** (bottom of the sidebar) shows what changed in each version. It opens by itself once after an update.

Lance 0.1.x has no updater: install 1.0.0 once by hand with `Lance-Setup.exe`.

How it works in detail: [UPDATES.md](UPDATES.md).

## Default hotkeys

| Hotkey | Action |
|---|---|
| `Alt+F10` | Clip the last 2 minutes |
| `Alt+F11` | Clip the last 30 seconds |
| `Alt+F9` | Start/stop a recording |

You can add more hotkeys (with other lengths), toggle voice and pause/resume the buffer, all in **Settings > Shortcuts**. Lance warns you if another program already uses the combination.

## Voice commands

Voice is on by default. Every command starts with the wake word, **"Jarvis"**. The language follows the app language; change it in **Settings > Voice** (English or Português).

### English

- "Jarvis, clip the last 2 minutes"
- "Jarvis, save the last 30 seconds"
- "Jarvis, clip that" (uses the default length, 60 s)
- "Jarvis, clip a minute and a half"
- "Jarvis, grab the previous ten seconds"
- "Jarvis, start recording" / "Jarvis, stop recording"

Verbs: clip, save, capture, grab, record; start/begin recording; stop/end/finish recording. "Jarvis, record that" saves a clip; to start a recording, say "start recording". Lengths can be "the last / past / previous N seconds/minutes/hours", "N minutes ago", "half a minute" or "two minutes and thirty seconds", with numbers up to 199.

### Portuguese

- "Jarvis, clipa os últimos 2 minutos"
- "Jarvis, grava os últimos trinta segundos"
- "Jarvis, salva os últimos 30 segundos"
- "Jarvis, clipa isso" (uses the default length, 60 s)
- "Jarvis, um minuto e meio"
- "Jarvis, começa a gravar" / "Jarvis, para a gravação"

Verbs: clipa, clipe, grava, salva, corta; começa/inicia a gravar; para/encerra/termina a gravação. In Portuguese Lance also accepts "jarbas", which is how the model often hears "Jarvis".

### Settings > Voice

- **Recognition test**: shows what Lance understood, without saving any clip.
- **Calibrate**: you say the wake word a few times and Lance learns how the model hears your voice. Calibration is kept per language.
- **Wake word**: add others, including two-word phrases such as "hey jarvis". Calibrate each new one.
- **Recognition strictness**: if Lance clips when you did not ask, calibrate the word first; if it keeps happening, move the slider toward strict (it is the `sensitivity` value in the `voice` section of `%APPDATA%\Lance\config.json`, default 0.6). Moving it toward lenient makes Lance hear you more easily but adds false clips.
- **Microphone for commands**: if the chosen microphone is unplugged, the Windows default microphone is used.
- **Length when you don't say one** (default 60 s) and **Confirmation sound**.

After each command there is a 3 s pause before the next one. A clip never goes past what the buffer holds (default 10 min).

## Audio on separate tracks

Each clip has a separate audio track for every group you define (up to 8). The default is:

| Track | Content |
|---|---|
| Game and system | Everything that plays on the PC, except apps that have their own track |
| Discord | Discord only |
| Microphone | The default microphone |

To change it: **Settings > Audio and tracks > New track**, and **Add** inside a track. Source types: **Whole system**, **An app**, **Microphone**, **Other apps**. An app that is closed records silence and joins the track by itself when it starts playing sound. The meters show each track's level live so you can test before playing.

## Video defaults

- Automatic capture (Windows Graphics Capture, falling back to Desktop Duplication). Works in exclusive fullscreen and borderless windows.
- 60 fps, native resolution, HEVC, High quality (VBR 50 Mbps, peak 75 Mbps). Also Balanced (35), Maximum (80) and Custom; H.264 and AV1; 30/120/144 fps; 1080p/720p.
- The mouse cursor is not recorded (you can turn it on).

## Clips, editor and export

- Clips: `Videos\Lance` (an `.mkv` file plus a `.lance.json` with the edits). Recordings: `Videos\Lance\Recordings`. Exports: `Videos\Lance\Exports`. Existing installs keep their `Gravacoes` and `Exportados` folders.
- In the **Clips** tab you view, rename, delete (to the Recycle Bin) and open clips in the editor.
- **Editor**: trim start and end, set volume/mute/solo per track, and optionally normalize the mix to −14 LUFS.
- **Export** mixes the tracks into one:

| Preset | Result |
|---|---|
| Share | MP4 H.264, good quality, plays anywhere |
| High quality | MP4 HEVC |
| Discord 10 MB | Fits Discord's limit (lowers the resolution if needed) |
| Original | MKV with all tracks separate, no quality loss |

## Appearance

**Settings > Appearance > Window background**: **Solid**, **Mica** (the default) or **Acrylic** glass on Windows 11. Mica and Acrylic turn solid while the window is not focused; that is how Windows draws them. On Windows 10, and with high contrast on, Lance uses the solid background.

## Performance

Any recorder that captures the screen through Windows (Lance, OBS and others) takes the game out of direct presentation mode, and that costs FPS. The encoder itself costs almost nothing.

- Measured during development: Lance at 60 fps cost 3% to 25% of average FPS, depending on the game and the run, and hurts the drops (1% low) more. An OBS-style recorder (Desktop Duplication) cost 17% to 44%.
- To lower the cost: record at 30 fps (much lighter, especially on the drops), keep the cursor off and record at native resolution.
- Recording a monitor other than the game's costs only 2% to 4%.

## Anti-cheat

Lance injects nothing into games, installs no keyboard or mouse hooks (hotkeys use `RegisterHotKey`, the usual mechanism for global hotkeys) and reads no other process's memory. The only thing it opens in other programs is the minimal Windows permission to read the name and CPU time of apps that are playing sound (the same one the Windows volume mixer uses), to build the audio tracks, and the path of its own programs, to handle updates. This was audited in the code and the executables, but nobody can promise what an anti-cheat will decide in the future.

## Tray

Open Lance, Clip now (2 min), Start/Stop recording, Voice: on/off, Pause/Resume buffer, Update to x.y.z (when one is available), Exit. Hover over the icon to see the state.

## Where things are

| What | Where |
|---|---|
| Program folder | `%LOCALAPPDATA%\Programs\Lance`, or the portable folder: the programs, FFmpeg, Vosk, the voice models (`models\vosk-en` and `models\vosk-pt`), the changelog and licenses |
| Settings | `%APPDATA%\Lance\config.json` (if it gets corrupted there is a `.bak`) |
| Local data | `%LOCALAPPDATA%\Lance`: buffer (holds what was on screen and on the microphone), logs, thumbnails, cache and downloaded updates (`updates` folder) |
| Logs | `%LOCALAPPDATA%\Lance\logs` (`core.log` and `ui.log`), or **Settings > General > Open logs** |

## Common problems

- **The window does not open:** install the .NET Desktop Runtime 10 x64.
- **"Monitor X disconnected":** Lance does not switch monitors by itself. Reconnect it or pick another one in **Settings > Video**.
- **No NVENC:** update the NVIDIA driver.
- **A hotkey does nothing:** another program took the combination; change it in **Settings > Shortcuts**.
- **Choosing a new hotkey triggers an action:** when the combination is one Lance itself already uses, the action may fire instead of being recorded. Use another combination or turn the old hotkey off first.
- **"Voice model not found":** the `models` folder was deleted; run `Lance-Setup.exe` again (portable: copy the Lance folder again).
- **Voice clips by itself:** calibrate the word in **Settings > Voice** and, if needed, raise **Recognition strictness** (see [Voice commands](#voice-commands)).
- **An update keeps failing:** **Settings > General > Updates** shows the error and **Try again**; or download `Lance-Setup.exe` from the releases page and run it.
- **Windows warns about the file:** the binaries are not code-signed. Download them only from the project's Releases page.

## How to remove

**Installed copy:** Windows Settings > Apps > Installed apps > Lance > Uninstall (or Control Panel > Programs). The uninstaller closes Lance, removes the shortcuts and the start-with-Windows entry, and deletes the program, buffer, logs, cache and downloaded updates. Settings and clips are deleted only if you check them (clips do not go to the Recycle Bin).

**Portable version:** tray > Exit, double-click `Uninstall.cmd` (removes start with Windows and deletes buffer, logs and cache; asks before deleting settings and clips), then delete the Lance folder.

## Licenses

The `licenses` folder has the licenses of every component (FFmpeg LGPL, Vosk and the voice models, NVIDIA Video Codec SDK headers, WPF-UI, NAudio) and where to get the FFmpeg source code. See also [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md).
