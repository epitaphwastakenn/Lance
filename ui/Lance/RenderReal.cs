using System.Diagnostics;
using System.IO;
using System.Text.Encodings.Web;
using System.Text.Json;
using System.Windows;
using System.Windows.Input;
using Lance.Controls;
using Lance.Core;
using Lance.Models;
using Lance.Services;
using Lance.ViewModels;
using static Lance.RenderScreens;

namespace Lance;

public static class RenderReal
{
    sealed class Check
    {
        public string name { get; init; } = "";
        public bool ok { get; init; }
        public string detail { get; init; } = "";
        public double ms { get; init; }
    }

    static readonly List<Check> checks = new();
    static readonly Dictionary<string, object?> facts = new();

    static void check(string name, bool ok, string? detail = null, double ms = 0)
    {
        checks.Add(new Check { name = name, ok = ok, detail = detail ?? "", ms = Math.Round(ms, 1) });
        Log.write($"teste {(ok ? "ok" : "FALHOU")}: {name}{(string.IsNullOrEmpty(detail) ? "" : " | " + detail)}{(ms > 0 ? $" ({ms:0} ms)" : "")}");
    }

    static bool same(string? a, string? b)
    {
        if (a is null || b is null) return false;
        try { return string.Equals(Path.GetFullPath(a), Path.GetFullPath(b), StringComparison.OrdinalIgnoreCase); }
        catch (Exception) { return false; }
    }

    static void pick(ChoiceGroup group, object value) => group.items.First(i => Equals(i.value, value)).isChecked = true;

    static async Task<Config> saved(ShellViewModel shell)
    {
        await until(() => !shell.settings.saveBusy, 25);
        await settle(150);
        return await shell.core.getConfig();
    }

    public static async Task run(App app, ShellViewModel shell, MainWindow window, string dir, string? voiceSamples)
    {
        var code = 0;
        var total = Stopwatch.StartNew();
        var startupBefore = StartupRegistry.current();
        var opened = new List<string>();
        ShellViewModel.folderOpener = p => opened.Add(p);
        var statusCount = 0;
        shell.core.statusReceived += _ => statusCount++;
        try
        {
            Directory.CreateDirectory(dir);
            var root = window.rootElement;
            root.Width = 1400;
            root.Height = 900;
            window.SizeToContent = SizeToContent.WidthAndHeight;
            window.Show();
            var coreWasRunning = CoreLocator.isRunning();
            facts["coreJaRodando"] = coreWasRunning;
            facts["core"] = CoreLocator.find();
            facts["ffmpeg"] = Ffmpeg.available ? Ffmpeg.ffmpeg : null;
            shell.start();
            await until(() => shell.connection != CoreConnection.Connecting, 4);
            await settle(300);
            facts["estadoInicial"] = shell.connection.ToString();
            await shot(window, dir, "00-conectando");
            check("sem core rodando, a interface inicia o core e mostra o estado", coreWasRunning || shell.connection is CoreConnection.Starting or CoreConnection.Connected, $"{shell.connection}: {shell.connectionText}");
            var watch = Stopwatch.StartNew();
            var connected = await until(() => shell.isConnected && shell.config is not null && shell.status is not null, 45);
            check("conecta ao core", connected, shell.connectionText, watch.Elapsed.TotalMilliseconds);
            if (!connected) throw new InvalidOperationException("o core não conectou");

            await home(shell, window, dir);
            var clip = await clipAndRecord(shell, window, dir);
            if (clip is not null) await editor(shell, window, dir, clip.Value.saved, clip.Value.toast);
            await clips(shell, window, dir, clip?.saved, opened);
            await settings(shell, window, dir, voiceSamples);
            await reconnect(shell, window, dir, () => statusCount);
        }
        catch (Exception ex)
        {
            check("autoteste terminou sem exceção", false, ex.ToString());
        }
        finally
        {
            ShellViewModel.folderOpener = null;
            if (startupBefore is null && StartupRegistry.current() is not null) StartupRegistry.set(false);
            facts["segundos"] = Math.Round(total.Elapsed.TotalSeconds, 1);
            var failed = checks.Count(c => !c.ok);
            facts["falhas"] = failed;
            code = failed == 0 ? 0 : 1;
            try
            {
                var options = new JsonSerializerOptions { WriteIndented = true, Encoder = JavaScriptEncoder.UnsafeRelaxedJsonEscaping };
                File.WriteAllText(Path.Combine(dir, "selftest.json"), JsonSerializer.Serialize(new { checks, facts }, options));
            }
            catch (Exception ex)
            {
                Log.write("selftest.json: " + ex.Message);
            }
            Log.write($"autoteste: {checks.Count - failed} ok, {failed} falhas em {total.Elapsed.TotalSeconds:0} s");
            shell.editor.unload();
            app.Shutdown(code);
        }
    }

    static async Task home(ShellViewModel shell, MainWindow window, string dir)
    {
        var h = shell.home;
        var filled = await until(() => shell.status!.bufferedSeconds >= 32, 120);
        await settle(1500);
        await shot(window, dir, "01-inicio");
        facts["inicio"] = new { h.bufferBig, h.bufferCaption, h.bufferUsage, h.monitorName, h.monitorDetail, h.videoText, h.captureText, h.videoDetails, h.cpuText, h.memoryText, h.voiceStateText, shell.status!.encoder, shell.status.captureMethod, shell.status.cpuPercent, shell.status.memoryMb };
        check("Início mostra o buffer do core", filled && h.bufferBig != "0:00", $"{h.bufferBig}, {h.bufferCaption}, {h.bufferUsage}");
        check("Início traduz método e codificador e deixa os detalhes na dica", h.videoText.Length > 0 && !h.videoText.Contains("kbps") && !h.captureText.Contains('(') && h.videoDetails.Contains(shell.status.encoder), $"{h.videoText} | {h.captureText}");
        check("Início mostra CPU e memória do core", h.cpuText.Length > 0 && h.memoryText.Length > 0, $"{h.cpuText} | {h.memoryText}");
    }

    static async Task<(ClipSaved saved, ToastVm? toast)?> clipAndRecord(ShellViewModel shell, MainWindow window, string dir)
    {
        ClipSaved? saved = null;
        var savedAt = new Stopwatch();
        void onSaved(ClipSaved s)
        {
            saved = s;
            savedAt.Restart();
        }
        shell.core.clipSaved += onSaved;
        var watch = Stopwatch.StartNew();
        shell.home.clipCommand.Execute("30");
        var got = await until(() => saved is not null, 60);
        shell.core.clipSaved -= onSaved;
        check("clipe de 30 s pelo botão do Início", got && File.Exists(saved?.path), saved is null ? "nenhum clipSaved" : $"{saved.path}, {saved.seconds:0.0} s", watch.Elapsed.TotalMilliseconds);
        if (saved is null) return null;
        var listed = await until(() => shell.clips.items.Any(i => same(i.path, saved.path)) && shell.clips.recent.Any(i => same(i.path, saved.path)), 10);
        check("o clipe novo aparece em Clipes logo após o clipSaved", listed, null, savedAt.Elapsed.TotalMilliseconds);
        var toast = shell.toasts.LastOrDefault(t => t.actionText == Loc.t("common.open"));
        check("toast de clipe salvo com o botão Abrir", toast is not null, toast?.message);
        await settle(300);
        await shot(window, dir, "02-inicio-clipe-salvo");
        facts["clipe"] = saved.path;

        ClipSaved? rec = null;
        void onRec(ClipSaved s) => rec = s;
        shell.core.recordingSaved += onRec;
        shell.home.recordCommand.Execute(null);
        var on = await until(() => shell.home.recording && shell.status!.recording, 10);
        await settle(3500);
        await shot(window, dir, "03-inicio-gravando");
        var activePath = shell.status!.recordingPath;
        check("a gravação em andamento não aparece como clipe pronto", on && activePath is not null && !shell.clips.items.Any(i => same(i.path, activePath)), activePath);
        shell.home.recordCommand.Execute(null);
        var off = await until(() => rec is not null, 30);
        shell.core.recordingSaved -= onRec;
        var recListed = rec is not null && await until(() => shell.clips.items.Any(i => same(i.path, rec.path)), 10);
        check("gravação inicia, para e aparece em Clipes", on && off && File.Exists(rec?.path) && recListed, rec is null ? "nenhum recordingSaved" : $"{rec.path}, {rec.seconds:0.0} s");
        facts["gravacao"] = rec?.path;
        return (saved, toast);
    }

    static async Task editor(ShellViewModel shell, MainWindow window, string dir, ClipSaved saved, ToastVm? toast)
    {
        var e = shell.editor;
        var watch = Stopwatch.StartNew();
        if (toast?.action is not null) toast.action.Execute(null);
        else shell.openClip(saved.path);
        var loaded = await until(() => e.isLoaded && e.audioReady && e.frame is not null && e.tracks.All(t => t.peaks is not null), 60);
        check("Abrir no toast leva o clipe para o Editor", loaded && same(e.path, saved.path) && shell.currentPage == e, e.loadError ?? e.subtitle, watch.Elapsed.TotalMilliseconds);
        if (!loaded) return;
        check("Editor mostra as 3 faixas do clipe", e.tracks.Count == 3, string.Join(", ", e.tracks.Select(t => t.name)));
        e.trimIn = 5;
        e.trimOut = 20;
        e.tracks[1].volumeDb = -6;
        e.tracks[2].volumeDb = 3;
        e.seek(8);
        await settle(1500);
        await until(() => !e.mixMeasuring, 20);
        await settle(500);
        await shot(window, dir, "04-editor");
        check("corte e mix no Editor", Math.Abs(e.trimIn - 5) < 0.1 && Math.Abs(e.trimOut - 20) < 0.1, $"{e.selectionText}, {e.mixLufsText} {e.mixPeakText}, faixas {string.Join(" / ", e.tracks.Select(t => t.volumeText + " " + t.lufsText))}");
        var exports = new List<object>();
        foreach (var preset in new[] { ExportPreset.Share, ExportPreset.HighQuality, ExportPreset.Discord, ExportPreset.Original })
        {
            e.exportCommand.Execute(null);
            await until(() => shell.dialog is ExportDialogVm, 5);
            if (shell.dialog is not ExportDialogVm x)
            {
                check($"exporta {preset}", false, "a janela de exportação não abriu");
                continue;
            }
            x.selected = x.options.First(o => o.preset == preset);
            if (preset == ExportPreset.Share)
            {
                await settle(500);
                await shot(window, dir, "05-exportar");
            }
            var w = Stopwatch.StartNew();
            x.startCommand.Execute(null);
            await until(() => x.isDone || x.isFailed, 240);
            var output = x.outputPath;
            check($"exporta {Exporter.title(preset)}", x.isDone && File.Exists(output), x.isDone ? x.resultText : x.errorText, w.Elapsed.TotalMilliseconds);
            exports.Add(new { preset = preset.ToString(), path = output, ok = x.isDone });
            if (preset == ExportPreset.Share)
            {
                await settle(300);
                await shot(window, dir, "06-exportado");
            }
            x.close(true);
            await settle(300);
        }
        facts["exportacoes"] = exports;
    }

    static async Task clips(ShellViewModel shell, MainWindow window, string dir, ClipSaved? saved, List<string> opened)
    {
        var c = shell.clips;
        shell.navigate(c);
        await c.refresh();
        await thumbnails(shell);
        await settle(900);
        foreach (var t in shell.toasts.ToList()) t.dismiss?.Execute(null);
        await settle(300);
        await shot(window, dir, "07-clipes");
        var withThumbs = c.items.Count(i => i.hasThumbnail);
        check("Clipes lista os arquivos reais com miniatura", c.items.Count >= 3 && withThumbs == c.items.Count, $"{c.items.Count} itens, {withThumbs} com miniatura: {string.Join(", ", c.items.Select(i => i.file.name))}");

        if (saved is not null && c.items.FirstOrDefault(i => same(i.path, saved.path)) is { } item)
        {
            c.renameCommand.Execute(item);
            await until(() => shell.dialog is RenameDialogVm, 5);
            if (shell.dialog is RenameDialogVm rd)
            {
                rd.name = "Clipe de teste renomeado";
                await settle(300);
                await shot(window, dir, "08-renomear");
                rd.saveCommand.Execute(null);
                var target = Path.Combine(Path.GetDirectoryName(saved.path)!, "Clipe de teste renomeado" + Path.GetExtension(saved.path));
                var ok = await until(() => File.Exists(target) && !File.Exists(saved.path) && c.items.Any(i => same(i.path, target)), 10);
                var sidecarOk = !File.Exists(Paths.sidecarFor(saved.path));
                check("renomeia o clipe e o .lance.json", ok && sidecarOk, target);
                facts["renomeado"] = target;
            }
            else
            {
                check("renomeia o clipe e o .lance.json", false, "a janela de renomear não abriu");
            }
        }

        var junk = c.items.FirstOrDefault(i => i.file.name == "lixeira-teste");
        if (junk is null)
        {
            check("exclui para a Lixeira", false, "clipe sintético lixeira-teste não encontrado");
        }
        else
        {
            var path = junk.path;
            c.deleteCommand.Execute(junk);
            var gone = await until(() => !File.Exists(path) && !c.items.Any(i => same(i.path, path)), 10);
            check("exclui para a Lixeira", gone, path);
            facts["lixeira"] = path;
        }

        opened.Clear();
        c.openFolderCommand.Execute(null);
        var expected = Paths.clipsDirectory(shell.config);
        var testHome = Environment.GetEnvironmentVariable("LANCE_HOME") ?? "";
        check("Abrir pasta usa a pasta de clipes do core", opened.Count == 1 && same(opened[0], expected) && expected.StartsWith(testHome, StringComparison.OrdinalIgnoreCase), opened.FirstOrDefault());
        await settle(400);
        await shot(window, dir, "09-clipes-depois");
    }

    static async Task settings(ShellViewModel shell, MainWindow window, string dir, string? voiceSamples)
    {
        var s = shell.settings;
        shell.navigate(s);
        await until(() => s.hasConfig, 10);
        await s.loadLists();
        s.section = SettingsSection.Video;
        await settle(900);
        await shot(window, dir, "10-config-video");
        await video(shell, window, dir);
        await buffer(shell, window, dir);
        await audio(shell, window, dir);
        await hotkeys(shell, window, dir);
        await voice(shell, window, dir, voiceSamples);
        await general(shell, window, dir);
    }

    static async Task video(ShellViewModel shell, MainWindow window, string dir)
    {
        var s = shell.settings;
        var v = s.video!;
        var monitor = shell.config!.video.monitorId;
        pick(v.fps, 30);
        var c = await saved(shell);
        check("salvar outra opção não troca o monitor", c.video.monitorId == monitor && v.selectedMonitor?.id == monitor, $"config {c.video.monitorId}, seletor {v.selectedMonitor?.title}, esperado {monitor}");
        if (c.video.monitorId != monitor) throw new InvalidOperationException("o monitor mudou; parando para não capturar outra tela");
        var live = await until(() => Math.Abs(shell.status!.fps - 30) < 2, 20);
        check("FPS 30 salvo no core e aplicado ao vivo", s.saveOk && c.video.fps == 30 && live, $"config {c.video.fps}, status {shell.status!.fps:0.0} fps, {v.fpsHint}");
        await settle(300);
        await shot(window, dir, "11-config-video-30fps");
        pick(v.fps, 60);
        c = await saved(shell);
        live = await until(() => Math.Abs(shell.status!.fps - 60) < 2, 20);
        check("FPS 60 de volta", c.video.fps == 60 && live, $"status {shell.status!.fps:0.0} fps");

        pick(v.captureMethod, CaptureMethod.Duplication);
        c = await saved(shell);
        live = await until(() => shell.status!.captureMethod.Contains("Duplication"), 20);
        check("captura Desktop Duplication aplicada ao vivo", c.video.captureMethod == CaptureMethod.Duplication && live, shell.status!.captureMethod);
        await settle(300);
        await shot(window, dir, "12-config-video-dda");
        pick(v.captureMethod, CaptureMethod.Wgc);
        c = await saved(shell);
        live = await until(() => shell.status!.captureMethod.Contains("Graphics Capture"), 20);
        check("captura Windows Graphics Capture aplicada ao vivo", c.video.captureMethod == CaptureMethod.Wgc && live, shell.status!.captureMethod);
        pick(v.captureMethod, CaptureMethod.Auto);
        c = await saved(shell);
        await settle(2500);
        check("captura Automática salva", c.video.captureMethod == CaptureMethod.Auto && shell.status!.captureMethod.Length > 0, shell.status!.captureMethod);

        v.captureCursor = true;
        c = await saved(shell);
        var on = c.video.captureCursor;
        await settle(1500);
        var running = shell.status!.state == EngineState.Running;
        v.captureCursor = false;
        c = await saved(shell);
        check("Capturar cursor liga e desliga no core", on && !c.video.captureCursor && running, $"estado {shell.status!.state}, {v.cursorHint}");

        foreach (var (codec, name) in new[] { (VideoCodec.H264, "H.264"), (VideoCodec.Av1, "AV1"), (VideoCodec.Hevc, "HEVC") })
        {
            pick(v.codec, codec);
            c = await saved(shell);
            live = await until(() => Friendly.codec(shell.status!.encoder) == name, 20);
            check($"codec {name} aplicado ao vivo", s.saveOk && c.video.codec == codec && live, s.saveOk ? shell.status!.encoder : s.saveText);
        }

        pick(v.resolution, 720);
        c = await saved(shell);
        live = await until(() => shell.status!.height == 720, 20);
        check("resolução 720p aplicada ao vivo", c.video.outputHeight == 720 && live, $"{shell.status!.width}x{shell.status.height}");
        pick(v.resolution, 0);
        c = await saved(shell);
        live = await until(() => shell.status!.height > 720, 20);
        check("resolução nativa de volta", c.video.outputHeight == 0 && live, $"{shell.status!.width}x{shell.status.height}");

        pick(v.quality, 35_000);
        c = await saved(shell);
        live = await until(() => shell.status!.encoder.Contains("35000"), 20);
        check("qualidade Equilibrada (35 Mbps) aplicada", c.video.rateControl.bitrateKbps == 35_000 && live, shell.status!.encoder);
        pick(v.quality, 50_000);
        await saved(shell);
    }

    static async Task buffer(ShellViewModel shell, MainWindow window, string dir)
    {
        var s = shell.settings;
        s.section = SettingsSection.Buffer;
        await settle(700);
        await shot(window, dir, "13-config-buffer");
        var b = s.buffer!;
        var before = shell.status!.bufferTargetSeconds;
        pick(b.duration, 5);
        var c = await saved(shell);
        var live = await until(() => shell.status!.bufferTargetSeconds == 300, 20);
        check("duração do buffer de 5 min aplicada", c.buffer.seconds == 300 && live, $"alvo {shell.status!.bufferTargetSeconds} s");
        pick(b.duration, before / 60 is 2 or 5 or 10 or 20 or 30 ? before / 60 : 2);
        await saved(shell);
        pick(b.storage, BufferStorage.Memory);
        c = await saved(shell);
        var ok = c.buffer.storage == BufferStorage.Memory && s.saveOk;
        await settle(300);
        await shot(window, dir, "14-config-buffer-ram");
        pick(b.storage, BufferStorage.Disk);
        c = await saved(shell);
        check("buffer em RAM e de volta para o disco", ok && c.buffer.storage == BufferStorage.Disk, s.saveText);
    }

    static async Task audio(ShellViewModel shell, MainWindow window, string dir)
    {
        var s = shell.settings;
        s.section = SettingsSection.Audio;
        var count = 0;
        var values = new HashSet<int>();
        void onLevels(Levels l)
        {
            count++;
            foreach (var t in l.tracks)
            {
                if (float.IsFinite(t.rmsDb)) values.Add((int)Math.Round(t.rmsDb * 2));
            }
        }
        shell.core.levelsReceived += onLevels;
        await settle(3000);
        await shot(window, dir, "15-config-audio");
        shell.core.levelsReceived -= onLevels;
        var a = s.audio!;
        check("medidores de nível recebem eventos e se mexem", count >= 10 && values.Count > 1, $"{count} eventos em 3 s, {values.Count} valores distintos, medidores {string.Join(" / ", a.tracks.Select(t => $"{t.level:0}"))} dB");
        check("listAudioDevices preenche os dispositivos", s.devices.Count > 0, $"{s.devices.Count} dispositivos");

        a.tracks[0].addAppCommand.Execute(null);
        await until(() => shell.dialog is AppPickerVm p && !p.loading, 10);
        if (shell.dialog is AppPickerVm picker)
        {
            check("listAudioApps preenche o seletor de apps", picker.apps.Count > 0, $"{picker.apps.Count} apps");
            await settle(500);
            await shot(window, dir, "16-adicionar-app");
            picker.close(false);
            await settle(300);
        }
        else
        {
            check("listAudioApps preenche o seletor de apps", false, "o seletor não abriu");
        }

        var t2 = a.tracks[2];
        var oldName = t2.name;
        t2.name = "Microfone (teste)";
        var c = await saved(shell);
        var renamed = await until(() => shell.status!.audioTracks.Any(t => t.name == "Microfone (teste)"), 4);
        check("renomear faixa vai para o core", c.audio.tracks[2].name == "Microfone (teste)" && s.saveOk, $"config {c.audio.tracks[2].name}; status {(renamed ? "atualizado" : "ainda com os nomes antigos")}: {string.Join(", ", shell.status!.audioTracks.Select(t => t.name))}");
        a.addTrackCommand.Execute(null);
        c = await saved(shell);
        var added = c.audio.tracks.Count == 4 && s.saveOk;
        var addedText = s.saveText;
        await settle(400);
        await shot(window, dir, "17-config-audio-4-faixas");
        a.removeTrack(a.tracks[3]);
        c = await saved(shell);
        check("adicionar e remover faixa", added && c.audio.tracks.Count == 3, addedText);
        t2.name = oldName;
        await saved(shell);
    }

    static async Task hotkeys(ShellViewModel shell, MainWindow window, string dir)
    {
        var s = shell.settings;
        s.section = SettingsSection.Hotkeys;
        await settle(700);
        await shot(window, dir, "18-config-atalhos");
        var hk = s.hotkeys!;
        var mods = ModifierKeys.Control | ModifierKeys.Shift | ModifierKeys.Alt;
        if (hk.bindings.Count < 2)
        {
            check("atalhos: o config de teste precisa de pelo menos 2 atalhos", false, $"{hk.bindings.Count} atalho(s)");
            return;
        }
        var last = hk.bindings[^1];
        var original = last.keys;
        foreach (var (key, expected) in new[] { (Key.F17, "Ctrl+Shift+Alt+F17"), (Key.NumPad7, "Ctrl+Shift+Alt+Numpad7"), (Key.Subtract, "Ctrl+Shift+Alt+NumpadSubtract"), (Key.OemMinus, "Ctrl+Shift+Alt+-"), (Key.OemPeriod, "Ctrl+Shift+Alt+.") })
        {
            var got = KeyCaptureBox.combo(key, mods);
            last.keys = got ?? "";
            var cfg = await saved(shell);
            var core = cfg.hotkeys.FirstOrDefault(h => h.id == last.binding.id)?.keys;
            check($"atalho capturado {expected} aceito pelo core", got == expected && s.saveOk && core == got, $"capturado {got}, core {core}, {s.saveText}");
        }
        last.keys = original;
        await saved(shell);

        var second = hk.bindings[1];
        var secondKeys = second.keys;
        second.keys = hk.bindings[0].keys;
        var c = await saved(shell);
        var core1 = c.hotkeys.FirstOrDefault(h => h.id == second.binding.id)?.keys;
        await settle(300);
        await shot(window, dir, "19-atalhos-repetido");
        check("atalho repetido fica marcado e o resto é salvo", second.warningIsError && core1 == secondKeys && s.saveOk, $"{second.warning} | {s.saveText} | core manteve {core1}");
        second.keys = secondKeys;
        await saved(shell);

        last.keys = "Ctrl+Shift+Alt+F24";
        await saved(shell);
        var busy = await until(() => last.coreWarning?.code == "hotkey.inUse", 10);
        await settle(300);
        await shot(window, dir, "20-atalhos-outro-programa");
        check("atalho em uso por outro programa aparece no atalho", busy && last.warningIsError, last.warning);
        last.keys = original;
        await saved(shell);

        last.keys = "Ctrl+Shift+Alt+Foo";
        await saved(shell);
        await settle(300);
        await shot(window, dir, "21-atalhos-erro-do-core");
        check("erro do core aparece como veio", s.saveFailed && s.saveText.StartsWith("Atalho inválido", StringComparison.Ordinal), s.saveText);
        last.keys = original;
        await saved(shell);
        check("atalhos voltam ao normal", s.saveOk && !hk.hasConflicts, s.saveText);
    }

    static async Task voice(ShellViewModel shell, MainWindow window, string dir, string? voiceSamples)
    {
        var s = shell.settings;
        s.section = SettingsSection.Voice;
        await settle(700);
        await shot(window, dir, "22-config-voz");
        var vv = s.voice!;
        var words = await shell.core.checkWords(["lance", "jarvis", "xqzwy"]);
        check("checkWords responde", words.known.Count + words.unknown.Count == 3, $"conhecidas {string.Join(", ", words.known)}; desconhecidas {string.Join(", ", words.unknown)}");
        vv.newWord = "Lance";
        vv.addWordCommand.Execute(null);
        await until(() => vv.words.Count == 2 || shell.dialog is CalibrationVm, 10);
        await settle(300);
        if (shell.dialog is CalibrationVm extra) extra.close(false);
        var c = await saved(shell);
        var added = c.voice.wakeWords.FirstOrDefault(w => w.word == "Lance");
        check("palavra nova passa pelo checkWords e vai para o core", added is not null, added is null ? s.saveText : $"apelidos [{string.Join(", ", added.aliases)}] {vv.wordMessage}");
        await shot(window, dir, "23-config-voz-palavra");
        if (vv.words.Count > 1)
        {
            vv.remove(vv.words.Last());
            await saved(shell);
        }

        vv.testing = true;
        await settle(1500);
        var target = Environment.GetEnvironmentVariable("LANCE_VOICE_WAV");
        var copied = 0;
        if (voiceSamples is not null && Directory.Exists(voiceSamples) && !string.IsNullOrEmpty(target))
        {
            Directory.CreateDirectory(target);
            foreach (var f in Directory.GetFiles(voiceSamples, "*.wav").OrderBy(f => f))
            {
                File.Copy(f, Path.Combine(target, Path.GetFileName(f)), true);
                copied++;
            }
        }
        var heard = await until(() => vv.heard.Count >= Math.Max(1, copied), 60);
        await settle(500);
        scrollToEnd(window);
        await settle(400);
        await shot(window, dir, "24-config-voz-teste");
        check("teste de voz mostra o voiceHeard ao vivo", heard && copied > 0, string.Join(" | ", vv.heard.Select(x => $"{x.text}: {x.detail}")));
        vv.testing = false;

        _ = vv.calibrate(vv.words[0]);
        await until(() => shell.dialog is CalibrationVm, 5);
        if (shell.dialog is not CalibrationVm cal)
        {
            check("calibração", false, "a janela não abriu");
            return;
        }
        await settle(400);
        await shot(window, dir, "25-calibrar");
        var progress = new List<string>();
        void onProgress(CalibrationProgress p) => progress.Add($"{p.sample}/{p.total} {p.state} {p.heard}".Trim());
        shell.core.calibrationProgress += onProgress;
        var watch = Stopwatch.StartNew();
        cal.startCommand.Execute(null);
        await until(() => progress.Count > 0, 10);
        await settle(1200);
        await shot(window, dir, "26-calibrar-ouvindo");
        await until(() => cal.isDone || cal.isFailed, 60);
        shell.core.calibrationProgress -= onProgress;
        await settle(400);
        await shot(window, dir, "27-calibrar-fim");
        check("calibração mostra o calibrationProgress e termina", progress.Count > 0 && (cal.isDone || cal.isFailed), $"{string.Join("; ", progress)} -> {(cal.isDone ? "apelidos " + string.Join(", ", cal.aliases) : cal.error)}", watch.Elapsed.TotalMilliseconds);
        cal.close(false);
        await settle(300);
        await saved(shell);
    }

    static async Task general(ShellViewModel shell, MainWindow window, string dir)
    {
        var s = shell.settings;
        s.section = SettingsSection.General;
        await settle(700);
        var g = s.general!;
        var core = CoreLocator.find();
        g.startWithWindows = true;
        var written = StartupRegistry.current();
        await settle(300);
        await shot(window, dir, "28-config-geral");
        g.startWithWindows = false;
        var after = StartupRegistry.current();
        var c = await saved(shell);
        check("Iniciar com o Windows grava e apaga HKCU Run Lance", core is not null && written == StartupRegistry.commandFor(core) && after is null && !c.general.startWithWindows, $"gravado {written}; depois {after ?? "(apagado)"}");
        facts["inicializacao"] = written;
        g.playSounds = false;
        g.soundVolume = 20;
        c = await saved(shell);
        var ok = !c.general.playSounds && Math.Abs(c.general.soundVolume - 0.2) < 0.01;
        g.playSounds = true;
        g.soundVolume = 5;
        c = await saved(shell);
        check("sons e volume vão para o core", ok && c.general.playSounds && Math.Abs(c.general.soundVolume - 0.05) < 0.01, $"volume {c.general.soundVolume:0.00}");
    }

    static async Task reconnect(ShellViewModel shell, MainWindow window, string dir, Func<int> statusCount)
    {
        shell.navigate(shell.home);
        await settle(600);
        var killed = 0;
        var pid = (shell.core as CoreClient)?.serverProcessId;
        if (pid is int id)
        {
            try
            {
                using var p = Process.GetProcessById(id);
                if (string.Equals(p.ProcessName, "lance-core", StringComparison.OrdinalIgnoreCase))
                {
                    p.Kill();
                    killed++;
                }
            }
            catch (Exception ex)
            {
                Log.write("teste: não consegui encerrar o core de teste: " + ex.Message);
            }
        }
        var watch = Stopwatch.StartNew();
        var dropped = await until(() => !shell.isConnected, 10);
        await settle(150);
        await shot(window, dir, "29-core-caiu");
        var dropText = shell.connectionText;
        var connected = await until(() => shell.isConnected, 45);
        var mark = statusCount();
        var back = connected && await until(() => statusCount() > mark && shell.status!.state == EngineState.Running, 30);
        check("o core cai e a interface reabre e reconecta", killed == 1 && dropped && back, $"{killed} processo encerrado, estado {dropText}, depois {shell.connectionText}", watch.Elapsed.TotalMilliseconds);
        await until(() => shell.status!.bufferedSeconds >= 3, 20);
        await settle(800);
        await shot(window, dir, "30-inicio-reconectado");
    }
}
