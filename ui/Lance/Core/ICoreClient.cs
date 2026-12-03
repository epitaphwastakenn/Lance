using Lance.Models;

namespace Lance.Core;

public enum CoreConnection { Connecting, Starting, Connected, Unavailable, Mock, Stopped }

public sealed record CoreError(string message, string? code, List<string> args);

public sealed class CoreException(string message, string? code = null, List<string>? args = null) : Exception(message)
{
    public string? code { get; } = code;
    public List<string> args { get; } = args ?? new();
}

public interface ICoreClient : IDisposable
{
    CoreConnection connection { get; }
    bool isMock { get; }
    event Action<CoreConnection>? connectionChanged;
    event Action<Status>? statusReceived;
    event Action<Levels>? levelsReceived;
    event Action<ClipSaved>? clipSaved;
    event Action<ClipSaved>? recordingSaved;
    event Action<VoiceHeard>? voiceHeard;
    event Action<CalibrationProgress>? calibrationProgress;
    event Action<Config>? configChanged;
    event Action<CoreError>? errorReceived;
    event Action<UpdateInfo>? updateChanged;
    event Action? shuttingDown;
    void start();
    Task<Status> getStatus();
    Task<Config> getConfig();
    Task<Config> setConfig(Config config);
    Task<List<MonitorInfo>> listMonitors();
    Task<List<AudioDeviceInfo>> listAudioDevices();
    Task<List<AudioAppInfo>> listAudioApps();
    Task<ClipSaved> clip(int? seconds);
    Task<string> startRecording();
    Task<ClipSaved> stopRecording();
    Task<Status> setBufferEnabled(bool enabled);
    Task<Status> setVoiceEnabled(bool enabled);
    Task subscribe(SubscribeParams subscription);
    Task voiceTest(bool enabled);
    Task<CalibrationResult> calibrateWakeWord(string word, int samples, string language);
    Task<CheckWordsResult> checkWords(List<string> words);
    Task shutdown();
    Task<UpdateInfo> getUpdate();
    Task<UpdateInfo> checkUpdates();
    Task<InstallAccepted> installUpdate();
}
