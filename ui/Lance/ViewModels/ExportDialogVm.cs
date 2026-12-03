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

    public ExportOptionVm(ExportDialogVm owner, ExportPreset preset, SymbolRegular icon, string estimate)
    {
        this.owner = owner;
        this.preset = preset;
        this.icon = icon;
        this.estimate = estimate;
    }

    public ExportPreset preset { get; }
    public SymbolRegular icon { get; }
    public string title => Exporter.title(preset);
    public string description => Exporter.description(preset);
    public string estimate { get; }

    public bool isSelected
    {
        get => owner.selected == this;
        set
        {
            if (value) owner.selected = this;
        }
    }

    public void refresh() => raise(nameof(isSelected));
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
            new ExportOptionVm(this, ExportPreset.Discord, SymbolRegular.Chat24, "até 10 MB"),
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
        var mutedCount = request.tracks.Count(t => t.muted);
        var active = request.tracks.Count - mutedCount;
        mixSummary = request.media.audio.Count == 0 ? "Sem áudio" : active == 0 ? "Todas as faixas estão mudas: o arquivo sai sem som audível." : $"Mix de {(active == 1 ? "1 faixa" : $"{active} faixas")} em estéreo";
        rangeSummary = $"{Format.precise(request.inSeconds)} até {Format.precise(request.outSeconds)} ({Format.number(request.duration, "0.0")} s)";
    }

    public List<ExportOptionVm> options { get; }
    public ICommand startCommand { get; }
    public ICommand cancelCommand { get; }
    public ICommand showCommand { get; }
    public ICommand copyCommand { get; }
    public ICommand folderCommand { get; }
    public string mixSummary { get; }
    public string rangeSummary { get; }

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
                errorText = $"A pasta {folderText} não está disponível. O disco foi removido? Escolha outra pasta em Alterar.";
                stage = ExportStage.Failed;
                return;
            }
        }
        catch (Exception ex)
        {
            errorText = "Pasta de destino inválida: " + ex.Message;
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
        progressText = "Preparando";
        watch.Restart();
        var reporter = new Progress<double>(p =>
        {
            progress = p;
            var elapsed = watch.Elapsed.TotalSeconds;
            var remaining = p > 0.03 ? elapsed / p * (1 - p) : double.NaN;
            progressText = double.IsFinite(remaining) ? $"{Math.Round(p * 100):0} %, cerca de {Format.spanLong(Math.Max(1, (int)Math.Ceiling(remaining)))} restantes" : $"{Math.Round(p * 100):0} %";
        });
        var token = cts.Token;
        try
        {
            var r = await Exporter.run(request, reporter, token);
            if (r.ok)
            {
                progress = 1;
                resultText = $"{Path.GetFileName(r.output)}, {Format.size(r.size)}, pronto em {Format.number(r.seconds, "0.0")} s";
                stage = ExportStage.Done;
            }
            else if (r.cancelled)
            {
                stage = ExportStage.Choose;
            }
            else
            {
                errorText = r.error ?? "Falha ao exportar.";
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
                errorText = "Falha ao exportar: " + ex.Message;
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
            Toasts.info("Arquivo copiado. Cole no Discord ou no WhatsApp com Ctrl + V.");
        }
        catch (Exception ex)
        {
            Toasts.error("Não foi possível copiar: " + ex.Message);
        }
    }

    void chooseFolder()
    {
        var dialog = new Microsoft.Win32.OpenFolderDialog { Title = "Escolha onde salvar", InitialDirectory = Directory.Exists(folder) ? folder : Paths.defaultClips };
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
