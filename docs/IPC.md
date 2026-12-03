# Lance IPC protocol

Transport: named pipe `\\.\pipe\lance-core` (byte mode, duplex, overlapped on the server, up to 8 instances).
`LANCE_PIPE` (a bare name such as `lance-test` or a full `\\.\pipe\...` path) moves the core, the UI and lancectl to another
pipe; the core and UI single-instance names then get a `-<name>` suffix (`Local\LanceCore-<name>`, `Local\LanceUi-<name>`).
Framing: UTF-8 JSON, exactly one object per line, terminated by `\n`. Field names are camelCase.
Source of truth for every type: `crates/lance-ipc/src/lib.rs`. The C# side mirrors those types (System.Text.Json,
`JsonNamingPolicy.CamelCase`, enums as camelCase strings, `kind` discriminator for `AudioSource` and `HotkeyAction`).

Messages:
- Request (client -> core): `{ "id": 7, "method": "clip", "params": { "seconds": 120 } }`
- Response (core -> client): `{ "id": 7, "ok": true, "result": { ... } }` or `{ "id": 7, "ok": false, "result": null, "error": "The replay buffer is still starting", "errorCode": "buffer.starting" }`
- Event (core -> subscribed clients): `{ "event": "levels", "data": { ... } }`

Error, status and voice-reason texts are rendered in `config.general.language`; machine-readable `code`/`args` accompany them (catalog: `crates/lance-core/src/i18n.rs`).

- `Response.errorCode` / `errorArgs`, `Status.lastErrorCode` / `lastErrorArgs`, `VoiceHeard.reasonCode` / `reasonArgs` and the
  `code` / `args` of the `error` event carry the catalog code and its `{n}` arguments. Arguments are already rendered in the
  config language. All of them are optional and omitted when empty, so older clients keep working with `error` / `message` only.
- Changing `general.language` with `setConfig` switches the language of later responses, events and the tray at once.
- Config v2 (`version: 2`): `general.language` is `"en"` (default) or `"pt-BR"`; `voice.language` is `""` (follow the app),
  `"en"` or `"pt-BR"`; `wakeWords[].aliasesEn` holds the English aliases (`aliases` stays pt-BR). A file without `version`
  is v1 and is migrated to `general.language = "en"` on load; its empty `voice.language` becomes `"pt-BR"`, so existing
  users keep their Portuguese voice commands.

| method | params | result |
|---|---|---|
| `getStatus` | – | `Status` |
| `getConfig` | – | `Config` |
| `setConfig` | full `Config` | `Config` (as saved, after validation/normalization). Core applies changes live: restarts only the parts that changed (video pipeline, audio graph, voice, hotkeys) and emits `configChanged`. |
| `listMonitors` | – | `MonitorInfo[]` (`id` is the GDI device name, e.g. `\\.\DISPLAY1`) |
| `listAudioDevices` | – | `AudioDeviceInfo[]` (render and capture) |
| `listAudioApps` | – | `AudioAppInfo[]` (processes with an audio session right now, plus `active` = currently playing) |
| `clip` | `ClipParams { seconds? }` (missing = voice default) | `ClipSaved` (responds when the file is fully written) |
| `startRecording` | – | `{ "path": "..." }` |
| `stopRecording` | – | `ClipSaved` (trigger `ui`) |
| `setBufferEnabled` | `EnabledParams` | `Status` |
| `setVoiceEnabled` | `EnabledParams` | `Status` |
| `subscribe` | `SubscribeParams { status, levels, voice }` | `null`. `status` events every 1 s and on change; `levels` every 50 ms; `voiceHeard` per utterance. A later `subscribe` replaces the earlier one for that connection. |
| `voiceTest` | `EnabledParams` | `null`. While enabled, every utterance produces `voiceHeard` even without the wake word (commands are NOT executed in test mode). |
| `calibrateWakeWord` | `CalibrateParams { word, samples, language }` (`language` `""` = effective voice language) | `CalibrationResult` (with the `language` used) after the user said the word `samples` times (each one detected by VAD). Emits `calibrationProgress` per sample. Timeout 30 s per sample -> error. |
| `checkWords` | `CheckWordsParams` | `CheckWordsResult` (which words the voice model knows) |
| `getUpdate` | – | `UpdateInfo` (see Updates below) |
| `checkUpdates` | – | `UpdateInfo` after a check of GitHub Releases finishes (waits up to 25 s; if a download or install is running it answers at once with the current state). Errors: `update.disabled`, `update.tryAgainIn` (one manual check per minute). |
| `installUpdate` | – | `InstallAccepted { accepted, state }`. Downloads the update first if needed (unpaced), then starts the installer and the core exits about 0.5 s later. Errors: `update.disabled`, `update.devBuild`, `update.busy` (inner code `update.blocker.recording` / `.saving` / `.voiceTest`), `update.none`. While an install is already running it answers `accepted: true, state: "installing"`. |
| `shutdown` | – | `null`, then the core exits |

Events: `status` (`Status`), `levels` (`Levels`), `clipSaved` (`ClipSaved`, also for clips made by hotkey/voice/tray),
`recordingSaved` (`ClipSaved`), `voiceHeard` (`VoiceHeard`), `calibrationProgress` (`CalibrationProgress`),
`configChanged` (`Config`), `error` (`ErrorEvent { message, code?, args? }`), `shuttingDown` (`null`, sent before the core
exits on tray Exit, IPC `shutdown` or the end of the Windows session; the UI must not relaunch the core after it),
`updateChanged` (`UpdateInfo`, on every change and at most every 500 ms while downloading).

Clip files: `<clips dir>\Lance_YYYY-MM-DD_HH-mm-ss.mkv` + `<same>.lance.json` (`ClipMeta`, `kind` = `clip` | `recording`).
The UI owns `trim` and `mix` in the sidecar; the core only writes the initial sidecar and never rewrites it.

## Updates

Config: `config.updates = { check: true, auto: true, skipVersion: "" }` (missing section = these defaults; `skipVersion` is
normalized to `x.y.z` and cleared when invalid). `check = false` stops all update traffic. `auto = false` only announces a
new version (state `available`); `installUpdate` still downloads and installs it on request.

`UpdateInfo` fields: `state`, `current`, `latest` (`""` = none known), `notes` (release body, Markdown, at most 16 KiB),
`publishedAt`, `pageUrl`, `downloaded` / `total` (bytes), `lastCheck` (local ISO time or `""`), `mode`
(`installed` | `portable` | `dev`), `blockedBy`, `errorCode`, `error` (English detail for logs), `attempts` (installer runs
for `latest`), `canInstall`, `justUpdatedFrom` (previous version for 24 h after a successful update, else `""`).

`state` (`UpdateState`): `idle` (up to date or nothing known), `disabled` (`check = false`), `checking`, `available`,
`downloading`, `ready` (verified installer on disk), `installing`, `failed`.

`blockedBy` is `""`, `recording` (also while a recording is starting), `saving` or `voiceTest` (voice test or wake-word
calibration). While it is set, downloads pause, `canInstall` is false and `installUpdate` fails with `update.busy`. Updates
never install while recording, saving or testing voice. Once an install has started, `clip`, `startRecording`, `voiceTest`
(enable) and `calibrateWakeWord` fail with `update.installing`, and the core waits for any clip or recording that started
in the meantime before it exits (at most 10 min).

`UpdateInfo.errorCode` is a bare code, not a catalog code; the UI localizes it:
`network`, `rateLimited`, `checksum` (the download or the release failed SHA-256 verification; at most 3 downloads per
version per UTC day), `noSpace`, `busy` (the installer found Lance busy), `installFailed`, `disabled`, `devBuild`.

Policy: a verified update downloads in the background (4 MiB/s) and installs automatically at the next core start, before
capture begins, or at once through `installUpdate` (UI, tray item, What's New). The core starts the installer with
`/UPDATE /WAITPID=<pid> /RELAUNCH=core[,ui] /RESULT=<local>\updates\result-<id>.json [/PORTABLE] /D=<dir>` and exits; the
installer relaunches `lance-core.exe --background` (or `--open-ui` for `core,ui`) and the next core start reads the result
and reports `justUpdatedFrom` or `failed`. A core that starts while that installer is still running (Start menu, Run key,
the UI's auto-relaunch) waits up to 5 s for it and otherwise exits before the tray and capture start; a running core
re-reads the result every 2 s while `installing`. A result whose `version` differs from the release being installed counts
as `installFailed`, so a mislabeled release is never reported as installed or retried in a loop. Downloads and attempts for
versions up to the running one are dropped at start, and a pulled, draft or prerelease-marked release drops its download. `lance-core.exe --version` prints `lance-core <x.y.z>` and exits. State lives in `<local>\updates\state.json`
(`<local>` = `%LOCALAPPDATA%\Lance`, or `<LANCE_HOME>\Local` in tests).

Test overrides, honoured only when `LANCE_HOME` is set: `LANCE_UPDATE_URL` (API base, e.g.
`http://127.0.0.1:<port>/repos/o/r`; only that origin is then allowed), `LANCE_UPDATE_DELAY` (first check, s),
`LANCE_UPDATE_INTERVAL` (s), `LANCE_VERSION_OVERRIDE` (`x.y.z`; not passed on to the installer).
