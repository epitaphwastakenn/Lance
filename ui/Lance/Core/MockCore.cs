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
    UpdateInfo update = new() { current = AppInfo.version, mode = "installed" };
    Timer? downloadTimer;

    public MockCore(string clipsDirectory)
    {
        ui = SynchronizationContext.Current;
        config = new Config();
        config.general.language = Loc.language;
        config.output.clipsDirectory = clipsDirectory;
        config.output.recordingsDirectory = Paths.legacy(clipsDirectory, "Gravacoes", "Recordings");
        config.buffer.directory = Path.Combine(Paths.localData, "buffer");
        config.video.monitorId = @"\\.\DISPLAY1";
        var offered = Environment.GetEnvironmentVariable("LANCE_MOCK_UPDATE");
        if (Changelog.parseVersion(offered) is not null) offeredVersion = offered!.Trim();
    }

    public string? offeredVersion { get; set; }
    public TimeSpan checkDelay { get; set; } = TimeSpan.FromMilliseconds(900);
    public TimeSpan downloadStep { get; set; } = TimeSpan.FromMilliseconds(250);
    public bool exitOnInstall { get; set; } = true;
    public int checkUpdatesCount { get; private set; }
    public int installUpdateCount { get; private set; }
    public UpdateInfo currentUpdate => update.clone();
    public event Action<UpdateInfo>? updateChanged;
    public event Action? shuttingDown;

    public const string sampleNotes = "- Clips can be trimmed straight from the Home page.\n- Voice commands react faster after the wake word.\n- Fixed the buffer bar jumping when the game changes resolution.\n\n### pt-BR\n- Dá para cortar clipes direto da página Início.\n- Os comandos de voz respondem mais rápido depois da palavra de ativação.\n- A barra do buffer não pula mais quando o jogo muda de resolução.\n\n---\n\nDownload Lance-Setup.exe to install or update.\n";

    public static UpdateInfo sampleUpdate(UpdateState state, string version = "1.1.0")
    {
        var total = 121_705_130L;
        return new UpdateInfo
        {
            state = state,
            current = AppInfo.version,
            latest = version,
            notes = sampleNotes,
            publishedAt = "2026-12-20T12:00:00Z",
            pageUrl = "https://github.com/epitaphwastakenn/Lance/releases/tag/v" + version,
            downloaded = state switch { UpdateState.Downloading => total * 42 / 100, UpdateState.Ready or UpdateState.Installing => total, _ => 0 },
            total = total,
            lastCheck = DateTime.Now.ToString("yyyy-MM-ddTHH:mm:ss", System.Globalization.CultureInfo.InvariantCulture),
            mode = "installed",
            canInstall = state is UpdateState.Available or UpdateState.Ready or UpdateState.Failed
        };
    }

    public void setUpdate(UpdateInfo info)
    {
        downloadTimer?.Dispose();
        downloadTimer = null;
        publish(info);
    }

    void publish(UpdateInfo info)
    {
        update = info.clone();
        if (update.current.Length == 0) update.current = AppInfo.version;
        update.canInstall = update.state is UpdateState.Available or UpdateState.Ready or UpdateState.Failed && update.mode != "dev" && update.blockedBy.Length == 0;
        var copy = update.clone();
        post(() => updateChanged?.Invoke(copy));
    }

    public void raiseShuttingDown() => post(() => shuttingDown?.Invoke());

    public Task<UpdateInfo> getUpdate() => Task.FromResult(update.clone());

    public async Task<UpdateInfo> checkUpdates()
    {
        if (!config.updates.check) throw new CoreException(pick("Updates are turned off", "As atualizações estão desligadas"), "update.disabled");
        checkUpdatesCount++;
        if (update.state is UpdateState.Downloading or UpdateState.Installing) return update.clone();
        var previous = update.clone();
        previous.state = UpdateState.Checking;
        setUpdate(previous);
        await Task.Delay(checkDelay);
        var now = DateTime.Now.ToString("yyyy-MM-ddTHH:mm:ss", System.Globalization.CultureInfo.InvariantCulture);
        if (offeredVersion is null || offeredVersion == config.updates.skipVersion || Changelog.compare(offeredVersion, AppInfo.version) <= 0)
        {
            setUpdate(new UpdateInfo { state = UpdateState.Idle, current = AppInfo.version, mode = update.mode, lastCheck = now });
            return update.clone();
        }
        var found = sampleUpdate(UpdateState.Available, offeredVersion);
        found.mode = update.mode;
        found.lastCheck = now;
        setUpdate(found);
        if (config.updates.auto && update.mode != "dev") startDownload();
        return update.clone();
    }

    void startDownload()
    {
        var d = update.clone();
        d.state = UpdateState.Downloading;
        d.downloaded = 0;
        setUpdate(d);
        downloadTimer = new Timer(_ => post(stepDownload), null, downloadStep, downloadStep);
    }

    void stepDownload()
    {
        if (update.state != UpdateState.Downloading || downloadTimer is null) return;
        var d = update.clone();
        d.downloaded = Math.Min(d.total, d.downloaded + d.total / 10);
        var done = d.downloaded >= d.total;
        if (done)
        {
            d.state = UpdateState.Ready;
            downloadTimer.Dispose();
            downloadTimer = null;
        }
        publish(d);
    }

    public Task<InstallAccepted> installUpdate()
    {
        installUpdateCount++;
        if (!config.updates.check) throw new CoreException(pick("Updates are turned off", "As atualizações estão desligadas"), "update.disabled");
        if (update.mode == "dev") throw new CoreException(pick("Development build: updates are disabled", "Versão de desenvolvimento: atualizações desativadas"), "update.devBuild");
        if (update.blockedBy.Length > 0)
        {
            var what = update.blockedBy switch { "recording" => pick("a recording is in progress", "há uma gravação em andamento"), "saving" => pick("a clip is being saved", "um clipe está sendo salvo"), _ => pick("the voice test is running", "o teste de voz está em andamento") };
            throw new CoreException(pick("Can't update now: ", "Não dá para atualizar agora: ") + what, "update.busy", [what]);
        }
        if (update.latest.Length == 0 || update.state is not (UpdateState.Available or UpdateState.Downloading or UpdateState.Ready or UpdateState.Failed or UpdateState.Installing)) throw new CoreException(pick("No update available", "Nenhuma atualização disponível"), "update.none");
        var installing = update.clone();
        installing.state = UpdateState.Installing;
        installing.downloaded = installing.total;
        installing.attempts++;
        setUpdate(installing);
        if (exitOnInstall) _ = Task.Delay(500).ContinueWith(_ => raiseShuttingDown());
        return Task.FromResult(new InstallAccepted { accepted = true, state = UpdateState.Installing });
    }

    void applyUpdateConfig(UpdateConfig before)
    {
        var u = config.updates;
        if (!u.check && update.state != UpdateState.Disabled)
        {
            setUpdate(new UpdateInfo { state = UpdateState.Disabled, current = AppInfo.version, mode = update.mode, lastCheck = update.lastCheck });
            return;
        }
        if (u.check && !before.check && update.state == UpdateState.Disabled)
        {
            setUpdate(new UpdateInfo { state = UpdateState.Idle, current = AppInfo.version, mode = update.mode, lastCheck = update.lastCheck });
            return;
        }
        if (u.skipVersion != before.skipVersion && u.skipVersion.Length > 0 && u.skipVersion == update.latest)
        {
            setUpdate(new UpdateInfo { state = UpdateState.Idle, current = AppInfo.version, mode = update.mode, lastCheck = update.lastCheck });
        }
    }

    public bool isVoiceTesting => voiceTesting;
    public Config currentConfig => config.clone();
    public int setConfigCount { get; private set; }
    public Config? lastSetConfig { get; private set; }
    public TimeSpan setConfigDelay { get; set; } = TimeSpan.FromMilliseconds(120);
    public CoreConnection connection { get; private set; } = CoreConnection.Mock;
    public int shutdownCount { get; private set; }
    public bool isMock => true;
    public event Action<CoreConnection>? connectionChanged;
    public event Action<Status>? statusReceived;
    public event Action<Levels>? levelsReceived;
    public event Action<ClipSaved>? clipSaved;
    public event Action<ClipSaved>? recordingSaved;
    public event Action<VoiceHeard>? voiceHeard;
    public event Action<CalibrationProgress>? calibrationProgress;
    public event Action<Config>? configChanged;
    public event Action<CoreError>? errorReceived;

    static string pick(string en, string pt) => Loc.language == Loc.portuguese ? pt : en;

    public void setLanguage(string language) => config.general.language = Loc.normalize(language);

    public void raiseError(CoreError error) => post(() => errorReceived?.Invoke(error));

    public void raiseHeard(VoiceHeard heard) => post(() => voiceHeard?.Invoke(heard));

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
        MicrophoneSource => pick("Microphone (USB Headset)", "Microfone (Headset USB)"),
        SystemOutputSource => pick("Speakers", "Alto-falantes"),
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
        var english = VoiceLanguage.effective(config) == Loc.english;
        var phrases = english
            ? new[]
            {
                new VoiceHeard { text = "jarvis clip the last two minutes", confidence = 0.86f, accepted = true, command = "clip:120" },
                new VoiceHeard { text = "clip that", confidence = 0.91f, accepted = false, reason = pick("no wake word", "sem palavra de ativação"), reasonCode = "voice.reason.noWake" },
                new VoiceHeard { text = "jarvis start recording", confidence = 0.78f, accepted = true, command = "startRecording" },
                new VoiceHeard { text = "jarvis", confidence = 0.52f, accepted = false, reason = pick("low confidence in the wake word (0.52 < 0.60)", "confiança baixa na palavra de ativação (0,52 < 0,60)"), reasonCode = "voice.reason.lowWake", reasonArgs = ["0.52", "0.60"] }
            }
            : new[]
            {
                new VoiceHeard { text = "jarbas clipa os últimos dois minutos", confidence = 0.86f, accepted = true, command = "clip:120" },
                new VoiceHeard { text = "clipa isso", confidence = 0.91f, accepted = false, reason = pick("no wake word", "sem palavra de ativação"), reasonCode = "voice.reason.noWake" },
                new VoiceHeard { text = "jarbas começa a gravar", confidence = 0.78f, accepted = true, command = "startRecording" },
                new VoiceHeard { text = "jarbas", confidence = 0.52f, accepted = false, reason = pick("low confidence in the wake word (0.52 < 0.60)", "confiança baixa na palavra de ativação (0,52 < 0,60)"), reasonCode = "voice.reason.lowWake", reasonArgs = ["0.52", "0.60"] }
            };
        var h = phrases[phraseIndex++ % phrases.Length];
        post(() => voiceHeard?.Invoke(h));
    }

    public static List<MonitorInfo> mockMonitors() =>
    [
        new() { id = @"\\.\DISPLAY1", name = "DELL S2721DGF", adapter = pick("NVIDIA GeForce RTX (sample)", "NVIDIA GeForce RTX (exemplo)"), width = 2560, height = 1440, refreshHz = 240, x = 0, y = 0, primary = true },
        new() { id = @"\\.\DISPLAY2", name = pick("Secondary monitor", "Monitor secundário"), adapter = pick("NVIDIA GeForce RTX (sample)", "NVIDIA GeForce RTX (exemplo)"), width = 2560, height = 1440, refreshHz = 144, x = 2560, y = 0, primary = false },
        new() { id = @"\\.\DISPLAY3", name = "TV", adapter = pick("NVIDIA GeForce RTX (sample)", "NVIDIA GeForce RTX (exemplo)"), width = 1920, height = 1080, refreshHz = 60, x = -1920, y = 0, primary = false }
    ];

    public Task<Status> getStatus() => Task.FromResult(makeStatus());
    public Task<Config> getConfig() => Task.FromResult(config.clone());

    public async Task<Config> setConfig(Config value)
    {
        await Task.Delay(setConfigDelay);
        setConfigCount++;
        lastSetConfig = value.clone();
        var updatesBefore = config.updates;
        config = value.clone();
        applyUpdateConfig(updatesBefore);
        foreach (var w in config.voice.wakeWords.Where(w => w.aliases.Count == 0)) w.aliases.Add(w.word.ToLowerInvariant());
        foreach (var w in config.voice.wakeWords.Where(w => w.aliasesEn.Count == 0)) w.aliasesEn.Add(w.word.ToLowerInvariant());
        config.general.language = Loc.normalize(config.general.language);
        var copy = config.clone();
        post(() => configChanged?.Invoke(copy));
        return config.clone();
    }

    public Task<List<MonitorInfo>> listMonitors() => Task.FromResult(mockMonitors());

    public Task<List<AudioDeviceInfo>> listAudioDevices() => Task.FromResult(new List<AudioDeviceInfo>
    {
        new() { id = "{0.0.0.00000000}.{render-1}", name = pick("Headphones (USB Headset)", "Fone de ouvido (Headset USB)"), flow = DeviceFlow.Render, isDefault = true },
        new() { id = "{0.0.0.00000000}.{render-2}", name = pick("Speakers (Built-in Audio)", "Alto-falantes (Áudio integrado)"), flow = DeviceFlow.Render, isDefault = false },
        new() { id = "{0.0.1.00000000}.{capture-1}", name = pick("Microphone (USB Headset)", "Microfone (Headset USB)"), flow = DeviceFlow.Capture, isDefault = true },
        new() { id = "{0.0.1.00000000}.{capture-2}", name = pick("Microphone (Webcam)", "Microfone (Webcam)"), flow = DeviceFlow.Capture, isDefault = false }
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
            new() { pid = 6604, exeName = "explorer.exe", displayName = pick("File Explorer", "Explorador de Arquivos"), exePath = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows), "explorer.exe"), active = false },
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

    public async Task<CalibrationResult> calibrateWakeWord(string word, int samples, string language)
    {
        var heard = new List<string>();
        var resolved = string.IsNullOrWhiteSpace(language) ? VoiceLanguage.effective(config) : Loc.normalize(language);
        var guesses = resolved == Loc.english ? new[] { "jarvis", "jarvis", "service" } : new[] { "jarbas", "jarbas", "jair" };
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
        return new CalibrationResult { word = word, aliases = heard.Distinct().ToList(), heard = heard, language = resolved };
    }

    public Task<CheckWordsResult> checkWords(List<string> words)
    {
        var vocab = new HashSet<string>(["jarbas", "jarvis", "clipe", "clip", "grava", "salva", "isso", "computador", "lance", "jair", "computer", "save", "record"]);
        return Task.FromResult(new CheckWordsResult { known = words.Where(w => vocab.Contains(w.ToLowerInvariant())).ToList(), unknown = words.Where(w => !vocab.Contains(w.ToLowerInvariant())).ToList() });
    }

    public Task shutdown()
    {
        shutdownCount++;
        return Task.CompletedTask;
    }

    public void simulateConnection(CoreConnection c)
    {
        connection = c;
        post(() => connectionChanged?.Invoke(c));
    }

    public void Dispose()
    {
        statusTimer?.Dispose();
        levelsTimer?.Dispose();
        voiceTimer?.Dispose();
        downloadTimer?.Dispose();
    }
}
