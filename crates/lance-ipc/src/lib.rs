use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const pipeName: &str = r"\\.\pipe\lance-core";
pub const configVersion: u32 = 1;
pub const sidecarVersion: u32 = 1;

pub mod time {
    use std::sync::OnceLock;

    static frequency: OnceLock<i64> = OnceLock::new();

    pub fn qpcFrequency() -> i64 {
        *frequency.get_or_init(|| {
            let mut f = 0i64;
            unsafe { QueryPerformanceFrequency(&mut f) };
            f
        })
    }

    pub fn qpcToHns(qpc: i64) -> i64 {
        ((qpc as i128) * 10_000_000 / (qpcFrequency() as i128)) as i64
    }

    pub fn nowHns() -> i64 {
        let mut c = 0i64;
        unsafe { QueryPerformanceCounter(&mut c) };
        qpcToHns(c)
    }

    pub fn secondsToHns(seconds: f64) -> i64 {
        (seconds * 10_000_000.0).round() as i64
    }

    pub fn hnsToSeconds(hns: i64) -> f64 {
        hns as f64 / 10_000_000.0
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn QueryPerformanceCounter(lpPerformanceCount: *mut i64) -> i32;
        fn QueryPerformanceFrequency(lpFrequency: *mut i64) -> i32;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    pub version: u32,
    pub video: VideoConfig,
    pub buffer: BufferConfig,
    pub audio: AudioConfig,
    pub hotkeys: Vec<HotkeyBinding>,
    pub voice: VoiceConfig,
    pub output: OutputConfig,
    pub general: GeneralConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct VideoConfig {
    pub monitorId: String,
    pub captureMethod: CaptureMethod,
    pub fps: u32,
    pub outputHeight: u32,
    pub codec: VideoCodec,
    pub rateControl: RateControl,
    pub preset: u8,
    pub keyframeIntervalSeconds: f32,
    pub captureCursor: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CaptureMethod { Auto, Duplication, Wgc }

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum VideoCodec { H264, Hevc, Av1 }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct RateControl {
    pub mode: RateControlMode,
    pub bitrateKbps: u32,
    pub maxBitrateKbps: u32,
    pub quality: u8,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum RateControlMode { Vbr, Cqp, ConstQuality }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct BufferConfig {
    pub enabled: bool,
    pub seconds: u32,
    pub storage: BufferStorage,
    pub directory: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum BufferStorage { Disk, Memory }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AudioConfig {
    pub sampleRate: u32,
    pub bitrateKbps: u32,
    pub tracks: Vec<TrackConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TrackConfig {
    pub id: String,
    pub name: String,
    pub sources: Vec<AudioSource>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AudioSource {
    SystemOutput { deviceId: Option<String>, gain: f32 },
    Microphone { deviceId: Option<String>, gain: f32 },
    App { exeName: String, displayName: String, gain: f32 },
    OtherApps { gain: f32 },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HotkeyBinding {
    pub id: String,
    pub keys: String,
    pub action: HotkeyAction,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum HotkeyAction {
    Clip { seconds: u32 },
    ToggleRecording,
    ToggleVoice,
    ToggleBuffer,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct VoiceConfig {
    pub enabled: bool,
    pub wakeWords: Vec<WakeWord>,
    pub micDeviceId: Option<String>,
    pub sensitivity: f32,
    pub defaultClipSeconds: u32,
    pub cooldownMs: u32,
    pub confirmationSound: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WakeWord {
    pub word: String,
    pub aliases: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct OutputConfig {
    pub clipsDirectory: String,
    pub recordingsDirectory: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct GeneralConfig {
    pub startWithWindows: bool,
    pub playSounds: bool,
    pub soundVolume: f32,
    pub language: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: configVersion,
            video: VideoConfig::default(),
            buffer: BufferConfig::default(),
            audio: AudioConfig::default(),
            hotkeys: vec![
                HotkeyBinding { id: "clip2m".into(), keys: "Alt+F10".into(), action: HotkeyAction::Clip { seconds: 120 } },
                HotkeyBinding { id: "clip30s".into(), keys: "Alt+F11".into(), action: HotkeyAction::Clip { seconds: 30 } },
                HotkeyBinding { id: "record".into(), keys: "Alt+F9".into(), action: HotkeyAction::ToggleRecording },
            ],
            voice: VoiceConfig::default(),
            output: OutputConfig::default(),
            general: GeneralConfig::default(),
        }
    }
}

impl Default for VideoConfig {
    fn default() -> Self {
        Self {
            monitorId: String::new(),
            captureMethod: CaptureMethod::Auto,
            fps: 60,
            outputHeight: 0,
            codec: VideoCodec::Hevc,
            rateControl: RateControl::default(),
            preset: 5,
            keyframeIntervalSeconds: 1.0,
            captureCursor: false,
        }
    }
}

impl Default for RateControl {
    fn default() -> Self {
        Self { mode: RateControlMode::Vbr, bitrateKbps: 50_000, maxBitrateKbps: 75_000, quality: 20 }
    }
}

impl Default for BufferConfig {
    fn default() -> Self {
        Self { enabled: true, seconds: 600, storage: BufferStorage::Disk, directory: String::new() }
    }
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            sampleRate: 48_000,
            bitrateKbps: 192,
            tracks: vec![
                TrackConfig { id: "geral".into(), name: "Jogo e sistema".into(), sources: vec![AudioSource::OtherApps { gain: 1.0 }] },
                TrackConfig { id: "chat".into(), name: "Discord".into(), sources: vec![AudioSource::App { exeName: "Discord.exe".into(), displayName: "Discord".into(), gain: 1.0 }] },
                TrackConfig { id: "mic".into(), name: "Microfone".into(), sources: vec![AudioSource::Microphone { deviceId: None, gain: 1.0 }] },
            ],
        }
    }
}

impl Default for TrackConfig {
    fn default() -> Self {
        Self { id: String::new(), name: String::new(), sources: Vec::new() }
    }
}

impl Default for VoiceConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            wakeWords: vec![WakeWord { word: "Jarvis".into(), aliases: vec!["jarbas".into()] }],
            micDeviceId: None,
            sensitivity: 0.6,
            defaultClipSeconds: 60,
            cooldownMs: 3000,
            confirmationSound: true,
        }
    }
}

impl Default for OutputConfig {
    fn default() -> Self {
        Self { clipsDirectory: String::new(), recordingsDirectory: String::new() }
    }
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self { startWithWindows: false, playSounds: true, soundVolume: 0.6, language: "pt-BR".into() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Request {
    pub id: u64,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Response {
    pub id: u64,
    pub ok: bool,
    #[serde(default)]
    pub result: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Event {
    pub event: String,
    #[serde(default)]
    pub data: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Message {
    Request(Request),
    Response(Response),
    Event(Event),
}

pub mod methods {
    pub const getStatus: &str = "getStatus";
    pub const getConfig: &str = "getConfig";
    pub const setConfig: &str = "setConfig";
    pub const listMonitors: &str = "listMonitors";
    pub const listAudioDevices: &str = "listAudioDevices";
    pub const listAudioApps: &str = "listAudioApps";
    pub const clip: &str = "clip";
    pub const startRecording: &str = "startRecording";
    pub const stopRecording: &str = "stopRecording";
    pub const setBufferEnabled: &str = "setBufferEnabled";
    pub const setVoiceEnabled: &str = "setVoiceEnabled";
    pub const subscribe: &str = "subscribe";
    pub const voiceTest: &str = "voiceTest";
    pub const calibrateWakeWord: &str = "calibrateWakeWord";
    pub const checkWords: &str = "checkWords";
    pub const shutdown: &str = "shutdown";
}

pub mod events {
    pub const status: &str = "status";
    pub const levels: &str = "levels";
    pub const clipSaved: &str = "clipSaved";
    pub const recordingSaved: &str = "recordingSaved";
    pub const voiceHeard: &str = "voiceHeard";
    pub const calibrationProgress: &str = "calibrationProgress";
    pub const configChanged: &str = "configChanged";
    pub const error: &str = "error";
    pub const shuttingDown: &str = "shuttingDown";
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ClipParams {
    pub seconds: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct EnabledParams {
    pub enabled: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SubscribeParams {
    pub status: bool,
    pub levels: bool,
    pub voice: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CalibrateParams {
    pub word: String,
    pub samples: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CheckWordsParams {
    pub words: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CheckWordsResult {
    pub known: Vec<String>,
    pub unknown: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CalibrationResult {
    pub word: String,
    pub aliases: Vec<String>,
    pub heard: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CalibrationProgress {
    pub sample: u32,
    pub total: u32,
    pub state: String,
    pub heard: String,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum EngineState { #[default] Starting, Running, Paused, Error }

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum VoiceState { #[default] Off, Listening, Hearing, Unavailable }

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Status {
    pub state: EngineState,
    pub bufferEnabled: bool,
    pub bufferedSeconds: f64,
    pub bufferTargetSeconds: u32,
    pub bufferBytes: u64,
    pub recording: bool,
    pub recordingSeconds: f64,
    pub recordingPath: Option<String>,
    pub voice: VoiceState,
    pub voiceTestMode: bool,
    pub encoder: String,
    pub captureMethod: String,
    pub monitorId: String,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub repeatedFrames: u64,
    pub droppedFrames: u64,
    pub cpuPercent: f64,
    pub memoryMb: f64,
    pub audioTracks: Vec<TrackStatus>,
    pub lastError: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TrackStatus {
    pub id: String,
    pub name: String,
    pub activeSources: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct MonitorInfo {
    pub id: String,
    pub name: String,
    pub adapter: String,
    pub width: u32,
    pub height: u32,
    pub refreshHz: f64,
    pub x: i32,
    pub y: i32,
    pub primary: bool,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DeviceFlow { #[default] Render, Capture }

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub flow: DeviceFlow,
    pub isDefault: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AudioAppInfo {
    pub pid: u32,
    pub exeName: String,
    pub displayName: String,
    pub exePath: String,
    pub active: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Levels {
    pub tracks: Vec<TrackLevel>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TrackLevel {
    pub trackId: String,
    pub peakDb: f32,
    pub rmsDb: f32,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Trigger { #[default] Hotkey, Voice, Tray, Ui }

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ClipSaved {
    pub path: String,
    pub sidecarPath: String,
    pub seconds: f64,
    pub trigger: Trigger,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct VoiceHeard {
    pub text: String,
    pub confidence: f32,
    pub accepted: bool,
    pub command: Option<String>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ClipMeta {
    pub version: u32,
    pub createdAt: String,
    pub kind: String,
    pub durationSeconds: f64,
    pub trigger: Trigger,
    pub video: ClipVideo,
    pub tracks: Vec<ClipTrack>,
    pub trim: Option<ClipTrim>,
    pub mix: Vec<ClipMix>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ClipVideo {
    pub codec: String,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ClipTrack {
    pub index: u32,
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ClipTrim {
    pub inSeconds: f64,
    pub outSeconds: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ClipMix {
    pub trackId: String,
    pub volumeDb: f32,
    pub muted: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaultConfigRoundTrips() {
        let c = Config::default();
        let text = serde_json::to_string_pretty(&c).unwrap();
        let back: Config = serde_json::from_str(&text).unwrap();
        assert_eq!(c, back);
        assert!(text.contains("\"kind\": \"otherApps\""));
        assert!(text.contains("\"codec\": \"hevc\""));
    }

    #[test]
    fn partialConfigFillsDefaults() {
        let c: Config = serde_json::from_str(r#"{ "video": { "fps": 30 } }"#).unwrap();
        assert_eq!(c.video.fps, 30);
        assert_eq!(c.video.codec, VideoCodec::Hevc);
        assert_eq!(c.audio.tracks.len(), 3);
    }

    #[test]
    fn messagesDiscriminate() {
        let r: Message = serde_json::from_str(r#"{ "id": 1, "method": "clip", "params": { "seconds": 30 } }"#).unwrap();
        assert!(matches!(r, Message::Request(_)));
        let s: Message = serde_json::from_str(r#"{ "id": 1, "ok": true, "result": null }"#).unwrap();
        assert!(matches!(s, Message::Response(_)));
        let e: Message = serde_json::from_str(r#"{ "event": "levels", "data": {} }"#).unwrap();
        assert!(matches!(e, Message::Event(_)));
    }

    #[test]
    fn clockIsMonotonic() {
        let a = time::nowHns();
        let b = time::nowHns();
        assert!(b >= a && a > 0);
    }
}
