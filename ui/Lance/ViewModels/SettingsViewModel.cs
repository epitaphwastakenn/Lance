using System.Collections.ObjectModel;
using System.IO;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Windows.Input;
using System.Windows.Threading;
using Lance.Core;
using Lance.Models;
using Lance.Services;
using Wpf.Ui.Controls;

namespace Lance.ViewModels;

public enum SettingsSection { Video, Buffer, Audio, Hotkeys, Voice, Appearance, General }

public sealed class Choice : Observable
{
    readonly Action<Choice> pick;

    public Choice(string label, object value, Action<Choice> pick, string? detail = null, SymbolRegular icon = SymbolRegular.Empty)
    {
        this.label = label;
        this.value = value;
        this.pick = pick;
        this.detail = detail;
        this.icon = icon;
    }

    public string label { get; set => set(ref field, value); }
    public object value { get; }
    public string? detail { get; set => set(ref field, value); }
    public SymbolRegular icon { get; }

    bool isOn;

    public bool isChecked
    {
        get => isOn;
        set
        {
            if (value && !isOn) pick(this);
            else if (!value && isOn) raise(nameof(isChecked));
        }
    }

    internal void sync(bool v)
    {
        if (isOn == v) return;
        isOn = v;
        raise(nameof(isChecked));
    }
}

public sealed class ChoiceGroup : Observable
{
    readonly Action<object> onChange;

    public ChoiceGroup(IEnumerable<(string label, object value, string? detail)> options, object current, Action<object> onChange, IEnumerable<SymbolRegular>? icons = null)
    {
        this.onChange = onChange;
        var iconList = icons?.ToList();
        items = options.Select((o, i) => new Choice(o.label, o.value, c => select(c, true), o.detail, iconList is not null && i < iconList.Count ? iconList[i] : SymbolRegular.Empty)).ToList();
        set(current);
    }

    public List<Choice> items { get; }
    public object? value { get; private set => set(ref field, value); }

    public void set(object v)
    {
        var match = items.FirstOrDefault(c => Equals(c.value, v)) ?? items.LastOrDefault(c => c.value is "custom");
        if (match is not null) select(match, false);
    }

    void select(Choice c, bool notify)
    {
        foreach (var i in items) i.sync(ReferenceEquals(i, c));
        value = c.value;
        if (notify) onChange(c.value);
    }
}

public sealed class SettingsViewModel : Observable
{
    readonly ShellViewModel shell;
    readonly DispatcherTimer saveTimer = new() { Interval = TimeSpan.FromMilliseconds(700) };
    bool loading;
    bool saving;
    bool pendingSave;
    bool listsLoaded;
    Config? origin;
    Config? latest;
    bool externalSeen;
    bool relocalizePending;
    string saveKey = "settings.autoSave";
    object?[] saveArgs = [];
    string? saveRaw;
    static readonly string[] sectionKeys = ["settings.section.video", "settings.section.buffer", "settings.section.audio", "settings.section.hotkeys", "settings.section.voice", "settings.appearance", "settings.section.general"];

    public SettingsViewModel(ShellViewModel shell)
    {
        this.shell = shell;
        saveTimer.Tick += (_, _) => { saveTimer.Stop(); _ = save(); };
        shell.core.levelsReceived += onLevels;
        shell.core.voiceHeard += h => voice?.onHeard(h);
        shell.core.errorReceived += e => hotkeys?.onCoreError(e);
        SettingsSection[] order = [SettingsSection.Video, SettingsSection.Buffer, SettingsSection.Audio, SettingsSection.Hotkeys, SettingsSection.Voice, SettingsSection.Appearance, SettingsSection.General];
        sections = order.Select((s, i) => new Choice(Loc.t(sectionKeys[i]), s, c => section = (SettingsSection)c.value)).ToList();
        section = SettingsSection.Video;
        sections[0].sync(true);
        retryCommand = new AsyncCommand(save);
        prefs = new UiPrefsVm(shell);
    }

    public ShellViewModel shellVm => shell;
    public ICoreClient core => shell.core;
    public List<Choice> sections { get; }
    public ICommand retryCommand { get; }
    public Config? working { get; private set; }
    public bool hasConfig
    {
        get;
        private set
        {
            if (set(ref field, value)) raise(nameof(showLoading));
        }
    }

    public bool showLoading => !hasConfig && section != SettingsSection.Appearance;
    public UiPrefsVm prefs { get; }
    public VideoSettingsVm? video { get; private set => set(ref field, value); }
    public BufferSettingsVm? buffer { get; private set => set(ref field, value); }
    public AudioSettingsVm? audio { get; private set => set(ref field, value); }
    public HotkeysVm? hotkeys { get; private set => set(ref field, value); }
    public VoiceSettingsVm? voice { get; private set => set(ref field, value); }
    public GeneralSettingsVm? general { get; private set => set(ref field, value); }
    public List<MonitorInfo> monitors { get; private set; } = new();
    public List<AudioDeviceInfo> devices { get; private set; } = new();
    public string saveText => saveRaw ?? Loc.f(saveKey, saveArgs);
    public int saveKind { get; private set { set(ref field, value); raise(nameof(saveOk)); raise(nameof(saveBusy)); raise(nameof(saveFailed)); } }
    public bool saveOk => saveKind == 0;
    public bool saveBusy => saveKind == 1;
    public bool saveFailed => saveKind == 2;

    public SettingsSection section
    {
        get;
        set
        {
            if (!set(ref field, value)) return;
            foreach (var s in sections) s.sync(Equals(s.value, value));
            if (voice is not null && value != SettingsSection.Voice) voice.testing = false;
            raise(nameof(isVideo));
            raise(nameof(isBuffer));
            raise(nameof(isAudio));
            raise(nameof(isHotkeys));
            raise(nameof(isVoice));
            raise(nameof(isAppearance));
            raise(nameof(isGeneral));
            raise(nameof(showLoading));
            shell.updateSubscription();
        }
    }

    public bool isVideo => section == SettingsSection.Video;
    public bool isBuffer => section == SettingsSection.Buffer;
    public bool isAudio => section == SettingsSection.Audio;
    public bool isHotkeys => section == SettingsSection.Hotkeys;
    public bool isVoice => section == SettingsSection.Voice;
    public bool isAppearance => section == SettingsSection.Appearance;
    public bool isGeneral => section == SettingsSection.General;

    public bool hasPendingSave => saving || pendingSave || saveTimer.IsEnabled;

    void setSaveText(string key, params object?[] args)
    {
        saveRaw = null;
        saveKey = key;
        saveArgs = args;
        raise(nameof(saveText));
    }

    void setSaveError(string message)
    {
        saveRaw = message;
        raise(nameof(saveText));
    }

    public void relocalize()
    {
        for (var i = 0; i < sections.Count; i++) sections[i].label = Loc.t(sectionKeys[i]);
        raise(nameof(saveText));
        if (working is null) return;
        if (hasPendingSave)
        {
            relocalizePending = true;
            return;
        }
        rebuild();
    }

    void rebuild()
    {
        relocalizePending = false;
        if (working is null) return;
        var previousVoice = voice;
        var previousHotkeys = hotkeys;
        loading = true;
        build(working);
        loading = false;
        voice!.carryFrom(previousVoice);
        hotkeys!.carryFrom(previousHotkeys);
        if (monitors.Count > 0) video!.setMonitors(monitors);
        if (devices.Count > 0) applyDevices();
        _ = loadLists();
    }

    void build(Config c)
    {
        video = new VideoSettingsVm(this, c);
        buffer = new BufferSettingsVm(this, c);
        audio = new AudioSettingsVm(this, c);
        hotkeys = new HotkeysVm(this, c);
        voice = new VoiceSettingsVm(this, c);
        general = new GeneralSettingsVm(this, c);
    }

    public bool setLanguage(string language)
    {
        if (working is null) return false;
        if (working.general.language == language) return true;
        working.general.language = language;
        changed();
        saveNow();
        return true;
    }

    public bool skipVersion(string version)
    {
        if (working is null) return false;
        if (working.updates.skipVersion != version)
        {
            working.updates.skipVersion = version;
            changed();
            saveNow();
        }
        return true;
    }

    public void saveNow()
    {
        if (working is null) return;
        saveTimer.Stop();
        _ = save();
    }

    public void onConfig(Config c)
    {
        if (saving || pendingSave || saveTimer.IsEnabled)
        {
            latest = c.clone();
            externalSeen = true;
            return;
        }
        if (working is not null && JsonSerializer.Serialize(working, Json.options) == JsonSerializer.Serialize(c, Json.options)) return;
        load(c.clone());
    }

    public async Task flush()
    {
        var deadline = DateTime.UtcNow.AddSeconds(3);
        while (hasPendingSave && DateTime.UtcNow < deadline)
        {
            if (!saving)
            {
                saveTimer.Stop();
                await save();
            }
            else
            {
                await Task.Delay(40);
            }
        }
    }

    List<HotkeyBinding> sendableHotkeys(Config sent)
    {
        var list = new List<HotkeyBinding>();
        for (var i = 0; i < working!.hotkeys.Count && i < sent.hotkeys.Count; i++)
        {
            if (hotkeys!.sendable(working.hotkeys[i])) list.Add(sent.hotkeys[i]);
            else if (lastSaved?.hotkeys.FirstOrDefault(h => h.id == working.hotkeys[i].id) is { } old) list.Add(old);
        }
        return list.GroupBy(h => HotkeysVm.normalize(h.keys), StringComparer.OrdinalIgnoreCase).Select(g => g.First()).ToList();
    }

    Config? lastSaved;

    void load(Config c)
    {
        var wasTesting = voice?.testing == true;
        loading = true;
        working = c;
        lastSaved = c.clone();
        origin = c.clone();
        latest = null;
        externalSeen = false;
        relocalizePending = false;
        build(c);
        hasConfig = true;
        loading = false;
        if (wasTesting) voice!.testing = true;
        if (monitors.Count > 0) video!.setMonitors(monitors);
        if (devices.Count > 0) applyDevices();
    }

    public void onShown()
    {
        if (!listsLoaded) _ = loadLists();
    }

    public async Task loadLists()
    {
        if (!shell.isConnected) return;
        try
        {
            monitors = await core.listMonitors();
            video?.setMonitors(monitors);
            devices = await core.listAudioDevices();
            applyDevices();
            listsLoaded = true;
        }
        catch (Exception ex)
        {
            Log.write("listas: " + ex.Message);
        }
    }

    void applyDevices()
    {
        audio?.setDevices(devices);
        voice?.setDevices(devices);
    }

    void onLevels(Levels levels)
    {
        if (shell.currentPage != this || section != SettingsSection.Audio) return;
        audio?.onLevels(levels);
    }

    public void changed()
    {
        if (loading || working is null) return;
        pendingSave = true;
        saveKind = 1;
        setSaveText("settings.saving");
        saveTimer.Stop();
        saveTimer.Start();
    }

    void acceptSaved(Config saved)
    {
        origin = saved.clone();
        if (latest is not null && JsonSerializer.Serialize(latest, Json.options) != JsonSerializer.Serialize(saved, Json.options)) return;
        latest = null;
        externalSeen = false;
    }

    public async Task save()
    {
        if (working is null) return;
        if (saving)
        {
            pendingSave = true;
            saveTimer.Start();
            return;
        }
        saving = true;
        pendingSave = false;
        saveKind = 1;
        setSaveText("settings.saving");
        try
        {
            var merged = externalSeen && origin is not null && latest is not null;
            var sent = merged ? ConfigMerge.merge(origin!, working, latest!) : working.clone();
            if (hotkeys is { hasUnsaved: true }) sent.hotkeys = sendableHotkeys(sent);
            var saved = await core.setConfig(sent);
            lastSaved = saved?.clone();
            if (merged && saved is not null) latest = saved.clone();
            else if (saved is not null) acceptSaved(saved);
            saveKind = 0;
            if (hotkeys is { hasUnsaved: true }) setSaveText("settings.savedExceptHotkeys");
            else setSaveText("settings.savedAt", DateTime.Now.ToString("HH:mm"));
            if (!pendingSave && saved is not null)
            {
                var a = JsonSerializer.Serialize(saved, Json.options);
                var b = JsonSerializer.Serialize(working, Json.options);
                if (a != b && (merged || JsonSerializer.Serialize(sent, Json.options) == b)) load(saved.clone());
            }
            shell.home.onConfig(working);
        }
        catch (Exception ex)
        {
            saveKind = 2;
            setSaveError(Loc.error(ex));
            Log.write("setConfig recusado: " + ex.Message);
        }
        finally
        {
            saving = false;
        }
        if (relocalizePending && !hasPendingSave) rebuild();
    }
}

public static class ConfigMerge
{
    public static Config merge(Config origin, Config mine, Config theirs)
    {
        var o = JsonSerializer.SerializeToNode(origin, Json.options);
        var m = JsonSerializer.SerializeToNode(mine, Json.options);
        var t = JsonSerializer.SerializeToNode(theirs, Json.options);
        var r = mergeNode(o, m, t);
        return r.Deserialize<Config>(Json.options) ?? mine.clone();
    }

    static JsonNode? mergeNode(JsonNode? o, JsonNode? m, JsonNode? t)
    {
        if (JsonNode.DeepEquals(m, o)) return t?.DeepClone();
        if (JsonNode.DeepEquals(t, o)) return m?.DeepClone();
        if (o is JsonObject oo && m is JsonObject mo && t is JsonObject to)
        {
            var r = new JsonObject();
            foreach (var key in mo.Select(k => k.Key).Union(to.Select(k => k.Key)))
            {
                r[key] = mergeNode(oo[key], mo[key], to[key]);
            }
            return r;
        }
        return m?.DeepClone();
    }
}

public sealed class MonitorOption
{
    public string id { get; init; } = "";
    public string title { get; init; } = "";
    public string detail { get; init; } = "";
}

public sealed class VideoSettingsVm : Observable
{
    readonly SettingsViewModel owner;
    readonly VideoConfig v;
    static readonly int[] qualityPresets = [35_000, 50_000, 80_000];
    bool syncing;

    public VideoSettingsVm(SettingsViewModel owner, Config c)
    {
        this.owner = owner;
        v = c.video;
        var rates = new List<int> { 30, 60, 120, 144 };
        if (v.fps > 0 && !rates.Contains(v.fps)) rates.Add(v.fps);
        rates.Sort();
        fps = new ChoiceGroup(rates.Select(x => (x.ToString(), (object)x, (string?)null)), v.fps, x => { v.fps = (int)x; owner.changed(); raise(nameof(estimate)); raise(nameof(fpsHint)); });
        var heights = new List<int> { 1080, 720 };
        if (v.outputHeight > 0 && !heights.Contains(v.outputHeight)) heights.Add(v.outputHeight);
        heights.Sort((x, y) => y.CompareTo(x));
        resolution = new ChoiceGroup(heights.Select(x => ($"{x}p", (object)x, (string?)null)).Prepend((Loc.t("video.native"), 0, null)), v.outputHeight, x => { v.outputHeight = (int)x; owner.changed(); });
        codec = new ChoiceGroup([("H.264", VideoCodec.H264, Loc.t("video.codec.h264")), ("HEVC", VideoCodec.Hevc, Loc.t("video.codec.hevc")), ("AV1", VideoCodec.Av1, Loc.t("video.codec.av1"))], v.codec, x => { v.codec = (VideoCodec)x; owner.changed(); });
        var preset = qualityPresets.Contains(v.rateControl.bitrateKbps) && v.rateControl.mode == RateControlMode.Vbr ? (object)v.rateControl.bitrateKbps : "custom";
        quality = new ChoiceGroup([(Loc.t("video.quality.balanced"), 35_000, "35 Mbps"), (Loc.t("video.quality.high"), 50_000, "50 Mbps"), (Loc.t("video.quality.max"), 80_000, "80 Mbps"), (Loc.t("video.quality.custom"), "custom", null)], preset, onQuality);
        captureMethod = new ChoiceGroup([(Loc.t("video.method.auto"), CaptureMethod.Auto, Loc.t("video.method.auto.desc")), ("Windows Graphics Capture", CaptureMethod.Wgc, Loc.t("video.method.wgc.desc")), ("Desktop Duplication", CaptureMethod.Duplication, Loc.t("video.method.dup.desc"))], v.captureMethod, x => { v.captureMethod = (CaptureMethod)x; owner.changed(); raise(nameof(cursorHint)); });
        monitorOptions = [primaryOption()];
        if (v.monitorId.Length > 0) monitorOptions.Add(new MonitorOption { id = v.monitorId, title = v.monitorId, detail = "" });
        syncing = true;
        selectedMonitor = monitorOptions.Last();
        syncing = false;
    }

    public ChoiceGroup fps { get; }
    public ChoiceGroup resolution { get; }
    public ChoiceGroup codec { get; }
    public ChoiceGroup quality { get; }
    public ChoiceGroup captureMethod { get; }
    public List<MonitorOption> monitorOptions { get; private set => set(ref field, value); }

    public MonitorOption? selectedMonitor
    {
        get;
        set
        {
            if (value is null || !set(ref field, value) || syncing) return;
            v.monitorId = value.id;
            owner.changed();
        }
    }

    static MonitorOption primaryOption() => new() { id = "", title = Loc.t("video.primary"), detail = Loc.t("video.primary.detail") };

    static string monitorTitle(MonitorInfo m)
    {
        var name = m.name.Length > 0 ? m.name : m.id;
        return m.primary ? Loc.f("video.primarySuffix", name) : name;
    }

    public void setMonitors(List<MonitorInfo> list)
    {
        syncing = true;
        var options = new List<MonitorOption> { primaryOption() };
        options.AddRange(list.Select(m => new MonitorOption { id = m.id, title = monitorTitle(m), detail = $"{Format.resolution(m.width, m.height)}, {Format.hz(m.refreshHz)}" }));
        if (v.monitorId.Length > 0 && options.All(o => o.id != v.monitorId)) options.Add(new MonitorOption { id = v.monitorId, title = Loc.f("video.disconnected", v.monitorId), detail = Loc.t("video.disconnected.detail") });
        monitorOptions = options;
        selectedMonitor = options.FirstOrDefault(o => o.id == v.monitorId) ?? options[0];
        var current = list.FirstOrDefault(m => m.id == v.monitorId) ?? list.FirstOrDefault(m => m.primary);
        if (current is not null) resolution.items[0].detail = Format.resolution(current.width, current.height);
        syncing = false;
    }

    void onQuality(object x)
    {
        if (x is int kbps)
        {
            v.rateControl.mode = RateControlMode.Vbr;
            v.rateControl.bitrateKbps = kbps;
            v.rateControl.maxBitrateKbps = kbps * 3 / 2;
        }
        raise(nameof(isCustom));
        raise(nameof(customMbps));
        raise(nameof(estimate));
        owner.changed();
    }

    public bool isCustom => quality.value is "custom";

    public double customMbps
    {
        get => Math.Round(v.rateControl.bitrateKbps / 1000.0);
        set
        {
            var kbps = (int)Math.Clamp(Math.Round(value) * 1000, 5_000, 200_000);
            if (kbps == v.rateControl.bitrateKbps) return;
            v.rateControl.mode = RateControlMode.Vbr;
            v.rateControl.bitrateKbps = kbps;
            v.rateControl.maxBitrateKbps = kbps * 3 / 2;
            raise(nameof(customMbps));
            raise(nameof(estimate));
            owner.changed();
        }
    }

    public string estimate => Loc.f("video.estimate", Format.size((long)(v.rateControl.bitrateKbps * 125.0 * 60)));

    public string fpsHint => v.fps switch
    {
        <= 30 => Loc.t("video.fps.30"),
        <= 60 => Loc.t("video.fps.60"),
        _ => Loc.t("video.fps.high")
    };

    public string cursorHint => v.captureMethod == CaptureMethod.Duplication ? Loc.t("video.cursor.dup") : Loc.t("video.cursor.hint");

    public bool captureCursor
    {
        get => v.captureCursor;
        set
        {
            if (v.captureCursor == value) return;
            v.captureCursor = value;
            raise(nameof(captureCursor));
            raise(nameof(cursorHint));
            owner.changed();
        }
    }
}

public sealed class BufferSettingsVm : Observable
{
    readonly SettingsViewModel owner;
    readonly Config c;

    public BufferSettingsVm(SettingsViewModel owner, Config c)
    {
        this.owner = owner;
        this.c = c;
        var minutes = c.buffer.seconds / 60.0;
        object current = c.buffer.seconds % 60 == 0 && new[] { 2, 5, 10, 20, 30 }.Contains((int)minutes) ? (int)minutes : "custom";
        duration = new ChoiceGroup([("2 min", 2, null), ("5 min", 5, null), ("10 min", 10, null), ("20 min", 20, null), ("30 min", 30, null), (Loc.t("buffer.otherLength"), "custom", null)], current, x =>
        {
            if (x is int m) c.buffer.seconds = m * 60;
            raiseAll();
            owner.changed();
        });
        storage = new ChoiceGroup([(Loc.t("buffer.disk"), BufferStorage.Disk, Loc.t("buffer.disk.desc")), (Loc.t("buffer.memory"), BufferStorage.Memory, Loc.t("buffer.memory.desc"))], c.buffer.storage, x => { c.buffer.storage = (BufferStorage)x; raiseAll(); owner.changed(); });
        chooseCommand = new Command(choose);
        resetCommand = new Command(() => { c.buffer.directory = ""; raiseAll(); owner.changed(); });
    }

    public ChoiceGroup duration { get; }
    public ChoiceGroup storage { get; }
    public ICommand chooseCommand { get; }
    public ICommand resetCommand { get; }

    public bool enabled
    {
        get => c.buffer.enabled;
        set
        {
            if (c.buffer.enabled == value) return;
            c.buffer.enabled = value;
            raise(nameof(enabled));
            owner.changed();
        }
    }

    public bool isCustom => duration.value is "custom";
    public bool isDisk => c.buffer.storage == BufferStorage.Disk;

    public double customMinutes
    {
        get => Math.Round(c.buffer.seconds / 60.0);
        set
        {
            var s = (int)Math.Clamp(Math.Round(value), 1, 60) * 60;
            if (s == c.buffer.seconds) return;
            c.buffer.seconds = s;
            raiseAll();
            owner.changed();
        }
    }

    public string directoryText => string.IsNullOrWhiteSpace(c.buffer.directory) ? Paths.defaultBuffer : c.buffer.directory;
    public bool isDefaultDirectory => string.IsNullOrWhiteSpace(c.buffer.directory);

    public long estimateBytes => (long)((c.video.rateControl.bitrateKbps + c.audio.bitrateKbps * Math.Max(1, c.audio.tracks.Count)) * 125.0 * c.buffer.seconds);

    public string estimate => Loc.f(c.buffer.storage == BufferStorage.Disk ? "buffer.estimate.disk" : "buffer.estimate.memory", Format.size(estimateBytes));

    public string estimateDetail => Loc.f("buffer.estimateDetail", Format.spanLong(c.buffer.seconds), c.video.rateControl.bitrateKbps / 1000, Loc.plural("plural.audioTrack", c.audio.tracks.Count));

    public string freeSpace
    {
        get
        {
            try
            {
                var root = Path.GetPathRoot(directoryText);
                if (string.IsNullOrEmpty(root)) return "";
                var d = new DriveInfo(root);
                return Loc.f("buffer.free", Format.size(d.AvailableFreeSpace), root.TrimEnd('\\'));
            }
            catch (Exception)
            {
                return "";
            }
        }
    }

    void choose()
    {
        var dialog = new Microsoft.Win32.OpenFolderDialog { Title = Loc.t("buffer.folderTitle"), InitialDirectory = Directory.Exists(directoryText) ? directoryText : Paths.localData };
        if (dialog.ShowDialog() != true) return;
        c.buffer.directory = dialog.FolderName;
        raiseAll();
        owner.changed();
    }
}

public sealed class GeneralSettingsVm : Observable
{
    readonly SettingsViewModel owner;
    readonly Config c;

    public GeneralSettingsVm(SettingsViewModel owner, Config c)
    {
        this.owner = owner;
        this.c = c;
        chooseClipsCommand = new Command(() => choose(true));
        chooseRecordingsCommand = new Command(() => choose(false));
        openClipsCommand = new Command(() => ShellViewModel.showInFolder(Paths.ensure(clipsText)));
        openRecordingsCommand = new Command(() => ShellViewModel.showInFolder(Paths.ensure(recordingsText)));
        openLogsCommand = new Command(() => ShellViewModel.showInFolder(Paths.logs));
    }

    public ICommand chooseClipsCommand { get; }
    public ICommand chooseRecordingsCommand { get; }
    public ICommand openClipsCommand { get; }
    public ICommand openRecordingsCommand { get; }
    public ICommand openLogsCommand { get; }

    public bool startWithWindows
    {
        get => c.general.startWithWindows;
        set
        {
            if (c.general.startWithWindows == value) return;
            if (!owner.core.isMock && !StartupRegistry.set(value))
            {
                raise(nameof(startWithWindows));
                return;
            }
            c.general.startWithWindows = value;
            raise(nameof(startWithWindows));
            owner.changed();
        }
    }

    public bool playSounds
    {
        get => c.general.playSounds;
        set
        {
            if (c.general.playSounds == value) return;
            c.general.playSounds = value;
            raise(nameof(playSounds));
            owner.changed();
        }
    }

    public UpdateVm updates => owner.shellVm.updater;

    public bool checkUpdates
    {
        get => c.updates.check;
        set
        {
            if (c.updates.check == value) return;
            c.updates.check = value;
            raise(nameof(checkUpdates));
            owner.changed();
        }
    }

    public bool autoUpdates
    {
        get => c.updates.auto;
        set
        {
            if (c.updates.auto == value) return;
            c.updates.auto = value;
            raise(nameof(autoUpdates));
            owner.changed();
        }
    }

    public double soundVolume
    {
        get => Math.Round(c.general.soundVolume * 100);
        set
        {
            var v = (float)Math.Clamp(value / 100.0, 0, 1);
            if (Math.Abs(v - c.general.soundVolume) < 0.005) return;
            c.general.soundVolume = v;
            raise(nameof(soundVolume));
            raise(nameof(soundVolumeText));
            owner.changed();
        }
    }

    public string soundVolumeText => Format.percent(soundVolume.ToString("0", Loc.culture));
    public string clipsText => Paths.clipsDirectory(c);
    public string recordingsText => Paths.recordingsDirectory(c);
    public string coreText => CoreLocator.find() ?? Loc.t("general.coreMissing");
    public string ffmpegText => Ffmpeg.available ? Ffmpeg.ffmpeg : Loc.t("common.notFound");
    public string versionText => "Lance " + AppInfo.version;

    void choose(bool clips)
    {
        var current = clips ? clipsText : recordingsText;
        var dialog = new Microsoft.Win32.OpenFolderDialog { Title = Loc.t(clips ? "general.clipsFolderTitle" : "general.recordingsFolderTitle"), InitialDirectory = Directory.Exists(current) ? current : Paths.defaultClips };
        if (dialog.ShowDialog() != true) return;
        if (clips) c.output.clipsDirectory = dialog.FolderName;
        else c.output.recordingsDirectory = dialog.FolderName;
        raise(nameof(clipsText));
        raise(nameof(recordingsText));
        owner.changed();
    }
}

public static class StartupRegistry
{
    public const string runKey = @"Software\Microsoft\Windows\CurrentVersion\Run";
    public const string valueName = "Lance";

    public static string commandFor(string core) => "\"" + core + "\" --background";

    public static string? current()
    {
        try
        {
            using var key = Microsoft.Win32.Registry.CurrentUser.OpenSubKey(runKey, false);
            return key?.GetValue(valueName) as string;
        }
        catch (Exception)
        {
            return null;
        }
    }

    static bool sandboxed => !string.IsNullOrEmpty(Environment.GetEnvironmentVariable("LANCE_HOME"));

    public static bool set(bool on)
    {
        if (sandboxed)
        {
            Log.write("inicialização: ignorada com LANCE_HOME");
            return true;
        }
        try
        {
            using var key = Microsoft.Win32.Registry.CurrentUser.CreateSubKey(runKey, true);
            if (on)
            {
                var core = CoreLocator.find();
                if (core is null)
                {
                    Toasts.error(Loc.t("general.startup.coreMissing"));
                    return false;
                }
                key.SetValue(valueName, commandFor(core));
                Log.write("inicialização: " + commandFor(core));
            }
            else
            {
                key.DeleteValue(valueName, false);
                Log.write("inicialização: removida");
            }
            return true;
        }
        catch (Exception ex)
        {
            Toasts.error(Loc.f("general.startup.failed", ex.Message));
            return false;
        }
    }

    public static void repair(bool wanted)
    {
        if (!wanted || sandboxed) return;
        var core = CoreLocator.bundled();
        if (core is null) return;
        var expected = commandFor(core);
        if (string.Equals(current(), expected, StringComparison.OrdinalIgnoreCase)) return;
        set(true);
    }
}
