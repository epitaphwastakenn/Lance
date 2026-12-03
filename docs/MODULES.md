# Module APIs (contract between crates)

All timestamps are ABSOLUTE hns on the shared QPC clock (`lance_ipc::time::nowHns()`); only the MKV writer subtracts a base.
All crates depend on `windows = { workspace = true, features = [...] }` so COM types (`ID3D11Device`, `ID3D11Texture2D`) are the
same type across crates. Signatures below are the required public surface; extra public items are fine.

## lance-mkv

```rust
pub enum VideoCodecId { H264, Hevc, Av1 }
pub enum AudioCodecId { Aac, Opus }
pub struct VideoTrackSpec { pub codec: VideoCodecId, pub width: u32, pub height: u32, pub sequenceHeader: Vec<u8>, pub name: String, pub fps: f64 }
pub struct AudioTrackSpec { pub codec: AudioCodecId, pub sampleRate: u32, pub channels: u16, pub codecPrivate: Vec<u8>, pub name: String, pub isDefault: bool }
pub enum TrackSpec { Video(VideoTrackSpec), Audio(AudioTrackSpec) }

pub struct MkvWriter<W: std::io::Write + std::io::Seek> { .. }
impl MkvWriter<std::io::BufWriter<std::fs::File>> {
    pub fn create(path: &std::path::Path, tracks: Vec<TrackSpec>, title: &str) -> anyhow::Result<Self>;
}
impl<W: Write + Seek> MkvWriter<W> {
    pub fn new(writer: W, tracks: Vec<TrackSpec>, title: &str) -> anyhow::Result<Self>;
    pub fn writeFrame(&mut self, track: usize, ptsHns: i64, keyframe: bool, data: &[u8]) -> anyhow::Result<()>;
    pub fn finish(self) -> anyhow::Result<W>;
}
```
- `sequenceHeader` is the raw encoder output: Annex B VPS/SPS/PPS (HEVC), SPS/PPS (H.264), AV1 sequence header OBU(s).
  The muxer builds `hvcC`/`avcC`/`av1C` CodecPrivate itself.
- `writeFrame` data is raw encoder output: Annex B for H.264/HEVC (muxer converts to 4-byte length-prefixed NALs, dropping
  AUD and parameter-set NALs is NOT required — keep them in-band too), AV1 temporal unit (muxer drops temporal delimiter OBUs),
  raw AAC frames (no ADTS).
- The first written pts (any track) becomes time zero. Packets of different tracks may arrive out of order by up to 2 s
  (audio and video come from different threads); the writer must interleave internally by pts. Within one track pts never
  decreases. Clusters start at video keyframes (or every 3 s when there is no keyframe), never exceed 30 s.
- TimecodeScale 0.1 ms (100 000 ns). Writes SeekHead, Info (Duration backpatched, title, MuxingApp/WritingApp "Lance"), Tracks, Clusters with
  SimpleBlocks, Cues (video keyframes) at the end. Output must play in VLC/MPV, be fully seekable, and `ffprobe` must report
  every stream with correct duration and no errors. Must also survive a crash mid-write as a playable (unseekable) file.

## lance-nvenc

```rust
pub struct EncoderSettings { pub codec: lance_ipc::VideoCodec, pub width: u32, pub height: u32, pub fpsNum: u32, pub fpsDen: u32, pub rateControl: lance_ipc::RateControl, pub preset: u8, pub gopFrames: u32 }
pub struct EncodedPacket { pub data: Vec<u8>, pub ptsHns: i64, pub keyframe: bool }
pub struct NvencEncoder { .. }   // Send, used from one thread
impl NvencEncoder {
    pub fn isAvailable() -> bool;
    pub fn supportedCodecs(device: &ID3D11Device) -> anyhow::Result<Vec<lance_ipc::VideoCodec>>;
    pub fn new(device: &ID3D11Device, settings: &EncoderSettings) -> anyhow::Result<Self>;
    pub fn encode(&mut self, nv12: &ID3D11Texture2D, ptsHns: i64, forceIdr: bool) -> anyhow::Result<Vec<EncodedPacket>>;
    pub fn flush(&mut self) -> anyhow::Result<Vec<EncodedPacket>>;
    pub fn sequenceHeader(&self) -> anyhow::Result<Vec<u8>>;
    pub fn name(&self) -> String;
}
```
- Input is an NV12 `ID3D11Texture2D` from the capture pool (same device). The same texture may be passed again (repeat frame).
  Register each distinct texture once (cache by raw pointer), unregister all on drop.
- `encode` returns the packets that completed (0 or 1 normally, because of the one-frame pipeline). `ptsHns` passes through.

## lance-capture

```rust
pub struct CaptureSettings { pub monitorId: String, pub method: lance_ipc::CaptureMethod, pub fps: u32, pub outputHeight: u32, pub captureCursor: bool }
pub struct CapturedFrame { pub texture: ID3D11Texture2D, pub poolIndex: usize, pub ptsHns: i64, pub isRepeat: bool }
pub enum CaptureEvent { Frame(CapturedFrame), FormatChanged { width: u32, height: u32 } }
pub fn listMonitors() -> anyhow::Result<Vec<lance_ipc::MonitorInfo>>;
pub struct Capture { .. }   // Send, used from one thread
impl Capture {
    pub fn new(settings: &CaptureSettings) -> anyhow::Result<Self>;
    pub fn device(&self) -> ID3D11Device;
    pub fn outputSize(&self) -> (u32, u32);
    pub fn methodName(&self) -> String;
    pub fn next(&mut self) -> anyhow::Result<CaptureEvent>;
    pub fn stats(&self) -> CaptureStats;
}
pub struct CaptureStats { pub framesOut: u64, pub newFrames: u64, pub repeatedFrames: u64, pub lateTicks: u64, pub recoveries: u64 }
```
- `monitorId` empty = primary monitor. `outputHeight` 0 = native; otherwise scale keeping aspect ratio, even width/height.
- `next()` blocks until the next pacing tick and returns exactly one event; frames are CFR at `fps` with `ptsHns` = tick time.
- NV12 pool of 6 textures (`D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE`, default usage). A pool texture is reused
  only after 5 other frames have been emitted, so the caller may keep the last 4 in flight.
- Duplication loss/mode change is handled internally (keeps re-emitting the last frame); a real size change yields
  `FormatChanged` once, then frames at the new size.

## lance-audio

```rust
pub struct AudioEngineSettings { pub tracks: Vec<lance_ipc::TrackConfig>, pub sampleRate: u32, pub bitrateKbps: u32 }
pub struct AudioPacket { pub track: usize, pub data: Vec<u8>, pub ptsHns: i64, pub durationHns: i64 }
pub type PacketSink = Box<dyn Fn(AudioPacket) + Send + Sync>;
pub type LevelSink = Box<dyn Fn(Vec<lance_ipc::TrackLevel>) + Send + Sync>;
pub struct AudioEngine { .. }
impl AudioEngine {
    pub fn start(settings: AudioEngineSettings, onPacket: PacketSink, onLevels: LevelSink) -> anyhow::Result<Self>;
    pub fn codecPrivate(&self) -> Vec<u8>;
    pub fn startHns(&self) -> i64;
    pub fn trackStatus(&self) -> Vec<lance_ipc::TrackStatus>;
    pub fn stop(self);
}
pub fn listDevices() -> anyhow::Result<Vec<lance_ipc::AudioDeviceInfo>>;
pub fn listAudioApps() -> anyhow::Result<Vec<lance_ipc::AudioAppInfo>>;
```
- Every track produces continuous AAC packets from `startHns()` onward (silence when its sources are quiet or absent), so
  each track's timeline has no gaps and pts of packet k is `startHns + k * 1024 * 10_000_000 / 48000` (plus encoder priming
  handled consistently: document and expose it).
- A track whose `App` exe is not running produces silence and attaches automatically when the app starts making sound.

## lance-voice

```rust
pub struct VoiceSettings { pub config: lance_ipc::VoiceConfig, pub modelDir: std::path::PathBuf, pub voskDir: std::path::PathBuf }
pub enum VoiceCommand { Clip { seconds: u32 }, ClipDefault, StartRecording, StopRecording }
pub type CommandSink = Box<dyn Fn(VoiceCommand) + Send + Sync>;
pub type HeardSink = Box<dyn Fn(lance_ipc::VoiceHeard) + Send + Sync>;
pub struct VoiceEngine { .. }
impl VoiceEngine {
    pub fn start(settings: VoiceSettings, onCommand: CommandSink, onHeard: HeardSink) -> anyhow::Result<Self>;
    pub fn setTestMode(&self, on: bool);
    pub fn state(&self) -> lance_ipc::VoiceState;
    pub fn checkWords(&self, words: &[String]) -> lance_ipc::CheckWordsResult;
    pub fn calibrate(&self, word: &str, samples: u32, onProgress: &dyn Fn(lance_ipc::CalibrationProgress)) -> anyhow::Result<lance_ipc::CalibrationResult>;
    pub fn stop(self);
}
pub fn parseCommand(words: &[String], wakeAliases: &[String]) -> Option<VoiceCommand>;
pub fn recognizeWav(settings: &VoiceSettings, wavPath: &std::path::Path) -> anyhow::Result<lance_ipc::VoiceHeard>;
```
- `recognizeWav` runs the same grammar/acceptance pipeline on a 16 kHz mono WAV (used by tests).

## lance-core (internal modules)

`config` (load/save/validate, default dirs), `replay` (ReplayBuffer), `clipwriter`, `recorder`, `hotkeys`, `tray`, `sounds`,
`ipcserver`, `engine` (wires capture -> nvenc -> replay/recorder, audio -> replay/recorder, voice/hotkeys/tray -> actions),
`logging`, `main`.

```rust
pub enum StreamKind { Video, Audio(usize) }
pub struct PacketMeta { pub stream: u16, pub ptsHns: i64, pub durationHns: i64, pub keyframe: bool, pub epoch: u32 }
pub struct ReplayBuffer { .. }    // Send + Sync behind a Mutex in the engine
impl ReplayBuffer {
    pub fn new(dir: Option<PathBuf>, storage: BufferStorage, keepHns: i64) -> anyhow::Result<Self>;
    pub fn startEpoch(&mut self, streams: Vec<lance_mkv::TrackSpec>) -> u32;
    pub fn push(&mut self, stream: u16, ptsHns: i64, durationHns: i64, keyframe: bool, data: &[u8]) -> anyhow::Result<()>;
    pub fn snapshot(&self, fromHns: i64, toHns: i64) -> anyhow::Result<ClipSnapshot>;
    pub fn bufferedHns(&self) -> i64;
    pub fn bytes(&self) -> u64;
    pub fn setKeep(&mut self, keepHns: i64);
    pub fn clear(&mut self);
}
pub struct ClipSnapshot { pub tracks: Vec<lance_mkv::TrackSpec>, pub packets: Vec<(PacketMeta, Vec<u8>)> }
```
- Stream 0 is video, stream 1+k is audio track k.
- `snapshot` returns video starting at the last keyframe <= `fromHns` (newest epoch only), audio from that keyframe's pts,
  everything up to `toHns`, sorted by pts. Reading must not block `push` for long (copy indices under lock, read file data
  outside the lock with chunks pinned against deletion).
