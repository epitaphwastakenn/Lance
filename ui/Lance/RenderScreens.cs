using System.Diagnostics;
using System.IO;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using Lance.Services;
using Lance.ViewModels;

namespace Lance;

public static class RenderScreens
{
    const int width = 1400;
    const int height = 900;

    public static async Task run(App app, ShellViewModel shell, MainWindow window, string dir, string? clip)
    {
        var code = 0;
        var watch = Stopwatch.StartNew();
        try
        {
            Directory.CreateDirectory(dir);
            var root = window.rootElement;
            root.Width = width;
            root.Height = height;
            window.SizeToContent = SizeToContent.WidthAndHeight;
            window.Show();
            shell.start();
            await until(() => shell.config is not null && shell.status is not null, 10);
            await until(() => shell.clips.countAll > 0, 10);
            await thumbnails(shell);
            await settle(900);
            await shot(window, dir, "01-inicio");

            shell.home.clipCommand.Execute("120");
            await settle(1200);
            shell.home.recordCommand.Execute(null);
            await settle(2600);
            await shot(window, dir, "02-inicio-gravando");
            shell.home.recordCommand.Execute(null);
            await settle(600);

            shell.navigate(shell.clips);
            await shell.clips.refresh();
            await thumbnails(shell);
            await settle(900);
            foreach (var t in shell.toasts.ToList()) t.dismiss?.Execute(null);
            await settle(300);
            await shot(window, dir, "03-clipes");

            var first = shell.clips.items.FirstOrDefault(i => !i.isRecording);
            if (first is not null)
            {
                shell.clips.renameCommand.Execute(first);
                await settle(500);
                await shot(window, dir, "04-renomear");
                shell.dialog?.close(false);
                await settle(300);
            }

            shell.clips.filterRecordings = true;
            await settle(500);
            await shot(window, dir, "05-clipes-gravacoes");
            shell.clips.filterAll = true;
            shell.clips.search = "zzz";
            await settle(500);
            await shot(window, dir, "06-clipes-busca-vazia");
            shell.clips.search = "";

            shell.navigate(shell.editor);
            await settle(600);
            await shot(window, dir, "07-editor-vazio");

            if (clip is not null && File.Exists(clip))
            {
                await editor(shell, window, dir, clip);
            }
            else
            {
                Log.write("render: nenhum clipe de teste para o editor");
            }

            shell.navigate(shell.settings);
            await until(() => shell.settings.hasConfig, 10);
            await settle(900);
            var sections = new[] { (SettingsSection.Video, "20-config-video"), (SettingsSection.Buffer, "21-config-buffer"), (SettingsSection.Audio, "22-config-audio"), (SettingsSection.Hotkeys, "23-config-atalhos"), (SettingsSection.Voice, "24-config-voz"), (SettingsSection.General, "25-config-geral") };
            foreach (var (section, name) in sections)
            {
                shell.settings.sections.First(s => (SettingsSection)s.value == section).isChecked = true;
                await settle(700);
                await shot(window, dir, name);
            }

            shell.settings.sections.First(s => (SettingsSection)s.value == SettingsSection.Voice).isChecked = true;
            await settle(400);
            var voice = shell.settings.voice!;
            voice.testing = true;
            await until(() => voice.heard.Count >= 3, 15);
            scrollToEnd(window);
            await settle(500);
            await shot(window, dir, "26-config-voz-teste");
            voice.testing = false;

            _ = voice.calibrate(voice.words[0]);
            await settle(500);
            await shot(window, dir, "27-calibrar");
            if (shell.dialog is CalibrationVm cal)
            {
                cal.startCommand.Execute(null);
                await settle(2400);
                await shot(window, dir, "28-calibrar-ouvindo");
                await until(() => cal.isDone || cal.isFailed, 15);
                await settle(400);
                await shot(window, dir, "29-calibrar-pronto");
                cal.close(false);
                await settle(300);
            }

            shell.settings.sections.First(s => (SettingsSection)s.value == SettingsSection.Audio).isChecked = true;
            await settle(500);
            shell.settings.audio?.tracks.FirstOrDefault()?.addAppCommand.Execute(null);
            await settle(900);
            if (shell.dialog is AppPickerVm picker)
            {
                picker.selected = picker.apps.Skip(1).FirstOrDefault();
                await settle(400);
                await shot(window, dir, "30-adicionar-app");
                picker.close(false);
            }
            await settle(300);
            Log.write($"render: concluído em {watch.Elapsed.TotalSeconds:0.0} s");
        }
        catch (Exception ex)
        {
            Log.write("render falhou: " + ex);
            code = 1;
        }
        finally
        {
            shell.editor.unload();
            app.Shutdown(code);
        }
    }

    static async Task editor(ShellViewModel shell, MainWindow window, string dir, string clip)
    {
        var e = shell.editor;
        var loadWatch = Stopwatch.StartNew();
        shell.openClip(clip);
        await settle(300);
        await shot(window, dir, "08-editor-carregando");
        var ok = await until(() => e.isLoaded && e.audioReady && e.frame is not null && e.tracks.All(t => t.peaks is not null), 60);
        Log.write($"render: editor pronto={ok} em {loadWatch.Elapsed.TotalSeconds:0.00} s");
        e.trimIn = 2.4;
        e.trimOut = 15.6;
        if (e.tracks.Count > 1) e.tracks[1].volumeDb = -6;
        if (e.tracks.Count > 2) e.tracks[2].volumeDb = 2;
        e.seek(7.25);
        await settle(1500);
        await until(() => !e.mixMeasuring, 20);
        await settle(600);
        await shot(window, dir, "09-editor");

        e.zoom = 4;
        if (e.tracks.Count > 0) e.tracks[0].solo = true;
        await settle(900);
        await shot(window, dir, "10-editor-zoom-solo");
        if (e.tracks.Count > 0) e.tracks[0].solo = false;
        e.zoom = 1;
        await settle(500);

        UiSettings.current.exportDirectory = Paths.ensure(Path.Combine(Path.GetDirectoryName(dir) ?? dir, "exports"));
        e.exportCommand.Execute(null);
        await settle(900);
        await shot(window, dir, "11-exportar");
        if (shell.dialog is ExportDialogVm export)
        {
            export.startCommand.Execute(null);
            await until(() => export.progress > 0.35 || export.isDone || export.isFailed, 60);
            await shot(window, dir, "12-exportando");
            await until(() => export.isDone || export.isFailed, 180);
            await settle(400);
            Log.write($"render: exportação {(export.isDone ? "ok" : "falhou")} {export.resultText} {export.errorText}");
            await shot(window, dir, "13-exportado");
            export.close(true);
            await settle(300);
        }
    }

    internal static async Task thumbnails(ShellViewModel shell)
    {
        var tasks = shell.clips.items.Concat(shell.clips.recent).Distinct().Select(c => c.ensureThumbnail()).ToList();
        var all = Task.WhenAll(tasks);
        await Task.WhenAny(all, Task.Delay(20000));
    }

    internal static async Task<bool> until(Func<bool> condition, double timeoutSeconds)
    {
        var watch = Stopwatch.StartNew();
        while (!condition())
        {
            if (watch.Elapsed.TotalSeconds > timeoutSeconds) return false;
            await Task.Delay(100);
        }
        return true;
    }

    internal static async Task settle(int ms)
    {
        await Task.Delay(ms);
        await Dispatcher.Yield(DispatcherPriority.ApplicationIdle);
    }

    internal static void scrollToEnd(DependencyObject root)
    {
        if (root is ScrollViewer { Name: "scroller" } s)
        {
            s.ScrollToEnd();
            return;
        }
        var n = VisualTreeHelper.GetChildrenCount(root);
        for (var i = 0; i < n; i++) scrollToEnd(VisualTreeHelper.GetChild(root, i));
    }

    internal static async Task shot(MainWindow window, string dir, string name)
    {
        await Dispatcher.Yield(DispatcherPriority.ApplicationIdle);
        var root = window.rootElement;
        root.UpdateLayout();
        var bmp = new RenderTargetBitmap(width, height, 96, 96, PixelFormats.Pbgra32);
        var visual = new DrawingVisual();
        using (var dc = visual.RenderOpen())
        {
            dc.DrawRectangle((Brush)window.FindResource("micaFallbackBrush"), null, new Rect(0, 0, width, height));
            dc.DrawRectangle(new VisualBrush(root) { Stretch = Stretch.None, AlignmentX = AlignmentX.Left, AlignmentY = AlignmentY.Top }, null, new Rect(0, 0, width, height));
        }
        bmp.Render(visual);
        var encoder = new PngBitmapEncoder();
        encoder.Frames.Add(BitmapFrame.Create(bmp));
        var file = Path.Combine(dir, name + ".png");
        await using (var fs = File.Create(file)) encoder.Save(fs);
        Log.write("render: " + file);
    }
}
