using System.Collections.Specialized;
using System.Diagnostics;
using System.IO;
using System.Windows;
using System.Windows.Input;
using Lance.Services;
using Wpf.Ui.Controls;

namespace Lance.ViewModels;

public sealed class ExportOptionVm : Observable
{
    readonly ExportDialogVm owner;

    readonly string? estimateText;

    public ExportOptionVm(ExportDialogVm owner, ExportPreset preset, SymbolRegular icon, string? estimate)
    {
        this.owner = owner;
        this.preset = preset;
        this.icon = icon;
        estimateText = estimate;
    }

    public ExportPreset preset { get; }
    public SymbolRegular icon { get; }
    public string title => Exporter.title(preset);
    public string description => Exporter.description(preset);
    public string estimate => estimateText ?? Loc.t("export.discordEstimate");

    public bool isSelected
    {
        get => owner.selected == this;
        set
        {
            if (value) owner.selected = this;
        }
    }

    public void refresh() => raise(nameof(isSelected));

    public void relocalize() => raiseAll();
}

public enum ExportStage { Choose, Running, Done, Failed }

public sealed class ExportDialogVm : DialogVm
{
    readonly ExportRequest template;
    readonly Stopwatch watch = new();
    CancellationTokenSource? cts;

    public ExportDialogVm(ExportRequest request)
    {
        template = request;
        var est = (ExportPreset p) => "≈ " + Format.size(Exporter.estimateBytes(new ExportRequest { input = request.input, preset = p, inSeconds = request.inSeconds, outSeconds = request.outSeconds, tracks = request.tracks, media = request.media }));
        options =
        [
            new ExportOptionVm(this, ExportPreset.Share, SymbolRegular.Share24, est(ExportPreset.Share)),
            new ExportOptionVm(this, ExportPreset.HighQuality, SymbolRegular.Sparkle24, est(ExportPreset.HighQuality)),
            new ExportOptionVm(this, ExportPreset.Discord, SymbolRegular.Chat24, null),
            new ExportOptionVm(this, ExportPreset.Original, SymbolRegular.Filmstrip24, est(ExportPreset.Original))
        ];
        folder = string.IsNullOrWhiteSpace(UiSettings.current.exportDirectory) ? Paths.exportsDirectory(ShellViewModel.current?.config) : UiSettings.current.exportDirectory;
        var last = Exporter.parse(UiSettings.current.lastPreset) ?? ExportPreset.Share;
        selected = options.First(o => o.preset == last);
        startCommand = new AsyncCommand(start, () => stage is ExportStage.Choose or ExportStage.Failed);
        cancelCommand = new Command(() => cts?.Cancel(), () => stage == ExportStage.Running);
        showCommand = new Command(() => ShellViewModel.showInFolder(outputPath));
        copyCommand = new Command(copy);
        folderCommand = new Command(chooseFolder, () => stage != ExportStage.Running);
    }

    public override void relocalize()
    {
        foreach (var o in options) o.relocalize();
        base.relocalize();
    }

    public List<ExportOptionVm> options { get; }
    public ICommand startCommand { get; }
    public ICommand cancelCommand { get; }
    public ICommand showCommand { get; }
    public ICommand copyCommand { get; }
    public ICommand folderCommand { get; }
    public string mixSummary
    {
        get
        {
            var active = template.tracks.Count(t => !t.muted);
            if (template.media.audio.Count == 0) return Loc.t("export.noAudio");
            return active == 0 ? Loc.t("export.allMuted") : Loc.f("export.mix", Loc.plural("plural.track", active));
        }
    }

    public string rangeSummary => Loc.f("export.range", Format.precise(template.inSeconds), Format.precise(template.outSeconds), Format.number(template.duration, "0.0"));

    public ExportOptionVm selected
    {
        get;
        set
        {
            if (!set(ref field, value)) return;
            foreach (var o in options) o.refresh();
            fileName = Path.GetFileName(Exporter.defaultOutput(template.input, value.preset, folder));
            raise(nameof(mixVisible));
        }
    }

    public bool mixVisible => selected.preset != ExportPreset.Original;
    public string folder { get; private set { set(ref field, value); raise(nameof(folderText)); } } = "";
    public string folderText => folder.Replace(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), "%USERPROFILE%");
    public string fileName { get; set => set(ref field, value); } = "";
    public string outputPath => Path.Combine(folder, ensureExtension(fileName));

    public ExportStage stage
    {
        get;
        private set
        {
            if (!set(ref field, value)) return;
            raise(nameof(isChoosing));
            raise(nameof(isRunning));
            raise(nameof(isDone));
            raise(nameof(isFailed));
            CommandManager.InvalidateRequerySuggested();
        }
    }

    public bool isChoosing => stage is ExportStage.Choose or ExportStage.Failed;
    public bool isRunning => stage == ExportStage.Running;
    public bool isDone => stage == ExportStage.Done;
    public bool isFailed => stage == ExportStage.Failed;
    public double progress { get; private set => set(ref field, value); }
    public string progressText { get; private set => set(ref field, value); } = "";
    public string resultText { get; private set => set(ref field, value); } = "";
    public string errorText { get; private set => set(ref field, value); } = "";

    string ensureExtension(string name)
    {
        var ext = Exporter.extension(selected.preset);
        var clean = Format.sanitizeFileName(Path.GetFileNameWithoutExtension(name));
        if (clean.Length == 0) clean = Path.GetFileNameWithoutExtension(template.input);
        return clean + ext;
    }

    async Task start()
    {
        string output;
        try
        {
            output = outputPath;
            var root = Path.GetPathRoot(Path.GetFullPath(output));
            if (string.IsNullOrEmpty(root) || !Directory.Exists(root))
            {
                errorText = Loc.f("export.folderMissing", folderText);
                stage = ExportStage.Failed;
                return;
            }
        }
        catch (Exception ex)
        {
            errorText = Loc.f("export.badFolder", ex.Message);
            stage = ExportStage.Failed;
            return;
        }
        if (File.Exists(output))
        {
            fileName = Path.GetFileName(Exporter.defaultOutput(template.input, selected.preset, folder));
            output = outputPath;
        }
        UiSettings.current.lastPreset = selected.preset.ToString();
        UiSettings.current.exportDirectory = folder;
        UiSettings.current.save();
        var request = new ExportRequest { input = template.input, output = output, preset = selected.preset, inSeconds = template.inSeconds, outSeconds = template.outSeconds, tracks = template.tracks, media = template.media };
        cts = new CancellationTokenSource();
        stage = ExportStage.Running;
        progress = 0;
        progressText = Loc.t("export.preparing");
        watch.Restart();
        var reporter = new Progress<double>(p =>
        {
            progress = p;
            var elapsed = watch.Elapsed.TotalSeconds;
            var remaining = p > 0.03 ? elapsed / p * (1 - p) : double.NaN;
            var percent = Format.percent(Math.Round(p * 100).ToString("0", Loc.culture));
            progressText = double.IsFinite(remaining) ? Loc.f("export.progressEta", percent, Format.spanLong(Math.Max(1, (int)Math.Ceiling(remaining)))) : percent;
        });
        var token = cts.Token;
        try
        {
            var r = await Exporter.run(request, reporter, token);
            if (r.ok)
            {
                progress = 1;
                resultText = Loc.f("export.result", Path.GetFileName(r.output), Format.size(r.size), Format.number(r.seconds, "0.0"));
                stage = ExportStage.Done;
            }
            else if (r.cancelled)
            {
                stage = ExportStage.Choose;
            }
            else
            {
                errorText = r.error ?? Loc.t("export.failed");
                stage = ExportStage.Failed;
            }
        }
        catch (Exception ex)
        {
            Log.write("exportar: " + ex);
            if (token.IsCancellationRequested)
            {
                stage = ExportStage.Choose;
            }
            else
            {
                errorText = Loc.f("export.failedDetail", ex.Message);
                stage = ExportStage.Failed;
            }
        }
    }

    public void abort()
    {
        if (stage != ExportStage.Running) return;
        cts?.Cancel();
        Exporter.deleteActiveParts();
    }

    void copy()
    {
        try
        {
            var files = new StringCollection { outputPath };
            Clipboard.SetFileDropList(files);
            Toasts.info(Loc.t("export.copied"));
        }
        catch (Exception ex)
        {
            Toasts.error(Loc.f("export.copyFailed", ex.Message));
        }
    }

    void chooseFolder()
    {
        var dialog = new Microsoft.Win32.OpenFolderDialog { Title = Loc.t("export.chooseFolder"), InitialDirectory = Directory.Exists(folder) ? folder : Paths.defaultClips };
        if (dialog.ShowDialog() == true)
        {
            folder = dialog.FolderName;
            raise(nameof(outputPath));
        }
    }

    public override void close(bool ok)
    {
        if (stage == ExportStage.Running)
        {
            cts?.Cancel();
            return;
        }
        base.close(ok);
    }
}
