using System.Text.Json;
using System.Text.Json.Serialization;

namespace Lance.Models;

public static class Ipc
{
    public const string defaultPipeName = "lance-core";
    public const int configVersion = 2;
    public const int sidecarVersion = 1;
    public static readonly string pipeName = resolvePipeName(Environment.GetEnvironmentVariable("LANCE_PIPE"));

    public static string resolvePipeName(string? value)
    {
        var name = value?.Trim() ?? "";
        if (name.Length == 0) return defaultPipeName;
        const string prefix = @"\\.\pipe\";
        if (name.StartsWith(prefix, StringComparison.OrdinalIgnoreCase)) name = name[prefix.Length..];
        return name.Length == 0 ? defaultPipeName : name;
    }
}

public static class Methods
{
    public const string getStatus = "getStatus";
    public const string getConfig = "getConfig";
    public const string setConfig = "setConfig";
    public const string listMonitors = "listMonitors";
    public const string listAudioDevices = "listAudioDevices";
    public const string listAudioApps = "listAudioApps";
    public const string clip = "clip";
    public const string startRecording = "startRecording";
    public const string stopRecording = "stopRecording";
    public const string setBufferEnabled = "setBufferEnabled";
    public const string setVoiceEnabled = "setVoiceEnabled";
    public const string subscribe = "subscribe";
    public const string voiceTest = "voiceTest";
    public const string calibrateWakeWord = "calibrateWakeWord";
    public const string checkWords = "checkWords";
    public const string shutdown = "shutdown";
    public const string getUpdate = "getUpdate";
    public const string checkUpdates = "checkUpdates";
    public const string installUpdate = "installUpdate";
}

public static class Events
{
    public const string status = "status";
    public const string levels = "levels";
    public const string clipSaved = "clipSaved";
    public const string recordingSaved = "recordingSaved";
    public const string voiceHeard = "voiceHeard";
    public const string calibrationProgress = "calibrationProgress";
    public const string configChanged = "configChanged";
    public const string error = "error";
    public const string shuttingDown = "shuttingDown";
    public const string coreExiting = "coreExiting";
    public const string updateChanged = "updateChanged";
}

public sealed class Config
{
    public int version { get; set; } = Ipc.configVersion;
    public VideoConfig video { get; set; } = new();
    public BufferConfig buffer { get; set; } = new();
    public AudioConfig audio { get; set; } = new();
    public List<HotkeyBinding> hotkeys { get; set; } = HotkeyBinding.defaults();
    public VoiceConfig voice { get; set; } = new();
    public OutputConfig output { get; set; } = new();
    public GeneralConfig general { get; set; } = new();
    public UpdateConfig updates { get; set; } = new();
    [JsonExtensionData] public Dictionary<string, JsonElement>? extra { get; set; }

    public Config clone() => JsonSerializer.Deserialize<Config>(JsonSerializer.Serialize(this, Json.options), Json.options)!;
}

public sealed class VideoConfig
{
    public string monitorId { get; set; } = "";
    public CaptureMethod captureMethod { get; set; } = CaptureMethod.Auto;
    public int fps { get; set; } = 60;
    public int outputHeight { get; set; }
    public VideoCodec codec { get; set; } = VideoCodec.Hevc;
    public RateControl rateControl { get; set; } = new();
    public int preset { get; set; } = 5;
    public float keyframeIntervalSeconds { get; set; } = 1.0f;
    public bool captureCursor { get; set; }
    [JsonExtensionData] public Dictionary<string, JsonElement>? extra { get; set; }
}

public enum CaptureMethod { Auto, Duplication, Wgc }

public enum VideoCodec { H264, Hevc, Av1 }

public sealed class RateControl
{
    public RateControlMode mode { get; set; } = RateControlMode.Vbr;
    public int bitrateKbps { get; set; } = 50_000;
    public int maxBitrateKbps { get; set; } = 75_000;
    public int quality { get; set; } = 20;
}

public enum RateControlMode { Vbr, Cqp, ConstQuality }

public sealed class BufferConfig
{
    public bool enabled { get; set; } = true;
    public int seconds { get; set; } = 600;
    public BufferStorage storage { get; set; } = BufferStorage.Disk;
    public string directory { get; set; } = "";
    [JsonExtensionData] public Dictionary<string, JsonElement>? extra { get; set; }
}

public enum BufferStorage { Disk, Memory }

public sealed class AudioConfig
{
    public int sampleRate { get; set; } = 48_000;
    public int bitrateKbps { get; set; } = 192;
    public List<TrackConfig> tracks { get; set; } = TrackConfig.defaults();
    [JsonExtensionData] public Dictionary<string, JsonElement>? extra { get; set; }
}

public sealed class TrackConfig
{
    public string id { get; set; } = "";
    public string name { get; set; } = "";
    public List<AudioSource> sources { get; set; } = new();

    public static List<TrackConfig> defaults() =>
    [
        new() { id = "geral", name = Services.Loc.t("tracks.default.game"), sources = [new OtherAppsSource { gain = 1.0f }] },
        new() { id = "chat", name = "Discord", sources = [new AppSource { exeName = "Discord.exe", displayName = "Discord", gain = 1.0f }] },
        new() { id = "mic", name = Services.Loc.t("tracks.default.mic"), sources = [new MicrophoneSource { gain = 1.0f }] }
    ];
}

[JsonPolymorphic(TypeDiscriminatorPropertyName = "kind", UnknownDerivedTypeHandling = JsonUnknownDerivedTypeHandling.FailSerialization)]
[JsonDerivedType(typeof(SystemOutputSource), "systemOutput")]
[JsonDerivedType(typeof(MicrophoneSource), "microphone")]
[JsonDerivedType(typeof(AppSource), "app")]
[JsonDerivedType(typeof(OtherAppsSource), "otherApps")]
public abstract class AudioSource
{
    public float gain { get; set; } = 1.0f;
}

public sealed class SystemOutputSource : AudioSource
{
    public string? deviceId { get; set; }
}

public sealed class MicrophoneSource : AudioSource
{
    public string? deviceId { get; set; }
}

public sealed class AppSource : AudioSource
{
    public string exeName { get; set; } = "";
    public string displayName { get; set; } = "";
}

public sealed class OtherAppsSource : AudioSource
{
}

public sealed class HotkeyBinding
{
    public string id { get; set; } = "";
    public string keys { get; set; } = "";
    public HotkeyAction action { get; set; } = new ClipAction { seconds = 120 };

    public static List<HotkeyBinding> defaults() =>
    [
        new() { id = "clip2m", keys = "Alt+F10", action = new ClipAction { seconds = 120 } },
        new() { id = "clip30s", keys = "Alt+F11", action = new ClipAction { seconds = 30 } },
        new() { id = "record", keys = "Alt+F9", action = new ToggleRecordingAction() }
    ];
}

[JsonPolymorphic(TypeDiscriminatorPropertyName = "kind", UnknownDerivedTypeHandling = JsonUnknownDerivedTypeHandling.FailSerialization)]
[JsonDerivedType(typeof(ClipAction), "clip")]
[JsonDerivedType(typeof(ToggleRecordingAction), "toggleRecording")]
[JsonDerivedType(typeof(ToggleVoiceAction), "toggleVoice")]
[JsonDerivedType(typeof(ToggleBufferAction), "toggleBuffer")]
public abstract class HotkeyAction
{
}

public sealed class ClipAction : HotkeyAction
{
    public int seconds { get; set; } = 120;
}

public sealed class ToggleRecordingAction : HotkeyAction
{
}

public sealed class ToggleVoiceAction : HotkeyAction
{
}

public sealed class ToggleBufferAction : HotkeyAction
{
}

public sealed class VoiceConfig
{
    public bool enabled { get; set; } = true;
    public List<WakeWord> wakeWords { get; set; } = [new WakeWord { word = "Jarvis", aliases = ["jarbas"], aliasesEn = ["jarvis"] }];
    public string? micDeviceId { get; set; }
    public float sensitivity { get; set; } = 0.6f;
    public int defaultClipSeconds { get; set; } = 60;
    public int cooldownMs { get; set; } = 3000;
    public bool confirmationSound { get; set; } = true;
    public string language { get; set; } = "";
    [JsonExtensionData] public Dictionary<string, JsonElement>? extra { get; set; }
}

public sealed class WakeWord
{
    public string word { get; set; } = "";
    public List<string> aliases { get; set; } = new();
    public List<string> aliasesEn { get; set; } = new();

    public List<string> aliasesFor(string? language) => Services.Loc.normalize(language) == Services.Loc.english ? aliasesEn : aliases;
}

public sealed class OutputConfig
{
    public string clipsDirectory { get; set; } = "";
    public string recordingsDirectory { get; set; } = "";
    [JsonExtensionData] public Dictionary<string, JsonElement>? extra { get; set; }
}

public sealed class GeneralConfig
{
    public bool startWithWindows { get; set; }
    public bool playSounds { get; set; } = true;
    public float soundVolume { get; set; } = 0.6f;
    public string language { get; set; } = "en";
    [JsonExtensionData] public Dictionary<string, JsonElement>? extra { get; set; }
}

public sealed class UpdateConfig
{
    public bool check { get; set; } = true;
    public bool auto { get; set; } = true;
    public string skipVersion { get; set; } = "";
    [JsonExtensionData] public Dictionary<string, JsonElement>? extra { get; set; }
}

public enum UpdateState { Idle, Disabled, Checking, Available, Downloading, Ready, Installing, Failed }

public sealed class UpdateInfo
{
    public UpdateState state { get; set; }
    public string current { get; set; } = "";
    public string latest { get; set; } = "";
    public string notes { get; set; } = "";
    public string publishedAt { get; set; } = "";
    public string pageUrl { get; set; } = "";
    public long downloaded { get; set; }
    public long total { get; set; }
    public string lastCheck { get; set; } = "";
    public string mode { get; set; } = "";
    public string blockedBy { get; set; } = "";
    public string errorCode { get; set; } = "";
    public string error { get; set; } = "";
    public int attempts { get; set; }
    public bool canInstall { get; set; }
    public string justUpdatedFrom { get; set; } = "";

    public UpdateInfo clone() => (UpdateInfo)MemberwiseClone();
}

public sealed class InstallAccepted
{
    public bool accepted { get; set; }
    public UpdateState state { get; set; }
}

public sealed class ClipParams
{
    public int? seconds { get; set; }
}

public sealed class EnabledParams
{
    public bool enabled { get; set; }
}

public sealed class SubscribeParams
{
    public bool status { get; set; }
    public bool levels { get; set; }
    public bool voice { get; set; }
}

public sealed class CalibrateParams
{
    public string word { get; set; } = "";
    public int samples { get; set; }
    public string language { get; set; } = "";
}

public sealed class CheckWordsParams
{
    public List<string> words { get; set; } = new();
}

public sealed class CheckWordsResult
{
    public List<string> known { get; set; } = new();
    public List<string> unknown { get; set; } = new();
}

public sealed class CalibrationResult
{
    public string word { get; set; } = "";
    public List<string> aliases { get; set; } = new();
    public List<string> heard { get; set; } = new();
    public string language { get; set; } = "";
}

public sealed class CalibrationProgress
{
    public int sample { get; set; }
    public int total { get; set; }
    public string state { get; set; } = "";
    public string heard { get; set; } = "";
}

public enum EngineState { Starting, Running, Paused, Error }

public enum VoiceState { Off, Listening, Hearing, Unavailable }

public sealed class Status
{
    public EngineState state { get; set; }
    public bool bufferEnabled { get; set; }
    public double bufferedSeconds { get; set; }
    public int bufferTargetSeconds { get; set; }
    public long bufferBytes { get; set; }
    public bool recording { get; set; }
    public double recordingSeconds { get; set; }
    public string? recordingPath { get; set; }
    public VoiceState voice { get; set; }
    public bool voiceTestMode { get; set; }
    public string encoder { get; set; } = "";
    public string captureMethod { get; set; } = "";
    public string monitorId { get; set; } = "";
    public int width { get; set; }
    public int height { get; set; }
    public double fps { get; set; }
    public long repeatedFrames { get; set; }
    public long droppedFrames { get; set; }
    public double cpuPercent { get; set; }
    public double memoryMb { get; set; }
    public List<TrackStatus> audioTracks { get; set; } = new();
    public string? lastError { get; set; }
    public string? lastErrorCode { get; set; }
    public List<string> lastErrorArgs { get; set; } = new();
}

public sealed class TrackStatus
{
    public string id { get; set; } = "";
    public string name { get; set; } = "";
    public List<string> activeSources { get; set; } = new();
}

public sealed class MonitorInfo
{
    public string id { get; set; } = "";
    public string name { get; set; } = "";
    public string adapter { get; set; } = "";
    public int width { get; set; }
    public int height { get; set; }
    public double refreshHz { get; set; }
    public int x { get; set; }
    public int y { get; set; }
    public bool primary { get; set; }
}

public enum DeviceFlow { Render, Capture }

public sealed class AudioDeviceInfo
{
    public string id { get; set; } = "";
    public string name { get; set; } = "";
    public DeviceFlow flow { get; set; }
    public bool isDefault { get; set; }
}

public sealed class AudioAppInfo
{
    public int pid { get; set; }
    public string exeName { get; set; } = "";
    public string displayName { get; set; } = "";
    public string exePath { get; set; } = "";
    public bool active { get; set; }
}

public sealed class Levels
{
    public List<TrackLevel> tracks { get; set; } = new();
}

public sealed class TrackLevel
{
    public string trackId { get; set; } = "";
    [JsonConverter(typeof(DecibelConverter))] public float peakDb { get; set; } = float.NegativeInfinity;
    [JsonConverter(typeof(DecibelConverter))] public float rmsDb { get; set; } = float.NegativeInfinity;
}

public enum Trigger { Hotkey, Voice, Tray, Ui }

public sealed class ClipSaved
{
    public string path { get; set; } = "";
    public string sidecarPath { get; set; } = "";
    public double seconds { get; set; }
    public Trigger trigger { get; set; }
}

public sealed class RecordingStarted
{
    public string path { get; set; } = "";
}

public sealed class VoiceHeard
{
    public string text { get; set; } = "";
    public float confidence { get; set; }
    public bool accepted { get; set; }
    public string? command { get; set; }
    public string? reason { get; set; }
    public string? reasonCode { get; set; }
    public List<string> reasonArgs { get; set; } = new();
}

public sealed class ErrorEvent
{
    public string message { get; set; } = "";
    public string? code { get; set; }
    public List<string> args { get; set; } = new();
}

public sealed class ClipMeta
{
    public int version { get; set; } = Ipc.sidecarVersion;
    public string createdAt { get; set; } = "";
    public string kind { get; set; } = "clip";
    public double durationSeconds { get; set; }
    public Trigger trigger { get; set; }
    public ClipVideo video { get; set; } = new();
    public List<ClipTrack> tracks { get; set; } = new();
    public ClipTrim? trim { get; set; }
    public List<ClipMix> mix { get; set; } = new();
    [JsonExtensionData] public Dictionary<string, JsonElement>? extra { get; set; }
}

public sealed class ClipVideo
{
    public string codec { get; set; } = "";
    public int width { get; set; }
    public int height { get; set; }
    public double fps { get; set; }
}

public sealed class ClipTrack
{
    public int index { get; set; }
    public string id { get; set; } = "";
    public string name { get; set; } = "";
}

public sealed class ClipTrim
{
    public double inSeconds { get; set; }
    public double outSeconds { get; set; }
}

public sealed class ClipMix
{
    public string trackId { get; set; } = "";
    public float volumeDb { get; set; }
    public bool muted { get; set; }
}

public static class Json
{
    public static readonly JsonSerializerOptions options = create(false);
    public static readonly JsonSerializerOptions indented = create(true);

    static JsonSerializerOptions create(bool indent)
    {
        var o = new JsonSerializerOptions
        {
            PropertyNamingPolicy = JsonNamingPolicy.CamelCase,
            DictionaryKeyPolicy = null,
            AllowOutOfOrderMetadataProperties = true,
            WriteIndented = indent,
            Encoder = System.Text.Encodings.Web.JavaScriptEncoder.UnsafeRelaxedJsonEscaping
        };
        o.Converters.Add(new JsonStringEnumConverter(JsonNamingPolicy.CamelCase));
        o.Converters.Add(new NullableDoubleConverter());
        o.Converters.Add(new NullableFloatConverter());
        o.MakeReadOnly(true);
        return o;
    }
}

public sealed class DecibelConverter : JsonConverter<float>
{
    public override float Read(ref Utf8JsonReader reader, Type typeToConvert, JsonSerializerOptions options)
    {
        if (reader.TokenType == JsonTokenType.Number) return reader.GetSingle();
        if (reader.TokenType == JsonTokenType.String && float.TryParse(reader.GetString(), System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out var v)) return v;
        return float.NegativeInfinity;
    }

    public override void Write(Utf8JsonWriter writer, float value, JsonSerializerOptions options)
    {
        if (float.IsFinite(value)) writer.WriteNumberValue(value);
        else writer.WriteNumberValue(-200f);
    }
}

public sealed class NullableDoubleConverter : JsonConverter<double>
{
    public override double Read(ref Utf8JsonReader reader, Type typeToConvert, JsonSerializerOptions options)
    {
        if (reader.TokenType == JsonTokenType.Number) return reader.GetDouble();
        if (reader.TokenType == JsonTokenType.String && double.TryParse(reader.GetString(), System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out var v)) return v;
        return 0;
    }

    public override void Write(Utf8JsonWriter writer, double value, JsonSerializerOptions options) => writer.WriteNumberValue(double.IsFinite(value) ? value : 0);
}

public sealed class NullableFloatConverter : JsonConverter<float>
{
    public override float Read(ref Utf8JsonReader reader, Type typeToConvert, JsonSerializerOptions options)
    {
        if (reader.TokenType == JsonTokenType.Number) return reader.GetSingle();
        if (reader.TokenType == JsonTokenType.String && float.TryParse(reader.GetString(), System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out var v)) return v;
        return 0;
    }

    public override void Write(Utf8JsonWriter writer, float value, JsonSerializerOptions options) => writer.WriteNumberValue(float.IsFinite(value) ? value : 0);
}
