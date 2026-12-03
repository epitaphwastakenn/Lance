# Lance

**A lightweight game clip recorder for Windows: NVENC encoding, separate audio tracks, voice commands in English or Portuguese, and automatic updates.**

[Português (Brasil)](README.pt-BR.md)

[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)
[![Platform: Windows 10/11 x64](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-0078D6)](#requirements)
[![GPU: NVIDIA NVENC](https://img.shields.io/badge/GPU-NVIDIA%20NVENC-76B900)](#requirements)
[![Rust 2024](https://img.shields.io/badge/Rust-2024%20edition-orange)](#building-from-source)
[![.NET 10 WPF](https://img.shields.io/badge/.NET%2010-WPF-512BD4)](#building-from-source)

---

## Contents

- [What it is](#what-it-is)
- [Features](#features)
- [Requirements](#requirements)
- [Install](#install)
- [Updates](#updates)
- [First use](#first-use)
- [Default hotkeys](#default-hotkeys)
- [Voice commands](#voice-commands)
- [Multi-track audio](#multi-track-audio)
- [Export](#export)
- [Performance](#performance)
- [Anti-cheat](#anti-cheat)
- [Architecture](#architecture)
- [Building from source](#building-from-source)
- [Releasing](#releasing)
- [Repository layout](#repository-layout)
- [Known limitations](#known-limitations)
- [Contributing](#contributing)
- [License](#license)

## What it is

Lance records clips and recordings of your screen with the video encoder on your NVIDIA graphics card (NVENC). It always keeps the last few minutes of gameplay in a replay buffer and saves a clip when you press a hotkey, click the tray icon or say, for example, "Jarvis, clip the last 2 minutes". It does not stream.

The project has three priorities, in this order:

1. **The smallest possible cost to game FPS.** Captured frames go straight from the GPU to the encoder: no copy to the CPU, no preview, no compositing.
2. **Correct, in-sync output:** video plus several audio tracks on the same clock.
3. **A simple, native-looking Windows interface**, in English (the default) or Brazilian Portuguese.

## Features

- **Replay buffer** that is always on (default: 10 minutes, on disk), plus **manual recording** that runs at the same time as the buffer.
- **NVENC encoder** with H.264, HEVC (default) and AV1, at 30/60/120/144 fps, native resolution, 1080p or 720p.
- **Capture** through Windows Graphics Capture or DXGI Desktop Duplication. In Automatic mode Lance uses WGC and falls back to Desktop Duplication when needed. Works in exclusive fullscreen and in borderless windows.
- **Multi-track audio** (up to 8 tracks): the whole system, a microphone, one specific app (Discord, for example) or "other apps". Each track is saved separately in the MKV.
- **Voice commands in English or Portuguese**, recognized locally with Vosk, with a configurable wake word that you can calibrate to your voice.
- **Global hotkeys** and a **tray menu** to clip, record, turn voice on or off and pause the buffer.
- **Clip library** with thumbnails, rename, delete (to the Recycle Bin) and open in the editor.
- **Editor** with preview, a waveform per track, start and end trim, a mixer (volume in dB, mute, solo, live meters, LUFS and true peak per track and for the mix) and "Normalize mix to −14 LUFS".
- **Export** with ready-made presets, including one that fits Discord's 10 MB limit.
- **Automatic updates** from this repository's GitHub releases. Downloads are checked against the published SHA-256, and settings, clips and hotkeys are kept.
- **English interface by default**, with Português (Brasil) available in Settings. The window, the tray menu and Lance's messages switch right away.
- **What's new** window that shows what changed in each version.
- **Mica or Acrylic glass** window background on Windows 11 (Mica by default), or a solid background.
- **Close prompt**: closing the window asks whether to keep Lance running in the tray or quit, and can remember the answer.
- **Installer** (`Lance-Setup.exe`) that installs for the current user without administrator rights, and a **portable** zip.
- **Custom Matroska muxer** written in Rust: the file stays playable even if writing is interrupted.
- Short confirmation sounds (clip saved, recording on/off, voice heard, error).

## Requirements

| Item | Details |
|---|---|
| System | Windows 10 or 11, x64. Development and testing were done on Windows 11. |
| Graphics card | NVIDIA with NVENC and a [recent driver](https://www.nvidia.com/Download/index.aspx). H.264 works on any card with NVENC; HEVC needs a GTX 10xx or newer; AV1 needs an RTX 40xx or newer. Support is checked when the encoder opens. |
| .NET | [.NET Desktop Runtime 10 (x64)](https://dotnet.microsoft.com/download/dotnet/10.0) for the window (`Lance.exe`). The engine (`lance-core.exe`) does not need .NET. The installer checks for the runtime and links to Microsoft's download page if it is missing. |
| Visual C++ | The Visual C++ Redistributable is not needed. |
| Windows N editions | Install the Media Feature Pack, which provides the AAC encoder. |
| Disk | The default buffer (10 min at 50 Mbps) takes up to about 3.75 GB in `%LOCALAPPDATA%\Lance\buffer`. |
| Permissions | No administrator rights needed. |
| Glass background | Mica and Acrylic need Windows 11. On Windows 10 Lance uses a solid background. |

## Install

Download from the [Releases](https://github.com/epitaphwastakenn/Lance/releases) page. Each release has:

| File | What it is |
|---|---|
| `Lance-Setup.exe` | Installer. Recommended. |
| `Lance-<version>-portable.zip` | Portable copy: a `Lance` folder you can put anywhere. |
| `SHA256SUMS.txt` | SHA-256 of the two files above. |

Both include FFmpeg, Vosk, the English and Portuguese voice models and the license texts of every component.

### Installer

1. Run `Lance-Setup.exe`. It does not ask for administrator rights. It installs to `%LOCALAPPDATA%\Programs\Lance` (you can pick another folder), adds a Start menu shortcut and, if you leave it checked, a desktop shortcut, and starts Lance with Windows.
2. At the end, Lance opens.

The installer is shown in English or Portuguese, following the Windows display language, and has buttons to switch. If you switch it to Português on a new install, Lance itself also starts in Portuguese; otherwise Lance starts in English and the language can be changed in Settings.

Running a newer `Lance-Setup.exe` over an existing copy updates it in place and keeps settings, clips and hotkeys. To uninstall, use Windows Settings > Apps > Installed apps > Lance (the program folder has `Uninstall Lance.exe`). Settings and clips are deleted only if you tick those boxes.

The binaries are not code-signed, so Windows SmartScreen may warn before the first run. See [Security model](docs/UPDATES.md#security-model) for what is verified instead.

### Portable

Extract the zip and put the `Lance` folder anywhere (for example `C:\Apps\Lance`), then open `Lance.exe`. To remove it: tray > Exit, double-click `Uninstall.cmd` in the folder (it removes start with Windows and deletes the buffer, logs and cache, and asks before deleting settings and clips), then delete the folder.

## Updates

Lance 1.0.0 and later update themselves from this repository's [GitHub releases](https://github.com/epitaphwastakenn/Lance/releases):

- About a minute after it starts (unless it checked in the last 30 minutes), and then about every 6 hours, Lance asks GitHub for the latest release. Drafts and prereleases are ignored, and only versions newer than the one you have are offered.
- A new version downloads in the background, at up to 4 MB/s, and is checked against the SHA-256 in the release's `SHA256SUMS.txt`. A file that does not match is deleted.
- The update installs the next time Lance starts in the background (for example when you sign in to Windows), before capture begins. You can also install it right away with **Update now** in the update notice in the window, in **What's new**, or in the tray menu (**Update to x.y.z**).
- It never installs while you are recording, saving a clip or testing voice.
- Settings, clips, recordings and hotkeys are kept. Portable copies are updated in their own folder.
- Settings > General > Updates: turn checking or automatic updates off, check now, skip a version, or open the release page. With automatic updates off, Lance only tells you a new version exists; **Update now** still downloads and installs it.

Lance 0.1.x has no updater: install 1.0.0 once by hand with `Lance-Setup.exe`. It updates that copy in place.

Details, the release procedure and the security model are in [`docs/UPDATES.md`](docs/UPDATES.md).

## First use

1. Open Lance. The window opens and starts the engine, which lives in the tray icon next to the clock.
2. In **Settings > Video**, check the monitor. The default is the Windows primary monitor; pick your game's monitor if it is another one. Lance records only the chosen monitor.
3. In **Settings > Audio and tracks**, check the tracks.
4. To use Portuguese, choose **Português (Brasil)** in **Settings > General > App language**. Voice commands follow the app language unless you pick another one in **Settings > Voice**.
5. Start with Windows is in **Settings > General > Startup**. Lance then starts hidden in the tray.

The first time you close the window, Lance asks whether to **Minimize to tray** (hotkeys, voice and the buffer keep working) or **Quit completely**, and can remember the answer. Change it later in **Settings > General > When you close the window**. To stop everything at any time, right-click the tray icon and choose **Exit**. When exiting, Lance waits for pending clips to finish saving.

A full user guide is in [`docs/GUIDE.md`](docs/GUIDE.md) (Portuguese: [`docs/GUIA.md`](docs/GUIA.md)).

### Where files go

| What | Where |
|---|---|
| Clips | `Videos\Lance\Lance_YYYY-MM-DD_HH-mm-ss.mkv`, plus a `.lance.json` with the trim and the mix |
| Recordings | `Videos\Lance\Recordings` (or `Videos\Lance\Gravacoes`, if that folder already exists) |
| Exports | `Videos\Lance\Exports` (or `Videos\Lance\Exportados`, if that folder already exists) |
| Settings | `%APPDATA%\Lance\config.json` (there is a `.bak` if the file gets corrupted) |
| Buffer | `%LOCALAPPDATA%\Lance\buffer` |
| Downloaded updates | `%LOCALAPPDATA%\Lance\updates` |
| Logs | `%LOCALAPPDATA%\Lance\logs\core.log` and `ui.log` (**Settings > General > Open logs**) |

The buffer holds what was on screen and on the microphone in the last few minutes. Treat that folder as sensitive data.

### Video defaults

| Setting | Default |
|---|---|
| Codec | HEVC |
| Frame rate | 60 fps |
| Resolution | native |
| Quality | High: VBR, 50 Mbps average and 75 Mbps peak (also Balanced 35, Maximum 80 and Custom) |
| Keyframe interval | 1 s |
| Cursor in the video | off |
| Capture method | Automatic |
| Buffer | on, 10 min, on disk |
| Audio | 48 kHz, AAC 192 kbps |

## Default hotkeys

| Hotkey | Action |
|---|---|
| `Alt+F10` | Clip the last 2 minutes |
| `Alt+F11` | Clip the last 30 seconds |
| `Alt+F9` | Start or stop a recording |

In **Settings > Shortcuts** you can add more (with other lengths), toggle voice and pause or resume the buffer. Lance warns you if another program already uses the combination.

The tray menu has: Open Lance, Clip now (2 min), Start/Stop recording, Voice: on/off, Pause/Resume buffer, Update to x.y.z (when a new version is available) and Exit.

## Voice commands

Voice is on by default. A command is accepted only when the phrase **starts with the wake word**, which is **"Jarvis"** by default. The command language follows the app language; to speak the other language, change **Settings > Voice > Voice command language**. Copies updated from 0.1.x keep Portuguese voice commands.

### English

| You say | What happens |
|---|---|
| "Jarvis, clip the last 2 minutes" | 2 min clip |
| "Jarvis, save the last 30 seconds" | 30 s clip |
| "Jarvis, clip that" | Clip with the default length (60 s) |
| "Jarvis, clip a minute and a half" | 90 s clip |
| "Jarvis, grab the previous ten seconds" | 10 s clip |
| "Jarvis, clip from three minutes ago" | 3 min clip |
| "Jarvis, start recording" | Starts a recording |
| "Jarvis, stop recording" | Stops the recording |

- **Clip verbs:** clip, save, capture, grab, record. "Jarvis, record that" saves a clip; to start a recording, say "start recording".
- **Lengths:** "the last / past / previous N seconds/minutes/hours", "N minutes ago", "a minute and a half", "half a minute", "two minutes and thirty seconds". Numbers go up to 199 ("one hundred and ninety-nine"). Saying only a length ("Jarvis, the last two minutes") also clips, as long as it is at least 5 seconds.
- **Recording:** start / begin recording; stop / end / finish recording.

### Portuguese

| You say | What happens |
|---|---|
| "Jarvis, clipe os últimos 2 minutos" | 2 min clip |
| "Jarvis, grava os últimos trinta segundos" | 30 s clip |
| "Jarvis, salva os últimos 30 segundos" | 30 s clip |
| "Jarvis, clipe isso" | Clip with the default length (60 s) |
| "Jarvis, um minuto e meio" | 90 s clip |
| "Jarvis, corta de três minutos atrás" | 3 min clip |
| "Jarvis, começa a gravar" | Starts a recording |
| "Jarvis, para a gravação" | Stops the recording |

- **Clip verbs:** clipe, clip, grava, salva, corta. "Clipa" also works, because the model hears it as "clipe". The Portuguese model often hears "Jarvis" as "jarbas", so that alias is included.
- **Lengths:** "últimos N minutos/segundos", "(isso) até N minutos atrás", "N segundos", "um minuto e meio", "dois minutos e trinta segundos". Numbers go up to 199 (cento e noventa e nove).
- **Recording:** começa / começar / inicia a gravar; para / parar / encerra / termina a gravação.

### In both languages

- Units are seconds, minutes and hours. A clip never goes past what the buffer holds (default 10 min).
- After each command there is a cooldown (default 3 s). Words outside the vocabulary are ignored.
- **Settings > Voice** has a **Recognition test** (shows what was understood without saving a clip), **Calibrate** for the wake word (kept per language), a **Recognition strictness** slider, the microphone, the default length and other wake words, including two-word ones such as "hey jarvis". If the chosen microphone is unplugged, Lance uses the Windows default microphone.

Recognition runs on your PC with Vosk (models `vosk-model-small-en-us-0.15` and `vosk-model-small-pt-0.3`). A voice activity detector (WebRTC VAD) keeps Vosk idle while nobody is speaking; the design target is under 0.5% CPU in that state.

## Multi-track audio

Each clip has a separate audio track for every group you set up, up to 8. The default is:

| Track | Content |
|---|---|
| Game and system | Everything that plays on the PC, except apps that have their own track |
| Discord | Discord only |
| Microphone | The default microphone |

Source types:

- **Whole system**: loopback of the audio output.
- **Microphone**.
- **An app**: the sound of one `.exe` and its child processes. If the app is closed, the track records silence, and the app joins by itself when it starts playing.
- **Other apps**: every process with an audio session that has no track of its own.

Each source has its own gain, and the meters show each track's level live so you can test before playing. Audio is captured at 48 kHz stereo on the same clock as the video and encoded as AAC-LC 192 kbps by Media Foundation.

## Export

The editor exports the trimmed range with the mix you set:

| Preset | Format | Details |
|---|---|---|
| Share | MP4 H.264 (NVENC) | One mixed AAC track, `faststart` |
| High quality | MP4 HEVC | One mixed AAC track |
| Discord 10 MB | MP4 | Aims at about 9.4 MB, 128 kbps audio, lowers the resolution if needed |
| Original | MKV | Copy of the trimmed range without re-encoding, every track kept separate |

## Performance

Any program that captures the screen through the Windows APIs (Lance, OBS and others) takes the game out of direct presentation (*independent flip*) and routes its frames through the Windows compositor. That is where most of the FPS cost comes from. The NVENC encoder itself costs almost nothing.

Measured during development, in real games:

- Lance at 60 fps cost **3% to 25% of average FPS**, depending on the game and the run, and hurt the drops (1% low) more.
- An OBS-style recorder (Desktop Duplication) cost **17% to 44%** under the same conditions.
- Recording a monitor other than the game's cost only **2% to 4%**.

To lower the cost: record at 30 fps, keep the cursor off and record at native resolution.

## Anti-cheat

Lance was written not to touch game processes. What the code does and does not do:

**Does:**

- Captures the screen with Windows Graphics Capture or DXGI Desktop Duplication, the official Windows capture APIs.
- To build the audio tracks, lists processes (`CreateToolhelp32Snapshot`) and opens the ones with an audio session only with `PROCESS_QUERY_LIMITED_INFORMATION`, to read the executable name and CPU time.
- Captures an app's sound with Windows *process loopback* (`ActivateAudioInterfaceAsync`), which delivers that process's audio without opening its memory.
- Registers hotkeys with `RegisterHotKey`, on a message-only window.
- For updates, lists processes (`EnumProcesses`) and opens them with `PROCESS_QUERY_LIMITED_INFORMATION` only to read the image path, to find its own `Lance.exe` and installer. The only network traffic is HTTPS to GitHub (`api.github.com`, `github.com` and `*.githubusercontent.com`), and none of it happens with **Check for new versions** turned off.

**Does not:** inject DLLs or code, read or write other processes' memory (`ReadProcessMemory`, `WriteProcessMemory`, `VirtualAllocEx` and `CreateRemoteThread` do not appear in the code), install keyboard, mouse or window hooks (`SetWindowsHookEx`, `SetWinEventHook`), or read the keyboard with `GetAsyncKeyState` or raw input. The shipped engine does not use `SendInput`.

The code and the executables were audited with this goal, but **there is no guarantee** about what an anti-cheat will decide in the future. Use it at your own risk.

## Architecture

Lance is two processes that talk over a named pipe, plus an installer that also applies updates:

```mermaid
flowchart LR
    UI["Lance.exe<br/>WPF .NET 10"] <-->|"line-delimited JSON<br/>\\.\pipe\lance-core"| CORE["lance-core.exe<br/>Rust"]
    UI --> FF["ffmpeg.exe / ffprobe.exe<br/>preview, waveform, export"]
    subgraph CORE_PIPE["inside lance-core"]
        CAP["Capture<br/>WGC / DXGI (D3D11)"] -->|"NV12 texture on the GPU"| ENC["NVENC<br/>H.264 / HEVC / AV1"]
        AUD["Audio<br/>WASAPI loopback, apps, mic"] --> AAC["AAC<br/>Media Foundation"]
        ENC --> BUF["Replay buffer<br/>chunks on disk or in RAM"]
        AAC --> BUF
        BUF --> MKV["Clip / recording<br/>MKV muxer"]
        VOICE["Voice<br/>VAD + Vosk"] -->|"command"| BUF
        UPD["Updater<br/>WinHTTP + SHA-256"]
    end
    CORE --- CORE_PIPE
    UPD -->|"HTTPS: latest release,<br/>SHA256SUMS.txt, Lance-Setup.exe"| GH["GitHub Releases"]
    UPD -->|"starts with /UPDATE,<br/>then the core exits"| SETUP["Lance-Setup.exe<br/>.NET Framework 4.8"]
    SETUP -->|"replaces the program folder,<br/>starts the core again"| CORE
```

| Process | Role |
|---|---|
| `lance-core.exe` | Rust engine, no console, single instance. Tray, hotkeys, capture, encoder, audio, buffer, clips, recording, voice, updater and IPC server. |
| `Lance.exe` | WPF interface (.NET 10, WPF-UI, NAudio): settings, library, editor, export and What's new. Starts the engine if it is not running. |
| `ffmpeg.exe` / `ffprobe.exe` | FFmpeg 8.1 LGPL, used only by the interface. It does not run while you only play. |
| `Lance-Setup.exe` | Installer (.NET Framework 4.8, which ships with Windows): install, update in place and uninstall. In the program folder it is copied as `Uninstall Lance.exe`. |

| Crate | Role |
|---|---|
| `lance-ipc` | Shared types: config schema, IPC protocol, update state and clip metadata (camelCase JSON). The contract between engine and interface. |
| `lance-mkv` | Pure Rust Matroska muxer (SeekHead, Cues, hvcC/avcC/av1C); interleaves tracks by pts. |
| `lance-nvenc` | NVENC encoder that loads the driver's `nvEncodeAPI64.dll` at run time. Pre-generated bindings in `src/sys.rs`. |
| `lance-capture` | D3D11 device, WGC and Desktop Duplication, BGRA to NV12 conversion on the GPU (BT.709) and constant frame pacing. |
| `lance-audio` | WASAPI loopback, per-process loopback, microphone, mixer for N tracks, AAC and meters. |
| `lance-voice` | 16 kHz microphone, VAD, Vosk, grammar and parsing of commands in English and Portuguese, calibration. |
| `lance-core` | The `lance-core` binary: orchestration, buffer, clips, recording, hotkeys, tray, sounds, IPC, config, the English/Portuguese message catalog, the updater and logs. |
| `tools/lance-bench` | Uncapped D3D11 benchmark used to measure capture cost. Not shipped. |

The IPC protocol is in [`docs/IPC.md`](docs/IPC.md). The pipe accepts connections only from the current user (and SYSTEM). More design details are in [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) and [`docs/MODULES.md`](docs/MODULES.md); the update system is in [`docs/UPDATES.md`](docs/UPDATES.md).

## Building from source

### Tools

- [Rust](https://rustup.rs) stable, 1.88 or newer (2024 edition), target `x86_64-pc-windows-msvc`.
- Visual Studio Build Tools with the C++ workload (MSVC linker).
- [.NET 10 SDK](https://dotnet.microsoft.com/download/dotnet/10.0). It also builds the installer, which targets .NET Framework 4.8.
- PowerShell and git.

### Steps

```powershell
git clone https://github.com/epitaphwastakenn/Lance.git
cd Lance

# 1. Downloads FFmpeg, Vosk and the two voice models into third_party\
powershell -ExecutionPolicy Bypass -File tools\fetch-deps.ps1

# 2. Engine
cargo build --release --locked -p lance-core --bin lance-core

# 3. Interface (development build)
dotnet build ui\Lance\Lance.csproj -c Release
```

`fetch-deps.ps1` tries the repository's `deps-1` mirror release first and then the original download sites, and always checks each zip against the SHA-256 pinned in the script. `-noMirror` skips the mirror.

A release engine looks for voice only next to its executable. To test voice without building the package, copy `third_party\vosk` to `target\release\vosk`, `third_party\vosk-model` to `target\release\models\vosk-pt` and `third_party\vosk-model-en` to `target\release\models\vosk-en` (or run `tools\package.ps1` and use the packaged `Lance.exe`). For the same reason, the tray's "Open Lance" item does not find the development interface from a release engine.

A plain `dotnet build` makes a development build (`LanceDevPaths=true`): it includes the interface's test files and stores paths to your clone in the executable, to find the engine and FFmpeg. For a clean interface build, use:

```powershell
dotnet publish ui\Lance\Lance.csproj -c Release -r win-x64 --self-contained false -p:PublishSingleFile=true -p:LanceDevPaths=false -p:DebugType=none -p:GenerateDocumentationFile=false -o <folder>
```

Debug builds and copies without an uninstaller or `Uninstall.cmd` next to `lance-core.exe` are treated as development builds: they check for updates but never install them.

### Package and installer

```powershell
powershell -ExecutionPolicy Bypass -File tools\package.ps1 -installer
```

The script builds the engine (static CRT, local paths removed with `--remap-path-prefix`) and the interface, and assembles `dist\Lance` with `lance-core.exe`, `Lance.exe`, FFmpeg, Vosk, both voice models, the licenses, `CHANGELOG.md` and the files in `docs\dist\`. With `-installer` it also builds `dist\Lance-Setup.exe` next to the folder (`tools\build-installer.ps1` does only that step). It fails if any executable contains the path of the repository or of your user profile, and if the FFmpeg in `third_party\ffmpeg` is not exactly the build described in `third_party\licenses\ffmpeg\build.json`.

Other parameters: `-output <folder named Lance>`, `-targetDir <cargo build folder>` (default: `CARGO_TARGET_DIR` or `%TEMP%\lance-target`), `-skipBuild` and `-force`. Without `-force`, `package.ps1` and `build-installer.ps1` refuse to write into `dist\` while a Lance is running from there.

If your clone is in a very long folder, set `CARGO_TARGET_DIR` to a short path (for example `C:\lt`) to stay under the Windows path limit.

### Tests

```powershell
cargo test --workspace --release
```

Many tests need an NVIDIA card, a monitor and an audio device, and the `lance-mkv` validation tests need `ffmpeg`/`ffprobe`. The encoder tests (`lance-nvenc`) can fail in parallel because of the NVENC session limit; run them with `-- --test-threads=1`. Some capture tests assume a multi-monitor setup, and `lance-core/tests/running.rs` must not run while a real Lance is open.

`tools\test-update.ps1` runs the update flow end to end against a fake release server on `127.0.0.1`, with a test data folder, a test pipe and test registry names (see [`docs/UPDATES.md`](docs/UPDATES.md#testing-updates)).

## Releasing

Releases are built and published by the `release` GitHub Actions workflow when a `v<x.y.z>` tag is pushed:

1. Describe the changes under `## [Unreleased]` in [`CHANGELOG.md`](CHANGELOG.md).
2. Run `tools\set-version.ps1 <x.y.z>`, review, commit and push.
3. Push the tag `v<x.y.z>`. The workflow checks the versions, runs the tests, builds the package and publishes `Lance-Setup.exe`, `Lance-<x.y.z>-portable.zip` and `SHA256SUMS.txt`. Installed copies pick the release up at their next update check.

The full procedure, the `deps-1` dependency mirror and how to pull a bad release are in [`docs/UPDATES.md`](docs/UPDATES.md).

## Repository layout

```
Cargo.toml, Cargo.lock       Rust workspace (the version in [workspace.package] is the version of Lance)
CHANGELOG.md                 changes per version; shown in What's new and used for the release notes
crates/                      lance-ipc, lance-mkv, lance-nvenc, lance-capture, lance-audio, lance-voice, lance-core
ui/Lance/                    WPF interface (.NET 10)
installer/LanceSetup/        installer, updater target and uninstaller (Lance-Setup.exe)
.github/workflows/           release.yml: builds and publishes a release when a v<x.y.z> tag is pushed
tools/fetch-deps.ps1         downloads FFmpeg, Vosk and the voice models (mirror first, SHA-256 checked)
tools/package.ps1            assembles the portable package (and the installer with -installer)
tools/build-installer.ps1    builds Lance-Setup.exe from a package folder
tools/set-version.ps1        sets the version and dates the CHANGELOG section
tools/release-notes.ps1      checks versions and writes the release notes from CHANGELOG.md
tools/release-assets.ps1     creates the setup, the portable zip and SHA256SUMS.txt for upload
tools/test-update.ps1        end-to-end update test against a local fake release
tools/lance-bench/           FPS impact benchmark
docs/                        architecture, IPC protocol, modules, updates, user guide (GUIDE.md, GUIA.md)
docs/dist/                   README.txt, LEIA-ME.txt and the portable uninstaller shipped in the package
third_party/licenses/        license texts of FFmpeg, Vosk, the voice models and runtimes
third_party/nvenc/           NVIDIA nvEncodeAPI.h header (MIT license)
```

`third_party/ffmpeg`, `third_party/vosk`, `third_party/vosk-model`, `third_party/vosk-model-en` and `dist/` are not in the repository: the scripts download or generate them.

## Known limitations

- **Windows and NVIDIA only.** Without NVENC there is no recording; update the driver.
- Records **one monitor at a time**. If the chosen monitor is disconnected, Lance warns you ("Monitor X disconnected") and does not switch by itself.
- The **cursor** is left out of the video by default. With Desktop Duplication it is not drawn even if you turn the option on.
- **App** and **Other apps** tracks (process loopback) have a timing offset of 12 to 22 ms that changes each time the capture opens.
- When choosing a new hotkey that Lance itself already uses, the existing action may fire instead of being recorded. Use another combination or turn the old hotkey off first.
- **Unsigned binaries.** Windows SmartScreen may warn before the first run.
- **No automatic rollback** if a new version installs but then fails to start. Install the previous `Lance-Setup.exe` from the Releases page by hand. A failed installation itself is rolled back by the installer.
- Updates need GitHub to be reachable. Lance 0.1.x needs one manual install of 1.0.0.
- The bundled FFmpeg is large; a smaller LGPL build with only what Lance needs has not been made yet.
- `tools/fetch-deps.ps1` downloads fixed versions of FFmpeg, Vosk and the voice models and checks the SHA-256 of each zip. When updating a dependency, update its URL and hash in the script (and `third_party/licenses/ffmpeg/build.json` for FFmpeg), then let the release workflow add the new file to the `deps-1` mirror.

## Contributing

Issues and pull requests are welcome. Before sending code:

- Read [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md). The project style applies to Rust and C#: camelCase names (PascalCase for types), short calls on one line and no comments in the code.
- Do not run `rustfmt`, `cargo fmt` or `dotnet format`: they undo this style.
- Changes to the protocol between engine and interface go through `crates/lance-ipc`, `ui/Lance/Models/Contract.cs` and [`docs/IPC.md`](docs/IPC.md).
- User-facing text goes in both languages: `ui/Lance/Strings/en.xaml` and `pt-BR.xaml` for the interface, the catalog in `crates/lance-core/src/i18n.rs` for engine messages, and both strings files of the installer.
- Add your change under `## [Unreleased]` in `CHANGELOG.md`.
- Say which graphics card and Windows version you tested on.

## License

Lance's code is released under the [MIT License](LICENSE).

Third-party components have their own licenses, listed in [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md). The FFmpeg shipped with Lance is an **LGPL-3.0** build that runs as a separate process; the corresponding source code is described in [`third_party/licenses/README.md`](third_party/licenses/README.md). Vosk and the voice models are Apache-2.0, and NVIDIA's NVENC header is MIT.
