using System.Collections.ObjectModel;
using System.Collections.Specialized;
using System.IO;
using System.Windows;
using System.Windows.Input;
using System.Windows.Media;
using Lance.Models;
using Lance.Services;
using Trigger = Lance.Models.Trigger;
using Wpf.Ui.Controls;

namespace Lance.ViewModels;

public sealed class ClipItemVm : Observable
{
    bool thumbRequested;

    public ClipItemVm(ClipFile file)
    {
        this.file = file;
    }

    public ClipFile file { get; private set; }
    public string path => file.path;
    public string title => Format.isDefaultName(file.name) ? Format.friendlyDate(file.createdAt) : file.name;
    public string subtitle => Format.isDefaultName(file.name) ? Loc.t(file.isRecording ? "clips.kind.recording" : "clips.kind.clip") : Format.friendlyDate(file.createdAt);
    public string durationText => file.durationSeconds > 0 ? Format.clock(file.durationSeconds) : "";
    public string sizeText => Format.size(file.size);
    public bool isRecording => file.isRecording;

    public SymbolRegular triggerIcon => file.isRecording ? SymbolRegular.Record24 : file.trigger switch
    {
        Trigger.Voice => SymbolRegular.Mic24,
        Trigger.Hotkey => SymbolRegular.Keyboard24,
        Trigger.Tray => SymbolRegular.WindowApps24,
        _ => SymbolRegular.CursorClick24
    };

    public string triggerText => file.isRecording ? Loc.t("clips.kind.recording") : file.trigger switch
    {
        Trigger.Voice => Loc.t("clips.trigger.voice"),
        Trigger.Hotkey => Loc.t("clips.trigger.hotkey"),
        Trigger.Tray => Loc.t("clips.trigger.tray"),
        _ => Loc.t("clips.trigger.app")
    };

    public void relocalize()
    {
        raise(nameof(title));
        raise(nameof(subtitle));
        raise(nameof(triggerText));
        raise(nameof(sizeText));
    }

    public ImageSource? thumbnail
    {
        get
        {
            if (!thumbRequested)
            {
                thumbRequested = true;
                _ = loadThumb();
            }
            return field;
        }
        private set => set(ref field, value);
    }

    public bool hasThumbnail { get; private set => set(ref field, value); }

    async Task loadThumb()
    {
        var p = await Thumbnails.ensure(path);
        var img = await Task.Run(() => Thumbnails.load(p, 480));
        if (img is null) return;
        thumbnail = img;
        hasThumbnail = true;
    }

    public Task ensureThumbnail()
    {
        thumbRequested = true;
        return loadThumb();
    }

    public void update(ClipFile f)
    {
        var changed = f.size != file.size || f.lastWrite != file.lastWrite;
        file = f;
        raiseAll();
        if (changed)
        {
            thumbRequested = false;
            raise(nameof(thumbnail));
        }
    }

    public async Task probeIfNeeded()
    {
        if (file.durationSeconds > 0) return;
        try
        {
            var info = await MediaProbe.probe(path);
            file.durationSeconds = info.duration;
            raise(nameof(durationText));
        }
        catch (Exception)
        {
        }
    }
}

public enum ClipFilter { All, Clips, Recordings }

public sealed class ClipsViewModel : Observable
{
    readonly ShellViewModel shell;
    readonly Dictionary<string, ClipItemVm> byPath = new(StringComparer.OrdinalIgnoreCase);
    List<ClipItemVm> all = new();
    int refreshing;
    bool pending;

    public ClipsViewModel(ShellViewModel shell)
    {
        this.shell = shell;
        openCommand = new Command(p => { if (p is ClipItemVm c) shell.openClip(c.path); });
        showCommand = new Command(p => { if (p is ClipItemVm c) ShellViewModel.showInFolder(c.path); });
        renameCommand = new AsyncCommand(p => p is ClipItemVm c ? rename(c) : Task.CompletedTask);
        deleteCommand = new AsyncCommand(p => p is ClipItemVm c ? delete(c) : Task.CompletedTask);
        openFolderCommand = new Command(() => ShellViewModel.showInFolder(Paths.ensure(Paths.clipsDirectory(shell.config))));
    }

    public ObservableCollection<ClipItemVm> items { get; } = new();
    public ObservableCollection<ClipItemVm> recent { get; } = new();
    public ICommand openCommand { get; }
    public ICommand showCommand { get; }
    public ICommand renameCommand { get; }
    public ICommand deleteCommand { get; }
    public ICommand openFolderCommand { get; }
    public string summary => all.Count == 0 ? "" : Loc.plural("clips.plural.item", all.Count) + ", " + Format.size(all.Sum(c => c.file.size));
    public bool isEmpty { get; private set => set(ref field, value); }
    public bool hasClips => all.Count > 0;
    public int countAll { get; private set => set(ref field, value); }
    public int countClips { get; private set => set(ref field, value); }
    public int countRecordings { get; private set => set(ref field, value); }
    public string emptyTitle => Loc.t(all.Count == 0 ? "clips.empty.title" : "clips.empty.noMatch");
    public string emptyText
    {
        get
        {
            if (all.Count > 0) return Loc.t("clips.empty.tryFilter");
            var key = shell.config?.hotkeys.FirstOrDefault(h => h.action is ClipAction)?.keys;
            return key is null ? Loc.t("clips.empty.useHome") : Loc.f("clips.empty.useHotkey", key.Replace("+", " + "));
        }
    }

    public void relocalize()
    {
        foreach (var vm in byPath.Values) vm.relocalize();
        raise(nameof(summary));
        applyFilter();
    }

    public ClipFilter filter
    {
        get;
        set
        {
            if (set(ref field, value)) applyFilter();
        }
    }

    public bool filterAll { get => filter == ClipFilter.All; set { if (value) filter = ClipFilter.All; raiseFilters(); } }
    public bool filterClips { get => filter == ClipFilter.Clips; set { if (value) filter = ClipFilter.Clips; raiseFilters(); } }
    public bool filterRecordings { get => filter == ClipFilter.Recordings; set { if (value) filter = ClipFilter.Recordings; raiseFilters(); } }

    void raiseFilters()
    {
        raise(nameof(filterAll));
        raise(nameof(filterClips));
        raise(nameof(filterRecordings));
    }

    public string search
    {
        get;
        set
        {
            if (set(ref field, value)) applyFilter();
        }
    } = "";

    public async Task refresh()
    {
        if (Interlocked.Exchange(ref refreshing, 1) == 1)
        {
            pending = true;
            return;
        }
        try
        {
            do
            {
                pending = false;
                var clipsDir = Paths.clipsDirectory(shell.config);
                var recDir = Paths.recordingsDirectory(shell.config);
                var active = shell.status is { recording: true, recordingPath: { Length: > 0 } p } ? p : null;
                var files = (await Task.Run(() => ClipLibrary.scan(clipsDir, recDir))).Where(f => active is null || !string.Equals(f.path, active, StringComparison.OrdinalIgnoreCase)).ToList();
                var next = new List<ClipItemVm>(files.Count);
                var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
                foreach (var f in files)
                {
                    seen.Add(f.path);
                    if (byPath.TryGetValue(f.path, out var vm))
                    {
                        if (vm.file.size != f.size || vm.file.lastWrite != f.lastWrite || vm.file.durationSeconds != f.durationSeconds && f.durationSeconds > 0) vm.update(f);
                    }
                    else
                    {
                        vm = new ClipItemVm(f);
                        byPath[f.path] = vm;
                        if (f.durationSeconds <= 0) _ = vm.probeIfNeeded();
                    }
                    next.Add(vm);
                }
                foreach (var key in byPath.Keys.Where(k => !seen.Contains(k)).ToList()) byPath.Remove(key);
                all = next;
                countAll = all.Count;
                countClips = all.Count(c => !c.isRecording);
                countRecordings = all.Count(c => c.isRecording);
                raise(nameof(summary));
                raise(nameof(hasClips));
                applyFilter();
                sync(recent, all.Take(5).ToList());
            }
            while (pending);
        }
        catch (Exception ex)
        {
            Log.write("biblioteca: " + ex.Message);
        }
        finally
        {
            Interlocked.Exchange(ref refreshing, 0);
        }
    }

    void applyFilter()
    {
        var q = search.Trim();
        var list = all.Where(c => filter switch { ClipFilter.Clips => !c.isRecording, ClipFilter.Recordings => c.isRecording, _ => true })
            .Where(c => q.Length == 0 || c.title.Contains(q, StringComparison.CurrentCultureIgnoreCase) || c.file.name.Contains(q, StringComparison.CurrentCultureIgnoreCase))
            .ToList();
        sync(items, list);
        isEmpty = items.Count == 0;
        raise(nameof(emptyTitle));
        raise(nameof(emptyText));
    }

    static void sync(ObservableCollection<ClipItemVm> target, List<ClipItemVm> source)
    {
        if (target.SequenceEqual(source)) return;
        for (var i = target.Count - 1; i >= 0; i--)
        {
            if (!source.Contains(target[i])) target.RemoveAt(i);
        }
        for (var i = 0; i < source.Count; i++)
        {
            if (i < target.Count && ReferenceEquals(target[i], source[i])) continue;
            var existing = target.IndexOf(source[i]);
            if (existing >= 0) target.Move(existing, i);
            else target.Insert(i, source[i]);
        }
    }

    async Task rename(ClipItemVm clip)
    {
        var dialog = new RenameDialogVm(clip.file.name);
        if (!await shell.showDialog(dialog)) return;
        var name = Format.sanitizeFileName(dialog.name);
        if (name.Length == 0 || name == clip.file.name) return;
        var dir = Path.GetDirectoryName(clip.path)!;
        var target = Path.Combine(dir, name + Path.GetExtension(clip.path));
        var caseOnly = string.Equals(target, clip.path, StringComparison.OrdinalIgnoreCase);
        if (!caseOnly && File.Exists(target))
        {
            Toasts.error(Loc.t("clips.nameTaken"));
            return;
        }
        if (await releaseFromEditor(clip.path)) await waitUnlocked(clip.path);
        try
        {
            ClipFiles.rename(clip.path, target);
        }
        catch (Exception ex)
        {
            Toasts.error(Loc.f("clips.renameFailed", ex.Message));
        }
        await refresh();
    }

    async Task<bool> releaseFromEditor(string path)
    {
        if (!string.Equals(shell.editor.path, path, StringComparison.OrdinalIgnoreCase)) return false;
        shell.editor.unload();
        await Task.Yield();
        return true;
    }

    static async Task waitUnlocked(string path)
    {
        for (var attempt = 0; attempt < 20; attempt++)
        {
            try
            {
                using (File.Open(path, FileMode.Open, FileAccess.Read, FileShare.None)) return;
            }
            catch (FileNotFoundException)
            {
                return;
            }
            catch (IOException)
            {
                await Task.Delay(100);
            }
            catch (Exception)
            {
                return;
            }
        }
    }

    async Task delete(ClipItemVm clip)
    {
        if (await releaseFromEditor(clip.path)) await waitUnlocked(clip.path);
        try
        {
            Microsoft.VisualBasic.FileIO.FileSystem.DeleteFile(clip.path, Microsoft.VisualBasic.FileIO.UIOption.OnlyErrorDialogs, Microsoft.VisualBasic.FileIO.RecycleOption.SendToRecycleBin);
            var sidecar = Paths.sidecarFor(clip.path);
            if (File.Exists(sidecar)) Microsoft.VisualBasic.FileIO.FileSystem.DeleteFile(sidecar, Microsoft.VisualBasic.FileIO.UIOption.OnlyErrorDialogs, Microsoft.VisualBasic.FileIO.RecycleOption.SendToRecycleBin);
            Toasts.info(Loc.t("clips.deleted"));
        }
        catch (OperationCanceledException)
        {
        }
        catch (Exception ex)
        {
            Toasts.error(Loc.f("clips.deleteFailed", ex.Message));
        }
        _ = refresh();
    }
}

public static class ClipFiles
{
    public static Action<string> discard = recycle;

    public static void rename(string from, string to)
    {
        var caseOnly = string.Equals(from, to, StringComparison.OrdinalIgnoreCase);
        if (string.Equals(from, to, StringComparison.Ordinal)) return;
        if (!caseOnly && File.Exists(to)) throw new IOException(Loc.t("clips.nameTaken"));
        var oldSidecar = Paths.sidecarFor(from);
        var newSidecar = Paths.sidecarFor(to);
        if (!caseOnly && File.Exists(newSidecar)) discard(newSidecar);
        var movedSidecar = false;
        if (File.Exists(oldSidecar))
        {
            move(oldSidecar, newSidecar, caseOnly);
            movedSidecar = true;
        }
        try
        {
            move(from, to, caseOnly);
        }
        catch (Exception)
        {
            if (movedSidecar)
            {
                try { move(newSidecar, oldSidecar, caseOnly); } catch (Exception) { }
            }
            throw;
        }
    }

    static void move(string from, string to, bool caseOnly)
    {
        if (!caseOnly)
        {
            File.Move(from, to);
            return;
        }
        var temp = Path.Combine(Path.GetDirectoryName(from) ?? "", Guid.NewGuid().ToString("N") + ".lance-rename");
        File.Move(from, temp);
        try
        {
            File.Move(temp, to);
        }
        catch (Exception)
        {
            File.Move(temp, from);
            throw;
        }
    }

    static void recycle(string path)
    {
        try
        {
            Microsoft.VisualBasic.FileIO.FileSystem.DeleteFile(path, Microsoft.VisualBasic.FileIO.UIOption.OnlyErrorDialogs, Microsoft.VisualBasic.FileIO.RecycleOption.SendToRecycleBin);
        }
        catch (Exception)
        {
            File.Delete(path);
        }
    }
}

public sealed class RenameDialogVm : DialogVm
{
    public RenameDialogVm(string current)
    {
        name = current;
        saveCommand = new Command(() => close(true), () => Format.sanitizeFileName(name).Length > 0);
    }

    public string name { get; set => set(ref field, value); }
    public ICommand saveCommand { get; }
}
