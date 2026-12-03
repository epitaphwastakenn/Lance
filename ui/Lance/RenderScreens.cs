using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using Lance.Core;
using Lance.Models;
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
            await titleBarShots(window, dir);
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
            var sections = new[] { (SettingsSection.Video, "20-config-video"), (SettingsSection.Buffer, "21-config-buffer"), (SettingsSection.Audio, "22-config-audio"), (SettingsSection.Hotkeys, "23-config-atalhos"), (SettingsSection.Voice, "24-config-voz"), (SettingsSection.Appearance, "33-config-aparencia"), (SettingsSection.General, "25-config-geral") };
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
            await shellShots(shell, window, dir);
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

    public static async Task runUpdates(App app, ShellViewModel shell, MainWindow window, string dir)
    {
        var code = 0;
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
            await settle(900);
            await updateShots(shell, window, dir);
            Log.write("render: atualizações concluídas");
        }
        catch (Exception ex)
        {
            Log.write("render falhou: " + ex);
            code = 1;
        }
        finally
        {
            app.Shutdown(code);
        }
    }

    static readonly Rect sidebar = new(0, 0, 240, height);

    internal static async Task updateShots(ShellViewModel shell, MainWindow window, string dir)
    {
        if (shell.core is not MockCore mock) return;
        mock.exitOnInstall = false;
        shell.attachUpdates(shell.updater);
        foreach (var t in shell.toasts.ToList()) t.dismiss?.Execute(null);
        shell.navigate(shell.home);
        var states = new (string name, UpdateInfo info)[]
        {
            ("40-atualizacao-pronta", MockCore.sampleUpdate(UpdateState.Ready)),
            ("41-atualizacao-baixando", MockCore.sampleUpdate(UpdateState.Downloading)),
            ("42-atualizacao-disponivel", MockCore.sampleUpdate(UpdateState.Available)),
            ("43-atualizacao-bloqueada", withBlocker(MockCore.sampleUpdate(UpdateState.Ready), "recording")),
            ("44-atualizacao-falhou", withError(MockCore.sampleUpdate(UpdateState.Failed), "installFailed")),
            ("45-atualizacao-instalando", MockCore.sampleUpdate(UpdateState.Installing))
        };
        foreach (var (name, info) in states)
        {
            mock.setUpdate(info);
            await settle(500);
            await shot(window, dir, name);
            await shotRegion(window, dir, name + "-zoom", sidebar, 1.5);
        }
        shell.closingForUpdate = false;

        mock.setUpdate(MockCore.sampleUpdate(UpdateState.Ready));
        await settle(400);
        shell.updater.laterCommand.Execute(null);
        await settle(400);
        await shotRegion(window, dir, "46-atualizacao-depois-zoom", sidebar, 1.5);

        shell.openWhatsNew();
        await settle(800);
        await shot(window, dir, "47-novidades-atualizacao");
        shell.dialog?.close(false);
        await settle(300);

        shell.navigate(shell.settings);
        await until(() => shell.settings.hasConfig, 10);
        shell.settings.sections.First(s => (SettingsSection)s.value == SettingsSection.General).isChecked = true;
        await settle(600);
        var now = DateTime.Now.ToString("yyyy-MM-ddTHH:mm:ss", System.Globalization.CultureInfo.InvariantCulture);
        var settingsStates = new (string name, UpdateInfo info)[]
        {
            ("50-config-atualizado", new UpdateInfo { state = UpdateState.Idle, current = AppInfo.version, mode = "installed", lastCheck = now, justUpdatedFrom = "0.9.0" }),
            ("51-config-procurando", new UpdateInfo { state = UpdateState.Checking, current = AppInfo.version, mode = "installed", lastCheck = now }),
            ("52-config-disponivel", MockCore.sampleUpdate(UpdateState.Available)),
            ("53-config-baixando", MockCore.sampleUpdate(UpdateState.Downloading)),
            ("54-config-pronta", MockCore.sampleUpdate(UpdateState.Ready)),
            ("55-config-bloqueada", withBlocker(MockCore.sampleUpdate(UpdateState.Ready), "saving")),
            ("56-config-falhou", withError(MockCore.sampleUpdate(UpdateState.Failed), "checksum")),
            ("57-config-sem-rede", new UpdateInfo { state = UpdateState.Idle, current = AppInfo.version, mode = "installed", lastCheck = now, errorCode = "network", error = "timeout" }),
            ("58-config-desligado", new UpdateInfo { state = UpdateState.Disabled, current = AppInfo.version, mode = "installed", lastCheck = now }),
            ("59-config-dev", new UpdateInfo { state = UpdateState.Available, current = AppInfo.version, latest = "1.1.0", mode = "dev", lastCheck = now })
        };
        foreach (var (name, info) in settingsStates)
        {
            var off = info.state == UpdateState.Disabled;
            if (shell.settings.general is { } g && g.checkUpdates == off)
            {
                g.checkUpdates = !off;
                await shell.settings.flush();
            }
            mock.setUpdate(info);
            await settle(400);
            bringIntoView(window, "updateCard");
            await settle(400);
            await shot(window, dir, name);
        }
        shell.closingForUpdate = false;
        mock.setUpdate(new UpdateInfo { current = AppInfo.version, mode = "installed" });
        await settle(300);
    }

    static UpdateInfo withBlocker(UpdateInfo info, string blocker)
    {
        info.blockedBy = blocker;
        return info;
    }

    static UpdateInfo withError(UpdateInfo info, string code)
    {
        info.errorCode = code;
        info.error = code;
        return info;
    }

    internal static void bringIntoView(DependencyObject root, string name)
    {
        if (root is FrameworkElement f && f.Name == name)
        {
            f.BringIntoView(new Rect(0, 0, f.ActualWidth, f.ActualHeight + 140));
            return;
        }
        var n = VisualTreeHelper.GetChildrenCount(root);
        for (var i = 0; i < n; i++) bringIntoView(VisualTreeHelper.GetChild(root, i), name);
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

    static async Task titleBarShots(MainWindow window, string dir)
    {
        foreach (var scale in new[] { 1.0, 1.25, 1.5 })
        {
            await shotRegion(window, dir, $"00-barra-titulo-{scale * 100:0}", new Rect(width - 260, 0, 260, 64), scale);
        }
        var bar = window.titleBar;
        if (bar.Template?.FindName("PART_CloseButton", bar) is FrameworkElement close)
        {
            var type = close.GetType();
            var flags = BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic;
            type.GetMethod("Hover", flags, Type.EmptyTypes)?.Invoke(close, null);
            await settle(200);
            await shotRegion(window, dir, "00-barra-titulo-fechar-hover", new Rect(width - 260, 0, 260, 64), 1.5);
            type.GetMethod("RemoveHover", flags, Type.EmptyTypes)?.Invoke(close, null);
            await settle(100);
        }
    }

    static async Task shellShots(ShellViewModel shell, MainWindow window, string dir)
    {
        shell.navigate(shell.settings);
        shell.settings.sections.First(s => (SettingsSection)s.value == SettingsSection.Appearance).isChecked = true;
        await settle(400);
        foreach (var (kind, name) in new[] { (BackdropKind.None, "33-config-aparencia-solido"), (BackdropKind.Mica, "33-config-aparencia-mica"), (BackdropKind.Acrylic, "33-config-aparencia-acrilico") })
        {
            shell.settings.prefs.backdrop.items.First(c => Equals(c.value, Backdrop.name(kind))).isChecked = true;
            window.applyBackdrop(kind);
            await settle(500);
            await shot(window, dir, name);
        }
        window.applyBackdrop(BackdropKind.None);
        shell.settings.prefs.backdrop.items.First(c => Equals(c.value, "mica")).isChecked = true;

        shell.navigate(shell.home);
        await settle(400);
        foreach (var t in shell.toasts.ToList()) t.dismiss?.Execute(null);
        var fake = new FakeUpdates { available = new AvailableUpdate { version = "9.9.9", date = new DateOnly(2026, 12, 20), notes = "## [9.9.9] - 2026-12-20\n- Clips can be trimmed straight from the Home page.\n- Voice commands react faster after the wake word.\n- Fixed the buffer bar jumping when the game changes resolution.\n\n### pt-BR\n- Dá para cortar clipes direto da página Início.\n- Os comandos de voz respondem mais rápido depois da palavra de ativação.\n- A barra do buffer não pula mais quando o jogo muda de resolução.\n" } };
        shell.attachUpdates(fake);
        await settle(600);
        await shot(window, dir, "36-inicio-atualizacao");

        shell.openWhatsNew();
        await settle(800);
        await shot(window, dir, "31-novidades");
        scrollToEnd(window, "whatsNewScroller");
        await settle(500);
        await shot(window, dir, "32-novidades-fim");
        shell.dialog?.close(false);
        fake.available = null;
        fake.raise();
        await settle(400);

        _ = shell.showClosePrompt(new CloseDialogVm(false));
        await settle(600);
        await shot(window, dir, "34-fechar");
        shell.closePrompt?.close(false);
        await settle(300);
        _ = shell.showClosePrompt(new CloseDialogVm(true));
        await settle(600);
        await shot(window, dir, "35-fechar-gravando");
        shell.closePrompt?.close(false);
        await settle(300);
        await updateShots(shell, window, dir);
    }

    internal static async Task shotRegion(MainWindow window, string dir, string name, Rect region, double scale)
    {
        await Dispatcher.Yield(DispatcherPriority.ApplicationIdle);
        var root = window.rootElement;
        root.UpdateLayout();
        var bmp = new RenderTargetBitmap((int)Math.Round(width * scale), (int)Math.Round(height * scale), 96 * scale, 96 * scale, PixelFormats.Pbgra32);
        var visual = new DrawingVisual();
        using (var dc = visual.RenderOpen())
        {
            dc.DrawRectangle((Brush)window.FindResource("micaFallbackBrush"), null, new Rect(0, 0, width, height));
            dc.DrawRectangle(new VisualBrush(root) { Stretch = Stretch.None, AlignmentX = AlignmentX.Left, AlignmentY = AlignmentY.Top }, null, new Rect(0, 0, width, height));
        }
        bmp.Render(visual);
        var crop = new CroppedBitmap(bmp, new Int32Rect((int)Math.Round(region.X * scale), (int)Math.Round(region.Y * scale), (int)Math.Round(region.Width * scale), (int)Math.Round(region.Height * scale)));
        var encoder = new PngBitmapEncoder();
        encoder.Frames.Add(BitmapFrame.Create(crop));
        var file = Path.Combine(dir, name + ".png");
        await using (var fs = File.Create(file)) encoder.Save(fs);
        Log.write("render: " + file);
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

    internal static void scrollToEnd(DependencyObject root, string name = "scroller")
    {
        if (root is ScrollViewer s && s.Name == name)
        {
            s.ScrollToEnd();
            return;
        }
        var n = VisualTreeHelper.GetChildrenCount(root);
        for (var i = 0; i < n; i++) scrollToEnd(VisualTreeHelper.GetChild(root, i), name);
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
