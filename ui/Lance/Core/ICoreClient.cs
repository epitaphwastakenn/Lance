using Lance.Models;

namespace Lance.Core;

public enum CoreConnection { Connecting, Starting, Connected, Unavailable, Mock, Stopped }

public sealed class CoreException(string message) : Exception(message);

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
    event Action<string>? errorReceived;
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
    Task<CalibrationResult> calibrateWakeWord(string word, int samples);
    Task<CheckWordsResult> checkWords(List<string> words);
    Task shutdown();
}
