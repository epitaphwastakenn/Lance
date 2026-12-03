# Lance IPC protocol

Transport: named pipe `\\.\pipe\lance-core` (byte mode, duplex, overlapped on the server, up to 8 instances).
Framing: UTF-8 JSON, exactly one object per line, terminated by `\n`. Field names are camelCase.
Source of truth for every type: `crates/lance-ipc/src/lib.rs`. The C# side mirrors those types (System.Text.Json,
`JsonNamingPolicy.CamelCase`, enums as camelCase strings, `kind` discriminator for `AudioSource` and `HotkeyAction`).

Messages:
- Request (client -> core): `{ "id": 7, "method": "clip", "params": { "seconds": 120 } }`
- Response (core -> client): `{ "id": 7, "ok": true, "result": { ... } }` or `{ "id": 7, "ok": false, "result": null, "error": "texto" }`
- Event (core -> subscribed clients): `{ "event": "levels", "data": { ... } }`

Error strings are short pt-BR sentences that the UI can show as-is.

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
| `calibrateWakeWord` | `CalibrateParams { word, samples }` | `CalibrationResult` after the user said the word `samples` times (each one detected by VAD). Emits `calibrationProgress` per sample. Timeout 30 s per sample -> error. |
| `checkWords` | `CheckWordsParams` | `CheckWordsResult` (which words the voice model knows) |
| `shutdown` | – | `null`, then the core exits |

Events: `status` (`Status`), `levels` (`Levels`), `clipSaved` (`ClipSaved`, also for clips made by hotkey/voice/tray),
`recordingSaved` (`ClipSaved`), `voiceHeard` (`VoiceHeard`), `calibrationProgress` (`CalibrationProgress`),
`configChanged` (`Config`), `error` (`{ "message": "..." }`), `shuttingDown` (`null`, sent before the core exits on
tray Sair, IPC `shutdown` or the end of the Windows session; the UI must not relaunch the core after it).

Clip files: `<clips dir>\Lance_YYYY-MM-DD_HH-mm-ss.mkv` + `<same>.lance.json` (`ClipMeta`, `kind` = `clip` | `recording`).
The UI owns `trim` and `mix` in the sidecar; the core only writes the initial sidecar and never rewrites it.
