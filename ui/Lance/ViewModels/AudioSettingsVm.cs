using System.Collections.Concurrent;
using System.Collections.ObjectModel;
using System.IO;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using Lance.Models;
using Lance.Services;
using Wpf.Ui.Controls;

namespace Lance.ViewModels;

public static class AppIcons
{
    static readonly ConcurrentDictionary<string, ImageSource?> cache = new(StringComparer.OrdinalIgnoreCase);

    public static ImageSource? get(string exePath)
    {
        if (string.IsNullOrWhiteSpace(exePath)) return null;
        return cache.GetOrAdd(exePath, load);
    }

    static ImageSource? load(string exePath)
    {
        try
        {
            if (!File.Exists(exePath)) return null;
            var info = new ShFileInfo();
            var r = shGetFileInfo(exePath, 0, ref info, (uint)Marshal.SizeOf<ShFileInfo>(), 0x100);
            if (r == IntPtr.Zero || info.hIcon == IntPtr.Zero) return null;
            try
            {
                var src = Imaging.CreateBitmapSourceFromHIcon(info.hIcon, Int32Rect.Empty, BitmapSizeOptions.FromEmptyOptions());
                src.Freeze();
                return src;
            }
            finally
            {
                destroyIcon(info.hIcon);
            }
        }
        catch (Exception)
        {
            return null;
        }
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct ShFileInfo
    {
        public IntPtr hIcon;
        public int iIcon;
        public uint dwAttributes;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)] public string szDisplayName;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 80)] public string szTypeName;
    }

    [DllImport("shell32.dll", EntryPoint = "SHGetFileInfoW", CharSet = CharSet.Unicode)]
    static extern IntPtr shGetFileInfo(string path, uint attributes, ref ShFileInfo info, uint size, uint flags);

    [DllImport("user32.dll", EntryPoint = "DestroyIcon")]
    static extern bool destroyIcon(IntPtr icon);
}

public sealed class DeviceOption
{
    public string? id { get; init; }
    public string name { get; init; } = "";
}

public sealed class SourceVm : Observable
{
    readonly TrackSettingsVm track;
    bool syncing;

    public SourceVm(TrackSettingsVm track, AudioSource source)
    {
        this.track = track;
        this.source = source;
        removeCommand = new Command(() => track.removeSource(this));
    }

    public AudioSource source { get; }
    public ICommand removeCommand { get; }

    public SymbolRegular icon => source switch
    {
        SystemOutputSource => SymbolRegular.Speaker224,
        MicrophoneSource => SymbolRegular.Mic24,
        AppSource => SymbolRegular.WindowApps24,
        _ => SymbolRegular.Apps24
    };

    public ImageSource? appIcon => source is AppSource a ? AppIcons.get(track.owner.appPath(a.exeName)) : null;
    public bool hasAppIcon => appIcon is not null;

    public void raiseIcon()
    {
        raise(nameof(appIcon));
        raise(nameof(hasAppIcon));
    }

    public string title => source switch
    {
        SystemOutputSource => Loc.t("audio.source.system"),
        MicrophoneSource => Loc.t("audio.source.mic"),
        AppSource a => a.displayName.Length > 0 ? a.displayName : a.exeName,
        _ => Loc.t("audio.source.others")
    };

    public string subtitle => source switch
    {
        SystemOutputSource => Loc.t("audio.source.system.desc"),
        MicrophoneSource => Loc.t("audio.source.mic.desc"),
        AppSource a => a.exeName,
        _ => Loc.t("audio.source.others.desc")
    };

    public bool hasDevice => source is SystemOutputSource or MicrophoneSource;
    public List<DeviceOption> deviceOptions { get; private set => set(ref field, value); } = [new DeviceOption { id = null, name = Loc.t("common.windowsDefault") }];

    public DeviceOption? selectedDevice
    {
        get;
        set
        {
            if (value is null || !set(ref field, value) || syncing) return;
            if (source is SystemOutputSource s) s.deviceId = value.id;
            if (source is MicrophoneSource m) m.deviceId = value.id;
            track.owner.changed();
        }
    }

    public void setDevices(List<AudioDeviceInfo> devices)
    {
        if (!hasDevice) return;
        syncing = true;
        var flow = source is MicrophoneSource ? DeviceFlow.Capture : DeviceFlow.Render;
        var options = new List<DeviceOption> { new() { id = null, name = Loc.t("common.windowsDefault") } };
        options.AddRange(devices.Where(d => d.flow == flow).Select(d => new DeviceOption { id = d.id, name = d.name }));
        deviceOptions = options;
        var current = source is SystemOutputSource s ? s.deviceId : (source as MicrophoneSource)?.deviceId;
        selectedDevice = options.FirstOrDefault(o => o.id == current) ?? options[0];
        syncing = false;
    }

    public double gainDb
    {
        get => Math.Round(20 * Math.Log10(Math.Max(0.0001, source.gain)), 1);
        set
        {
            var g = (float)Math.Pow(10, Math.Clamp(value, -30, 12) / 20);
            if (Math.Abs(g - source.gain) < 0.0005) return;
            source.gain = g;
            raise(nameof(gainDb));
            raise(nameof(gainText));
            track.owner.changed();
        }
    }

    public string gainText => Format.db(gainDb);
}

public sealed class TrackSettingsVm : Observable
{
    public readonly AudioSettingsVm owner;
    public readonly TrackConfig config;

    public TrackSettingsVm(AudioSettingsVm owner, TrackConfig config)
    {
        this.owner = owner;
        this.config = config;
        foreach (var s in config.sources) sources.Add(new SourceVm(this, s));
        removeCommand = new Command(() => owner.removeTrack(this), () => owner.tracks.Count > 1);
        upCommand = new Command(() => owner.move(this, -1), () => owner.tracks.IndexOf(this) > 0);
        downCommand = new Command(() => owner.move(this, 1), () => owner.tracks.IndexOf(this) < owner.tracks.Count - 1);
        addSystemCommand = new Command(() => addSource(new SystemOutputSource { gain = 1 }));
        addMicCommand = new Command(() => addSource(new MicrophoneSource { gain = 1 }));
        addOthersCommand = new Command(() => addSource(new OtherAppsSource { gain = 1 }), () => !config.sources.OfType<OtherAppsSource>().Any());
        addAppCommand = new AsyncCommand(addApp);
    }

    public ObservableCollection<SourceVm> sources { get; } = new();
    public ICommand removeCommand { get; }
    public ICommand upCommand { get; }
    public ICommand downCommand { get; }
    public ICommand addSystemCommand { get; }
    public ICommand addMicCommand { get; }
    public ICommand addOthersCommand { get; }
    public ICommand addAppCommand { get; }
    public string number => Loc.f("tracks.numbered", owner.tracks.IndexOf(this) + 1);
    public bool isEmpty => sources.Count == 0;
    public double level { get; set => set(ref field, value); } = -100;
    public double peak { get; set => set(ref field, value); } = -100;
    public string activeText { get; set => set(ref field, value); } = "";

    public string name
    {
        get => config.name;
        set
        {
            if (config.name == value) return;
            config.name = value;
            raise(nameof(name));
            owner.changed();
        }
    }

    public void raiseNumber()
    {
        raise(nameof(number));
        CommandManager.InvalidateRequerySuggested();
    }

    void addSource(AudioSource s)
    {
        config.sources.Add(s);
        var vm = new SourceVm(this, s);
        vm.setDevices(owner.devices);
        sources.Add(vm);
        raise(nameof(isEmpty));
        owner.changed();
    }

    async Task addApp()
    {
        var picker = new AppPickerVm(owner.settings.core);
        _ = picker.load();
        if (!await owner.settings.shellVm.showDialog(picker) || picker.chosen is null) return;
        owner.rememberApp(picker.chosen);
        addSource(new AppSource { exeName = picker.chosen.exeName, displayName = picker.chosen.displayName, gain = 1 });
    }

    public void removeSource(SourceVm s)
    {
        config.sources.Remove(s.source);
        sources.Remove(s);
        raise(nameof(isEmpty));
        owner.changed();
    }
}

public sealed class AudioSettingsVm : Observable
{
    public readonly SettingsViewModel settings;
    readonly Config c;
    readonly Dictionary<string, string> appPaths = new(StringComparer.OrdinalIgnoreCase);
    public const int maxTracks = 8;

    public AudioSettingsVm(SettingsViewModel settings, Config c)
    {
        this.settings = settings;
        this.c = c;
        foreach (var t in c.audio.tracks) tracks.Add(new TrackSettingsVm(this, t));
        addTrackCommand = new Command(addTrack, () => tracks.Count < maxTracks);
        _ = loadApps();
    }

    public ObservableCollection<TrackSettingsVm> tracks { get; } = new();
    public ICommand addTrackCommand { get; }
    public List<AudioDeviceInfo> devices { get; private set; } = new();
    public string countText => Loc.f("audio.count", tracks.Count, maxTracks);

    public void changed()
    {
        raise(nameof(countText));
        settings.changed();
    }

    public string appPath(string exe) => appPaths.TryGetValue(exe, out var p) ? p : "";

    public void rememberApp(AudioAppInfo app)
    {
        if (app.exePath.Length > 0) appPaths[app.exeName] = app.exePath;
    }

    async Task loadApps()
    {
        try
        {
            var apps = await settings.core.listAudioApps();
            foreach (var a in apps) rememberApp(a);
            foreach (var t in tracks)
            {
                foreach (var s in t.sources) s.raiseIcon();
            }
        }
        catch (Exception)
        {
        }
    }

    public void setDevices(List<AudioDeviceInfo> list)
    {
        devices = list;
        foreach (var t in tracks)
        {
            foreach (var s in t.sources) s.setDevices(list);
        }
    }

    public void onLevels(Levels levels)
    {
        foreach (var l in levels.tracks)
        {
            var t = tracks.FirstOrDefault(x => x.config.id == l.trackId);
            if (t is null) continue;
            var db = float.IsFinite(l.peakDb) ? l.peakDb : -100;
            t.level = Math.Max(db, t.level - 3);
            t.peak = db > t.peak ? db : Math.Max(-100, t.peak - 1);
        }
    }

    void addTrack()
    {
        if (tracks.Count >= maxTracks) return;
        var id = "track" + Guid.NewGuid().ToString("N")[..6];
        var config = new TrackConfig { id = id, name = Loc.f("tracks.numbered", tracks.Count + 1), sources = [] };
        c.audio.tracks.Add(config);
        tracks.Add(new TrackSettingsVm(this, config));
        renumber();
        changed();
    }

    public void removeTrack(TrackSettingsVm t)
    {
        if (tracks.Count <= 1) return;
        c.audio.tracks.Remove(t.config);
        tracks.Remove(t);
        renumber();
        changed();
    }

    public void move(TrackSettingsVm t, int delta)
    {
        var i = tracks.IndexOf(t);
        var j = i + delta;
        if (i < 0 || j < 0 || j >= tracks.Count) return;
        tracks.Move(i, j);
        c.audio.tracks.RemoveAt(i);
        c.audio.tracks.Insert(j, t.config);
        renumber();
        changed();
    }

    void renumber()
    {
        foreach (var t in tracks) t.raiseNumber();
    }
}

public sealed class AppOptionVm(AudioAppInfo info) : Observable
{
    public AudioAppInfo info { get; } = info;
    public string displayName => info.displayName.Length > 0 ? info.displayName : info.exeName;
    public string exeName => info.exeName;
    public bool active => info.active;
    public ImageSource? icon => AppIcons.get(info.exePath);
    public bool hasIcon => icon is not null;
    public string stateText => Loc.t(info.active ? "appPicker.playing" : "appPicker.running");
}

public sealed class AppPickerVm : DialogVm
{
    readonly Core.ICoreClient core;

    public AppPickerVm(Core.ICoreClient core)
    {
        this.core = core;
        confirmCommand = new Command(confirm, () => selected is not null || manualExe.Trim().Length > 0);
        refreshCommand = new AsyncCommand(load);
    }

    public ObservableCollection<AppOptionVm> apps { get; } = new();
    public ICommand confirmCommand { get; }
    public ICommand refreshCommand { get; }
    public AppOptionVm? selected { get; set => set(ref field, value); }
    public string manualExe { get; set => set(ref field, value); } = "";
    public bool loading { get; private set => set(ref field, value); }
    public bool isEmpty { get; private set => set(ref field, value); }
    public AudioAppInfo? chosen { get; private set; }

    static readonly HashSet<string> ownExes = new(StringComparer.OrdinalIgnoreCase) { "Lance.exe", "lance-core.exe" };

    public async Task load()
    {
        loading = true;
        try
        {
            var list = await core.listAudioApps();
            apps.Clear();
            foreach (var a in list.Where(a => !ownExes.Contains(a.exeName)).GroupBy(a => a.exeName, StringComparer.OrdinalIgnoreCase).Select(g => g.OrderByDescending(x => x.active).First()).OrderByDescending(a => a.active).ThenBy(a => a.displayName)) apps.Add(new AppOptionVm(a));
        }
        catch (Exception ex)
        {
            Toasts.error(ex.Message);
        }
        finally
        {
            loading = false;
            isEmpty = apps.Count == 0;
        }
    }

    void confirm()
    {
        var exe = manualExe.Trim();
        if (exe.Length > 0)
        {
            if (!exe.EndsWith(".exe", StringComparison.OrdinalIgnoreCase)) exe += ".exe";
            chosen = new AudioAppInfo { exeName = Path.GetFileName(exe), displayName = Path.GetFileNameWithoutExtension(exe) };
        }
        else
        {
            chosen = selected?.info;
        }
        close(chosen is not null);
    }
}
