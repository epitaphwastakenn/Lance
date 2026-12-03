using System.Windows.Input;
using System.Windows.Threading;
using Lance.Models;
using Lance.Services;

namespace Lance.ViewModels;

public sealed class HomeViewModel : Observable
{
    readonly ShellViewModel shell;
    readonly DispatcherTimer ticker = new() { Interval = TimeSpan.FromMilliseconds(250) };
    static readonly TimeSpan statsEvery = TimeSpan.FromSeconds(5);
    DateTime statusAt = DateTime.UtcNow;
    DateTime statsAt = DateTime.MinValue;
    Status? last;
    Config? lastConfig;
    bool suppressBufferToggle;

    public HomeViewModel(ShellViewModel shell)
    {
        this.shell = shell;
        clipCommand = new AsyncCommand(p => clip(p), _ => shell.isConnected && busyClip == 0);
        recordCommand = new AsyncCommand(toggleRecording, () => shell.isConnected);
        openClipsCommand = new Command(() => shell.navigate(shell.clips));
        openVoiceSettingsCommand = new Command(() => { shell.settings.section = SettingsSection.Voice; shell.navigate(shell.settings); });
        openClipCommand = new Command(p => { if (p is ClipItemVm c) shell.openClip(c.path); });
        ticker.Tick += (_, _) => tick();
    }

    public ICommand clipCommand { get; }
    public ICommand recordCommand { get; }
    public ICommand openClipsCommand { get; }
    public ICommand openVoiceSettingsCommand { get; }
    public ICommand openClipCommand { get; }

    public int busyClip { get; private set => set(ref field, value); }
    public bool bufferRunning { get; private set => set(ref field, value); }
    public string bufferStateText { get; private set => set(ref field, value); } = Loc.t("home.state.connecting");
    public string bufferBig { get; private set => set(ref field, value); } = "0:00";
    public string bufferCaption { get; private set => set(ref field, value); } = "";
    public double bufferedSeconds { get; private set => set(ref field, value); }
    public double bufferTarget { get; private set => set(ref field, value); } = 600;
    public string bufferUsage { get; private set => set(ref field, value); } = "—";
    public string monitorName { get; private set => set(ref field, value); } = "—";
    public string monitorDetail { get; private set => set(ref field, value); } = "";
    public string videoText { get; private set => set(ref field, value); } = "—";
    public string captureText { get; private set => set(ref field, value); } = "";
    public string videoDetails { get; private set => set(ref field, value); } = "";
    public string cpuText { get; private set => set(ref field, value); } = "";
    public string cpuDetail { get; private set => set(ref field, value); } = "";
    public string memoryText { get; private set => set(ref field, value); } = "";
    public bool recording
    {
        get;
        private set
        {
            if (!set(ref field, value)) return;
            if (value) ticker.Start();
            else ticker.Stop();
        }
    }
    public string recordingTime { get; private set => set(ref field, value); } = "0:00";
    public string recordingCaption { get; private set => set(ref field, value); } = "";
    public string voiceStateText { get; private set => set(ref field, value); } = "";
    public string voiceHint { get; private set => set(ref field, value); } = "";
    public bool voiceOn { get; private set => set(ref field, value); }
    public string hotkey30 { get; private set => set(ref field, value); } = "";
    public string hotkey120 { get; private set => set(ref field, value); } = "";
    public string hotkey300 { get; private set => set(ref field, value); } = "";
    public string hotkeyRecord { get; private set => set(ref field, value); } = "";
    public string? errorText { get; private set => set(ref field, value); }

    public bool bufferEnabled
    {
        get;
        set
        {
            if (!set(ref field, value) || suppressBufferToggle) return;
            _ = setBuffer(value);
        }
    }

    public bool voiceEnabled
    {
        get;
        set
        {
            if (!set(ref field, value) || suppressBufferToggle) return;
            _ = setVoice(value);
        }
    }

    async Task setBuffer(bool on)
    {
        try
        {
            update(await shell.core.setBufferEnabled(on));
        }
        catch (Exception ex)
        {
            Toasts.error(Loc.error(ex));
        }
    }

    async Task setVoice(bool on)
    {
        try
        {
            update(await shell.core.setVoiceEnabled(on));
        }
        catch (Exception ex)
        {
            Toasts.error(Loc.error(ex));
        }
    }

    public void relocalize()
    {
        if (lastConfig is not null) voiceHint = VoiceLanguage.hint(lastConfig);
        statsAt = DateTime.MinValue;
        if (!shell.isConnected) onConnection();
        else if (last is not null) update(last);
        else bufferStateText = Loc.t("home.state.connecting");
    }

    public void onConnection()
    {
        if (!shell.isConnected)
        {
            bufferStateText = shell.connectionText;
            bufferCaption = Loc.t("home.offline.caption");
            bufferRunning = false;
            cpuText = "";
            memoryText = "";
            bufferBig = "0:00";
            bufferedSeconds = 0;
            bufferUsage = "—";
            voiceOn = false;
            voiceStateText = Loc.t("home.voice.waiting");
        }
    }

    public void onConfig(Config c)
    {
        hotkey30 = hotkeyFor(c, 30);
        hotkey120 = hotkeyFor(c, 120);
        hotkey300 = hotkeyFor(c, 300);
        hotkeyRecord = c.hotkeys.FirstOrDefault(h => h.action is ToggleRecordingAction)?.keys ?? "";
        lastConfig = c;
        voiceHint = VoiceLanguage.hint(c);
        if (last is not null) update(last);
    }

    static string hotkeyFor(Config c, int seconds) => c.hotkeys.FirstOrDefault(h => h.action is ClipAction a && a.seconds == seconds)?.keys ?? "";

    public void update(Status s)
    {
        last = s;
        statusAt = DateTime.UtcNow;
        suppressBufferToggle = true;
        bufferEnabled = s.bufferEnabled;
        voiceEnabled = s.voice != VoiceState.Off && s.voice != VoiceState.Unavailable;
        suppressBufferToggle = false;
        bufferRunning = s.bufferEnabled && s.state == EngineState.Running;
        bufferTarget = Math.Max(1, s.bufferTargetSeconds);
        var shown = s.bufferTargetSeconds > 0 ? Math.Min(s.bufferedSeconds, s.bufferTargetSeconds) : s.bufferedSeconds;
        bufferedSeconds = Math.Floor(shown);
        bufferBig = Format.clock(shown);
        bufferStateText = s.state switch
        {
            EngineState.Error => Loc.t("home.state.error"),
            EngineState.Starting => Loc.t("home.state.starting"),
            _ when !s.bufferEnabled => Loc.t("home.state.paused"),
            _ => Loc.t("home.state.active")
        };
        bufferCaption = !s.bufferEnabled ? Loc.t("home.caption.off") : shown + 1 < s.bufferTargetSeconds ? Loc.f("home.caption.filling", Format.span(s.bufferTargetSeconds)) : Loc.t("home.caption.full");
        var monitor = shell.monitors.FirstOrDefault(m => m.id == s.monitorId);
        monitorName = monitor?.name is { Length: > 0 } n ? n : s.monitorId.Length == 0 ? "—" : s.monitorId.Replace(@"\\.\", "");
        monitorDetail = monitor is null ? (s.width > 0 ? Format.resolution(s.width, s.height) : "") : $"{Format.resolution(monitor.width, monitor.height)}, {Format.hz(monitor.refreshHz)}";
        var scaled = s.width > 0 && monitor is not null && (s.width != monitor.width || s.height != monitor.height) ? s.height : 0;
        videoText = Friendly.video(s.encoder, s.fps, scaled) is { Length: > 0 } video ? video : "—";
        captureText = Friendly.capture(s.captureMethod);
        videoDetails = Friendly.details(s.encoder, s.captureMethod);
        if (cpuText.Length == 0 || DateTime.UtcNow - statsAt >= statsEvery)
        {
            statsAt = DateTime.UtcNow;
            bufferUsage = s.bufferBytes > 0 ? Format.size(s.bufferBytes) : "—";
            var share = s.cpuPercent / Math.Max(1, Environment.ProcessorCount);
            cpuText = Format.percent(Format.number(share, share < 10 ? "0.0" : "0"));
            cpuDetail = Loc.f("home.cpuDetail", Format.percent(Format.number(s.cpuPercent, "0.0")), Format.percent(Format.number(share, "0.00")), Environment.ProcessorCount);
            memoryText = Format.number(s.memoryMb, "0") + " MB";
        }
        recording = s.recording;
        voiceOn = s.voice is VoiceState.Listening or VoiceState.Hearing;
        voiceStateText = s.voice switch
        {
            VoiceState.Listening => Loc.t("home.voice.listening"),
            VoiceState.Hearing => Loc.t("home.voice.hearing"),
            VoiceState.Unavailable => Loc.t("home.voice.unavailable"),
            _ => Loc.t("home.voice.off")
        };
        errorText = s.lastError is null ? null : Loc.core(s.lastErrorCode, s.lastErrorArgs, s.lastError);
        tick();
    }

    void tick()
    {
        if (last is null || !last.recording) return;
        var secs = last.recordingSeconds + (DateTime.UtcNow - statusAt).TotalSeconds;
        recordingTime = Format.clock(secs);
        recordingCaption = Loc.f("home.recordingTo", System.IO.Path.GetFileName(string.IsNullOrEmpty(last.recordingPath) ? Paths.recordingsDirectory(shell.config) : last.recordingPath));
    }

    async Task clip(object? parameter)
    {
        var seconds = parameter is string s && int.TryParse(s, out var v) ? v : parameter is int i ? i : 120;
        busyClip = seconds;
        try
        {
            await shell.core.clip(seconds);
        }
        finally
        {
            busyClip = 0;
        }
    }

    async Task toggleRecording()
    {
        if (recording)
        {
            await shell.core.stopRecording();
            recording = false;
        }
        else
        {
            await shell.core.startRecording();
            recording = true;
            statusAt = DateTime.UtcNow;
            if (last is not null)
            {
                last.recording = true;
                last.recordingSeconds = 0;
            }
            tick();
        }
    }
}
