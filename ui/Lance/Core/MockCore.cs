using System.IO;
using Lance.Models;
using Lance.Services;

namespace Lance.Core;

public sealed class MockCore : ICoreClient
{
    readonly SynchronizationContext? ui;
    readonly Random random = new(7);
    readonly Dictionary<string, float> levelState = new();
    Timer? statusTimer;
    Timer? levelsTimer;
    Timer? voiceTimer;
    Config config;
    double buffered = 412;
    bool recording;
    DateTime recordingStart;
    bool voiceTesting;
    bool wantLevels;
    int phraseIndex;
    long tick;

    public MockCore(string clipsDirectory)
    {
        ui = SynchronizationContext.Current;
        config = new Config();
        config.output.clipsDirectory = clipsDirectory;
        config.output.recordingsDirectory = Path.Combine(clipsDirectory, "Gravacoes");
        config.buffer.directory = Path.Combine(Paths.localData, "buffer");
        config.video.monitorId = @"\\.\DISPLAY1";
    }

    public bool isVoiceTesting => voiceTesting;
    public Config currentConfig => config.clone();
    public int setConfigCount { get; private set; }
    public Config? lastSetConfig { get; private set; }
    public TimeSpan setConfigDelay { get; set; } = TimeSpan.FromMilliseconds(120);
    public CoreConnection connection => CoreConnection.Mock;
    public bool isMock => true;
    public event Action<CoreConnection>? connectionChanged;
    public event Action<Status>? statusReceived;
    public event Action<Levels>? levelsReceived;
    public event Action<ClipSaved>? clipSaved;
    public event Action<ClipSaved>? recordingSaved;
    public event Action<VoiceHeard>? voiceHeard;
    public event Action<CalibrationProgress>? calibrationProgress;
    public event Action<Config>? configChanged;
    public event Action<string>? errorReceived { add { } remove { } }

    void post(Action action)
    {
        if (ui is null) action();
        else ui.Post(static s => ((Action)s!)(), action);
    }

    public void start()
    {
        post(() => connectionChanged?.Invoke(CoreConnection.Mock));
        statusTimer = new Timer(_ => { buffered = Math.Min(config.buffer.seconds, buffered + 1); var s = makeStatus(); post(() => statusReceived?.Invoke(s)); }, null, 300, 1000);
        levelsTimer = new Timer(_ => { var l = makeLevels(); post(() => levelsReceived?.Invoke(l)); }, null, wantLevels ? 200 : Timeout.Infinite, 50);
        voiceTimer = new Timer(_ => emitVoice(), null, 1500, 3200);
    }

    public Status makeStatus()
    {
        var monitor = mockMonitors().FirstOrDefault(m => m.id == config.video.monitorId) ?? mockMonitors()[0];
        var height = config.video.outputHeight > 0 ? config.video.outputHeight : monitor.height;
        var width = config.video.outputHeight > 0 ? (int)Math.Round(monitor.width * (double)height / monitor.height / 2) * 2 : monitor.width;
        var codec = config.video.codec switch { VideoCodec.H264 => "H.264", VideoCodec.Av1 => "AV1", _ => "HEVC" };
        var t = Interlocked.Increment(ref tick);
        return new Status
        {
            state = config.buffer.enabled ? EngineState.Running : EngineState.Paused,
            bufferEnabled = config.buffer.enabled,
            bufferedSeconds = config.buffer.enabled ? buffered : 0,
            bufferTargetSeconds = config.buffer.seconds,
            bufferBytes = (long)(buffered * config.video.rateControl.bitrateKbps * 125),
            recording = recording,
            recordingSeconds = recording ? (DateTime.UtcNow - recordingStart).TotalSeconds : 0,
            recordingPath = recording ? Path.Combine(config.output.recordingsDirectory, "Lance_2025-01-01_12-00-00.mkv") : null,
            voice = config.voice.enabled ? (t % 9 == 0 ? VoiceState.Hearing : VoiceState.Listening) : VoiceState.Off,
            encoder = codec + " NVENC",
            captureMethod = "Desktop Duplication",
            monitorId = monitor.id,
            width = width,
            height = height,
            fps = config.video.fps - (t % 7 == 0 ? 0.02 : 0),
            repeatedFrames = 1840 + t * 3,
            droppedFrames = 0,
            cpuPercent = 0.4 + random.NextDouble() * 0.5,
            memoryMb = 86 + random.NextDouble() * 4,
            audioTracks = config.audio.tracks.Select(tr => new TrackStatus { id = tr.id, name = tr.name, activeSources = tr.sources.Select(sourceLabel).ToList() }).ToList(),
            lastError = null
        };
    }

    static string sourceLabel(AudioSource s) => s switch
    {
        AppSource a => a.exeName,
        MicrophoneSource => "Microfone (Headset USB)",
        SystemOutputSource => "Alto-falantes",
        _ => "FortniteClient-Win64-Shipping.exe"
    };

    Levels makeLevels()
    {
        var result = new Levels();
        var t = Interlocked.Read(ref tick);
        foreach (var track in config.audio.tracks)
        {
            var baseline = track.id switch { "geral" => -16f, "chat" => (t / 3) % 4 == 0 ? -60f : -22f, "mic" => (t / 2) % 5 < 2 ? -19f : -58f, _ => -30f };
            levelState.TryGetValue(track.id, out var prev);
            if (prev == 0) prev = baseline;
            var next = prev * 0.6f + (baseline + (float)(random.NextDouble() * 10 - 5)) * 0.4f;
            levelState[track.id] = next;
            result.tracks.Add(new TrackLevel { trackId = track.id, peakDb = Math.Min(-0.5f, next), rmsDb = Math.Min(-3f, next - 8) });
        }
        return result;
    }

    void emitVoice()
    {
        if (!voiceTesting) return;
        var phrases = new[]
        {
            new VoiceHeard { text = "jarbas clipe os últimos dois minutos", confidence = 0.86f, accepted = true, command = "Clipar 2 min" },
            new VoiceHeard { text = "clipe isso", confidence = 0.91f, accepted = false, reason = "Faltou a palavra de ativação" },
            new VoiceHeard { text = "jarbas começa a gravar", confidence = 0.78f, accepted = true, command = "Iniciar gravação" },
            new VoiceHeard { text = "jarbas", confidence = 0.52f, accepted = false, reason = "Confiança abaixo da sensibilidade" }
        };
        var h = phrases[phraseIndex++ % phrases.Length];
        post(() => voiceHeard?.Invoke(h));
    }

    public static List<MonitorInfo> mockMonitors() =>
    [
        new() { id = @"\\.\DISPLAY1", name = "Monitor principal", adapter = "NVIDIA GeForce RTX (exemplo)", width = 2560, height = 1440, refreshHz = 240, x = 0, y = 0, primary = true },
        new() { id = @"\\.\DISPLAY2", name = "Monitor secundário", adapter = "NVIDIA GeForce RTX (exemplo)", width = 2560, height = 1440, refreshHz = 144, x = 2560, y = 0, primary = false },
        new() { id = @"\\.\DISPLAY3", name = "TV", adapter = "NVIDIA GeForce RTX (exemplo)", width = 1920, height = 1080, refreshHz = 60, x = -1920, y = 0, primary = false }
    ];

    public Task<Status> getStatus() => Task.FromResult(makeStatus());
    public Task<Config> getConfig() => Task.FromResult(config.clone());

    public async Task<Config> setConfig(Config value)
    {
        await Task.Delay(setConfigDelay);
        setConfigCount++;
        lastSetConfig = value.clone();
        config = value.clone();
        foreach (var w in config.voice.wakeWords.Where(w => w.aliases.Count == 0)) w.aliases.Add(w.word.ToLowerInvariant());
        var copy = config.clone();
        post(() => configChanged?.Invoke(copy));
        return config.clone();
    }

    public Task<List<MonitorInfo>> listMonitors() => Task.FromResult(mockMonitors());

    public Task<List<AudioDeviceInfo>> listAudioDevices() => Task.FromResult(new List<AudioDeviceInfo>
    {
        new() { id = "{0.0.0.00000000}.{render-1}", name = "Fone de ouvido (Headset USB)", flow = DeviceFlow.Render, isDefault = true },
        new() { id = "{0.0.0.00000000}.{render-2}", name = "Alto-falantes (Áudio integrado)", flow = DeviceFlow.Render, isDefault = false },
        new() { id = "{0.0.1.00000000}.{capture-1}", name = "Microfone (Headset USB)", flow = DeviceFlow.Capture, isDefault = true },
        new() { id = "{0.0.1.00000000}.{capture-2}", name = "Microfone (Webcam)", flow = DeviceFlow.Capture, isDefault = false }
    });

    public Task<List<AudioAppInfo>> listAudioApps()
    {
        var pf = Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles);
        var pf86 = Environment.GetFolderPath(Environment.SpecialFolder.ProgramFilesX86);
        var local = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
        return Task.FromResult(new List<AudioAppInfo>
        {
            new() { pid = 18244, exeName = "FortniteClient-Win64-Shipping.exe", displayName = "Fortnite", exePath = @"C:\Program Files\Epic Games\Fortnite\FortniteGame\Binaries\Win64\FortniteClient-Win64-Shipping.exe", active = true },
            new() { pid = 9120, exeName = "Discord.exe", displayName = "Discord", exePath = Path.Combine(local, "Discord", "app-1.0.0", "Discord.exe"), active = true },
            new() { pid = 7712, exeName = "Spotify.exe", displayName = "Spotify", exePath = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "Spotify", "Spotify.exe"), active = false },
            new() { pid = 5528, exeName = "msedge.exe", displayName = "Microsoft Edge", exePath = Path.Combine(pf86, "Microsoft", "Edge", "Application", "msedge.exe"), active = false },
            new() { pid = 6604, exeName = "explorer.exe", displayName = "Explorador de Arquivos", exePath = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows), "explorer.exe"), active = false },
            new() { pid = 4410, exeName = "cs2.exe", displayName = "Counter-Strike 2", exePath = Path.Combine(pf86, "Steam", "steamapps", "common", "Counter-Strike Global Offensive", "game", "bin", "win64", "cs2.exe"), active = false }
        });
    }

    public async Task<ClipSaved> clip(int? seconds)
    {
        await Task.Delay(650);
        var latest = Directory.Exists(config.output.clipsDirectory) ? new DirectoryInfo(config.output.clipsDirectory).GetFiles("*.mkv").OrderByDescending(f => f.LastWriteTimeUtc).FirstOrDefault() : null;
        var saved = new ClipSaved { path = latest?.FullName ?? Path.Combine(config.output.clipsDirectory, "Lance_mock.mkv"), sidecarPath = latest is null ? "" : Path.ChangeExtension(latest.FullName, ".lance.json"), seconds = seconds ?? config.voice.defaultClipSeconds, trigger = Trigger.Ui };
        post(() => clipSaved?.Invoke(saved));
        return saved;
    }

    public Task<string> startRecording()
    {
        recording = true;
        recordingStart = DateTime.UtcNow;
        return Task.FromResult(Path.Combine(config.output.recordingsDirectory, "Lance_2025-01-01_12-00-00.mkv"));
    }

    public async Task<ClipSaved> stopRecording()
    {
        await Task.Delay(300);
        var seconds = (DateTime.UtcNow - recordingStart).TotalSeconds;
        recording = false;
        var saved = new ClipSaved { path = Path.Combine(config.output.recordingsDirectory, "Lance_2025-01-01_12-00-00.mkv"), seconds = seconds, trigger = Trigger.Ui };
        post(() => recordingSaved?.Invoke(saved));
        return saved;
    }

    public Task<Status> setBufferEnabled(bool enabled)
    {
        config.buffer.enabled = enabled;
        if (!enabled) buffered = 0;
        var copy = config.clone();
        post(() => configChanged?.Invoke(copy));
        return Task.FromResult(makeStatus());
    }

    public Task<Status> setVoiceEnabled(bool enabled)
    {
        config.voice.enabled = enabled;
        var copy = config.clone();
        post(() => configChanged?.Invoke(copy));
        return Task.FromResult(makeStatus());
    }

    public Task subscribe(SubscribeParams subscription)
    {
        wantLevels = subscription.levels;
        levelsTimer?.Change(wantLevels ? 0 : Timeout.Infinite, 50);
        return Task.CompletedTask;
    }

    public Task voiceTest(bool enabled)
    {
        voiceTesting = enabled;
        return Task.CompletedTask;
    }

    public async Task<CalibrationResult> calibrateWakeWord(string word, int samples)
    {
        var heard = new List<string>();
        var guesses = new[] { "jarbas", "jarbas", "jair" };
        for (var i = 1; i <= samples; i++)
        {
            var n = i;
            post(() => calibrationProgress?.Invoke(new CalibrationProgress { sample = n, total = samples, state = "listening" }));
            await Task.Delay(1400);
            var h = guesses[(i - 1) % guesses.Length];
            heard.Add(h);
            post(() => calibrationProgress?.Invoke(new CalibrationProgress { sample = n, total = samples, state = "heard", heard = h }));
            await Task.Delay(500);
        }
        return new CalibrationResult { word = word, aliases = heard.Distinct().ToList(), heard = heard };
    }

    public Task<CheckWordsResult> checkWords(List<string> words)
    {
        var vocab = new HashSet<string>(["jarbas", "clipe", "clip", "grava", "salva", "isso", "computador", "lance", "jair"]);
        return Task.FromResult(new CheckWordsResult { known = words.Where(w => vocab.Contains(w.ToLowerInvariant())).ToList(), unknown = words.Where(w => !vocab.Contains(w.ToLowerInvariant())).ToList() });
    }

    public Task shutdown() => Task.CompletedTask;

    public void Dispose()
    {
        statusTimer?.Dispose();
        levelsTimer?.Dispose();
        voiceTimer?.Dispose();
    }
}
