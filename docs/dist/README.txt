Português: LEIA-ME.txt

Lance — quick guide
===================

Lance records clips and recordings of your screen with the NVIDIA GPU encoder (NVENC). It keeps the last few minutes all the time (the replay buffer) and saves a clip when you press a hotkey, click the tray icon or say "Jarvis, clip that".

Requirements
------------
- Windows 10/11 x64 and an NVIDIA GPU with a recent driver (HEVC: GTX 10xx or newer; AV1: RTX 40xx or newer).
- .NET Desktop Runtime 10 (x64) for the app window (Lance.exe). The installer checks for it and, if it is missing, shows a button to Microsoft's download page ("Download .NET 10.0 Desktop Runtime x64"). The engine (lance-core.exe) works without it.
- No Visual C++ Redistributable needed.
- Windows N editions: install the Media Feature Pack (it provides the AAC audio encoder).
- Disk space: the default buffer (10 min at 50 Mbps) takes up to about 3.75 GB in %LOCALAPPDATA%\Lance\buffer.

First run
---------
1. Run Lance-Setup.exe. It does not ask for administrator rights: it installs to %LOCALAPPDATA%\Programs\Lance (you can pick another folder), adds a Start menu shortcut, a desktop shortcut if you leave it checked, and starts Lance with Windows.
2. At the end Lance opens and starts the engine, which lives in the tray icon (next to the clock).
3. In Settings > Video, check the monitor. The default is the Windows primary monitor; pick your game's monitor if it is another one. Lance records only the chosen monitor.
4. In Settings > Audio and tracks, check the tracks (see below).
5. Start with Windows: the installer turns it on (change it in Settings > General). Lance then starts hidden in the tray.

Language: the app is in English by default. Choose Português (Brasil) in Settings; the window, tray menu and messages switch right away.

Portable version (no install): put the Lance folder anywhere (for example C:\Apps\Lance) and open Lance.exe.

Closing the window: the first time, Lance asks whether to keep running in the tray (hotkeys, voice and the buffer keep working) or to quit everything, and can remember the answer. Change it later in Settings > General. To stop everything at any time: right-click the tray icon > Exit.

Updates
-------
Lance updates itself from its GitHub releases page (github.com/epitaphwastakenn/Lance/releases):
- It checks a few times a day and downloads a new version in the background. The download is checked against the SHA-256 published with the release.
- The update installs the next time Lance starts, before recording begins, or right away when you click "Update now" (tray menu, the update notice in the window, or What's New).
- It never installs while you are recording, saving a clip or testing voice.
- Settings, clips, recordings and hotkeys are kept. Portable copies are updated in place.
- Settings > General > Updates: turn checking or automatic download off, check now, or skip a version.
- What's New (bottom of the sidebar) shows what changed in each version.
Lance 0.1.x has no updater: install 1.0.0 once by hand with Lance-Setup.exe.

Default hotkeys
---------------
- Alt+F10: clip the last 2 minutes.
- Alt+F11: clip the last 30 seconds.
- Alt+F9: start/stop a recording.
- You can add more hotkeys (with other lengths), toggle voice and pause/resume the buffer. All in Settings > Shortcuts. Lance warns you if another program already uses the combination.

Voice commands
--------------
Voice is on by default. The wake word is "Jarvis". The voice language follows the app language; change it in Settings > Voice (English or Português).

Examples (English):
- "Jarvis, clip the last 2 minutes"
- "Jarvis, save the last 30 seconds"
- "Jarvis, clip that" (uses the default length, 60 s)
- "Jarvis, clip a minute and a half"
- "Jarvis, start recording" / "Jarvis, stop recording"

Verbs: clip, save, capture, grab, record; start/begin recording; stop/end/finish recording.

Portuguese examples ("Jarvis, clipa os últimos 2 minutos") are in LEIA-ME.txt.

In Settings > Voice:
- Recognition test: shows what it understood, without saving any clip.
- Calibrate: you say the wake word a few times and Lance learns how the model hears your voice. Calibration is kept per language.
- Wake word: add others, including two-word phrases such as "hey jarvis". Calibrate each new one.
- If it clips when you did not ask, calibrate the word. If it keeps happening, close Lance and raise "sensitivity" (default 0.6, for example to 0.7) in the "voice" section of %APPDATA%\Lance\config.json. Lowering it makes Lance hear you more easily but adds false clips.
- Microphone: if the chosen microphone is unplugged, the Windows default microphone is used.

Audio on separate tracks
------------------------
Each clip has a separate audio track for every group you define (up to 8). The default is:
- "Game and system": everything that plays on the PC, except apps that have their own track.
- "Discord": Discord only.
- "Microphone": the default microphone.

To change it: Settings > Audio and tracks > New track, and Add inside a track. Source types: Whole system, One app, Microphone, Other apps. An app that is closed records silence and joins the track by itself when it starts playing sound. The meters show each track's level live so you can test before playing.

Video (defaults)
----------------
- Automatic capture (Windows Graphics Capture, falling back to Desktop Duplication). Works in exclusive fullscreen and borderless windows.
- 60 fps, native resolution, HEVC, High quality (VBR 50 Mbps, peak 75 Mbps). Also Balanced (35), Maximum (80) and Custom; H.264 and AV1; 30/120/144 fps; 1080p/720p.
- The mouse cursor is not recorded (you can turn it on).

Clips, editor and export
------------------------
- Clips: Videos\Lance (an .mkv file plus a .lance.json with the edits). Recordings: Videos\Lance\Recordings. Exports: Videos\Lance\Exports. Existing installs keep their Gravacoes and Exportados folders.
- In the Clips tab you view, rename, delete (to the Recycle Bin) and open clips in the editor.
- Editor: trim start and end, set volume/mute/solo per track, and optionally normalize the mix to -14 LUFS.
- Export mixes the tracks into one:
  - Share: MP4 H.264, good quality.
  - High quality: MP4 HEVC.
  - Discord 10 MB: fits Discord's limit (lowers the resolution if needed).
  - Original: MKV with all tracks separate, no quality loss.

Appearance
----------
Settings > Appearance: Solid, Mica or Acrylic (glass) window background on Windows 11. Mica and Acrylic turn solid while the window is not focused; that is how Windows draws them.

Performance (honest numbers)
----------------------------
Any recorder that captures the screen through Windows (Lance, OBS, etc.) takes the game out of direct presentation mode, and that costs FPS. The encoder itself costs almost nothing.
- Measured here: Lance at 60 fps cost 3% to 25% of average FPS, depending on the game and the run, and hurts the drops (1% low) more. An OBS-style recorder (Desktop Duplication) cost 17% to 40%.
- To lower the cost: record at 30 fps (much lighter, especially on the drops), keep the cursor off and record at native resolution.
- Recording a monitor other than the game's costs only 2-4%.

Anti-cheat (Fortnite/EAC, CS2/VAC)
----------------------------------
Lance injects nothing into games, installs no keyboard/mouse hooks (hotkeys use RegisterHotKey, the usual mechanism for global hotkeys) and reads no other process's memory. The only thing it opens in other programs is the minimal Windows permission to read the name and CPU time of apps that are playing sound (the same one the Windows volume mixer uses), to build the audio tracks. This was audited in the code and the executables, but nobody can promise what an anti-cheat will decide in the future.

Tray
----
Open Lance, Clip now (2 min), Start/Stop recording, Voice on/off, Pause/Resume buffer, Update (when one is available), Exit. Hover over the icon to see the state.

Where things are
----------------
- Program folder (%LOCALAPPDATA%\Programs\Lance, or the portable folder): the programs, FFmpeg, Vosk, the voice models (models\vosk-en and models\vosk-pt) and licenses.
- %APPDATA%\Lance: settings (config.json; if it gets corrupted there is a .bak).
- %LOCALAPPDATA%\Lance: buffer (holds what was on screen and on the microphone), logs, thumbnails, cache and downloaded updates (updates folder).
- Logs: %LOCALAPPDATA%\Lance\logs (core.log and ui.log). Settings > General > "Open logs".

Common problems
---------------
- The window does not open: install the .NET Desktop Runtime 10 x64.
- "Monitor X disconnected": Lance does not switch monitors by itself. Reconnect it or pick another one in Settings > Video.
- No NVENC: update the NVIDIA driver.
- A hotkey does nothing: another program took the combination; change it in Settings > Shortcuts.
- When choosing a new hotkey that Lance itself already uses, it may trigger the action instead of being recorded. Use another combination or turn the old hotkey off first.
- "Voice model not found": the models folder was deleted; run Lance-Setup.exe again (portable: copy the Lance folder again).
- Voice clips by itself: calibrate the word in Settings > Voice (see "Voice commands").
- An update keeps failing: Settings > General > Updates shows the error and "Try again"; or download Lance-Setup.exe from the releases page and run it.
- When exiting, Lance waits for pending clips to finish saving.

How to remove
-------------
Windows Settings > Apps > Installed apps > Lance > Uninstall (or Control Panel > Programs). The uninstaller closes Lance, removes the shortcuts and the start-with-Windows entry, and deletes the program, buffer, logs, cache and downloaded updates. Settings and clips are deleted only if you check them (clips do not go to the Recycle Bin).

Portable version: tray > Exit, double-click Uninstall.cmd (removes start with Windows and deletes buffer, logs and cache; asks before deleting settings and clips), then delete the Lance folder.

Licenses
--------
The licenses folder has the licenses of every component (FFmpeg LGPL, Vosk and the voice models, NVIDIA Video Codec SDK headers, WPF-UI, NAudio) and where to get the FFmpeg source code.
