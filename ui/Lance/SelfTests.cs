using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Text.Encodings.Web;
using System.Text.Json;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Media;
using Lance.Core;
using Lance.Editor;
using Lance.Models;
using Lance.Services;
using Lance.ViewModels;
using static Lance.RenderScreens;

namespace Lance;

internal sealed class FakeUpdates : IUpdateSource
{
    public AvailableUpdate? available { get; set; }
    public event Action? availableChanged;
    public int installCount;

    public Task install()
    {
        installCount++;
        return Task.CompletedTask;
    }

    public void raise() => availableChanged?.Invoke();
}

public static partial class SelfTests
{
    sealed class Check
    {
        public string name { get; init; } = "";
        public bool ok { get; init; }
        public string detail { get; init; } = "";
    }

    static readonly List<Check> checks = new();

    static void check(string name, bool ok, string? detail = null)
    {
        checks.Add(new Check { name = name, ok = ok, detail = detail ?? "" });
        Log.write($"autoteste {(ok ? "ok" : "FALHOU")}: {name}{(string.IsNullOrEmpty(detail) ? "" : " | " + detail)}");
    }

    static async Task step(string name, Func<Task> body)
    {
        try
        {
            await body();
        }
        catch (Exception ex)
        {
            check(name + " terminou sem exceção", false, ex.ToString());
        }
    }

    public static async Task run(App app, ShellViewModel shell, MainWindow window, string dir)
    {
        var total = Stopwatch.StartNew();
        var work = Path.Combine(Path.GetFullPath(dir), "work");
        var code = 1;
        try
        {
            Directory.CreateDirectory(work);
            shell.start();
            await until(() => shell.settings.voice is not null, 10);
            await step("log", () => logRotation());
            await step("mutex", () => mutexName());
            await step("core encerrado", () => coreStopped());
            await step("merge", () => merge());
            await step("renomear", () => renameFiles(work));
            await step("pcm", () => pcmLease(work));
            var clips = await makeClips(work);
            if (clips is not null)
            {
                await step("ffmpeg cancelado", () => cancelReleasesFile(work, clips.Value.small));
                await step("exportar", () => exports(work, clips.Value.small, clips.Value.big));
                await step("vídeo no fim", () => endSeek(clips.Value.small));
                await step("editor", () => editorRace(shell, clips.Value.small, clips.Value.big));
            }
            await step("calibração", () => calibrationAfterAdd(shell));
            await step("idioma: dicionários", () => stringParity());
            await step("idioma: chaves usadas", () => keyUsage());
            await step("idioma: formatos", () => formats(shell));
            await step("idioma: pastas antigas", () => legacyFolders(work));
            await step("idioma: troca ao vivo", () => liveSwitch(shell, window, clips?.small));
            await step("idioma: voz", () => voiceLanguage(shell));
            await step("idioma: erros do core", () => coreErrors(shell));
            await step("desfazer depois de salvar", () => revertAfterSave(shell));
            await step("teste de voz", () => voiceTestReset(shell));
            await step("changelog", () => changelog());
            await step("versões", () => versions());
            await step("novidades automáticas", () => autoShow());
            await step("janela de novidades", () => whatsNewWindow(shell));
            await step("atualização: contrato", () => updateContract());
            await step("atualização: aviso e novidades", () => updateBanner(shell));
            await step("atualização: configurações", () => updateSettings(shell));
            await step("fechar: decisão", () => closeDecision());
            await step("fechar: diálogo", () => closeDialog(shell));
            await step("fechar: bandeja", () => tray(shell, window));
            await step("fechar: sair por completo", () => quitCore(shell));
            await step("barra de título", () => titleBarGeometry(window));
            await step("fundo da janela", () => backdrops(window));
            await step("mutex da UI", () => uiMutex());
            await step("salvar ao fechar", () => flushOnClose(shell));
            await step("mudança externa", () => externalChange(shell));
            await step("atualização: fecha a janela", () => updateClosesWindow(shell, window));
            code = checks.Any(c => !c.ok) ? 1 : 0;
        }
        catch (Exception ex)
        {
            check("autoteste terminou sem exceção", false, ex.ToString());
        }
        finally
        {
            shell.editor.unload();
            try
            {
                var options = new JsonSerializerOptions { WriteIndented = true, Encoder = JavaScriptEncoder.UnsafeRelaxedJsonEscaping };
                File.WriteAllText(Path.Combine(dir, "selftests.json"), JsonSerializer.Serialize(new { checks, seconds = Math.Round(total.Elapsed.TotalSeconds, 1) }, options));
            }
            catch (Exception ex)
            {
                Log.write("selftests.json: " + ex.Message);
            }
            await Task.Delay(800);
            try { if (Directory.Exists(work)) Directory.Delete(work, true); } catch (Exception ex) { Log.write("limpeza: " + ex.Message); }
            Log.write($"autoteste: {checks.Count(c => c.ok)} ok, {checks.Count(c => !c.ok)} falhas em {total.Elapsed.TotalSeconds:0} s");
            app.Shutdown(code);
        }
    }

    static Task logRotation()
    {
        var before = Log.maxLogBytes;
        Log.maxLogBytes = 4096;
        try
        {
            for (var i = 0; i < 300; i++) Log.write("linha de teste de rotação " + i + " " + new string('x', 40));
        }
        finally
        {
            Log.maxLogBytes = before;
        }
        var size = new FileInfo(Log.file).Length;
        check("ui.log gira ao passar do limite", File.Exists(Log.file + ".1") && size < 4096 + 64 * 120, $"ui.log {size} bytes");
        return Task.CompletedTask;
    }

    static Task mutexName()
    {
        var a = CoreLocator.instanceMutexFor(@"\\.\pipe\lance-core");
        var b = CoreLocator.instanceMutexFor(@"\.\pipe\lance-int-av0");
        var c = CoreLocator.instanceMutexFor("lance-test-x");
        check("nome do mutex igual ao do core", a == @"Local\LanceCore" && b == @"Local\LanceCore-lance-int-av0" && c == @"Local\LanceCore-lance-test-x", $"{a} | {b} | {c}");
        var before = CoreLocator.isRunning();
        bool during;
        using (new Mutex(false, CoreLocator.instanceMutex)) during = CoreLocator.isRunning();
        var after = CoreLocator.isRunning();
        check("isRunning olha só o mutex do pipe de teste", !before && during && !after, $"antes {before}, com mutex {during}, depois {after} ({CoreLocator.instanceMutex})");
        return Task.CompletedTask;
    }

    static Task coreStopped()
    {
        foreach (var name in new[] { Events.shuttingDown, Events.coreExiting })
        {
            using var client = new CoreClient(true);
            client.handleLineForTest("{\"event\":\"" + name + "\",\"data\":{\"reason\":\"user\"}}");
            client.unreachableForTest();
            check($"evento {name} deixa o core parado sem relançar", client.coreStoppedByUser && client.connection == CoreConnection.Stopped, client.connection.ToString());
        }
        using var crashed = new CoreClient(false);
        crashed.unreachableForTest();
        check("sem o evento, queda não vira Parado", !crashed.coreStoppedByUser && crashed.connection == CoreConnection.Unavailable, crashed.connection.ToString());
        return Task.CompletedTask;
    }

    static Task merge()
    {
        var origin = new Config();
        var mine = origin.clone();
        var theirs = origin.clone();
        mine.video.fps = 30;
        mine.general.soundVolume = 0.33f;
        theirs.voice.enabled = !origin.voice.enabled;
        theirs.buffer.enabled = !origin.buffer.enabled;
        theirs.general.soundVolume = 0.9f;
        var r = ConfigMerge.merge(origin, mine, theirs);
        check("merge mantém a edição local e a mudança externa", r.video.fps == 30 && r.voice.enabled == theirs.voice.enabled && r.buffer.enabled == theirs.buffer.enabled && Math.Abs(r.general.soundVolume - 0.33f) < 0.001 && r.video.monitorId == origin.video.monitorId, $"fps {r.video.fps}, voz {r.voice.enabled}, buffer {r.buffer.enabled}, volume {r.general.soundVolume}");
        return Task.CompletedTask;
    }

    static Task renameFiles(string work)
    {
        var dir = Directory.CreateDirectory(Path.Combine(work, "rename")).FullName;
        var discarded = new List<string>();
        var before = ClipFiles.discard;
        ClipFiles.discard = p => { discarded.Add(p); File.Delete(p); };
        try
        {
            var clip = Path.Combine(dir, "x.mkv");
            File.WriteAllText(clip, "clip");
            File.WriteAllText(Paths.sidecarFor(clip), "{\"own\":true}");
            File.WriteAllText(Path.Combine(dir, "Ace.lance.json"), "{\"orphan\":true}");
            var target = Path.Combine(dir, "Ace.mkv");
            ClipFiles.rename(clip, target);
            var sidecar = File.ReadAllText(Paths.sidecarFor(target));
            check("renomear sobre sidecar órfão leva o sidecar certo", File.Exists(target) && !File.Exists(clip) && sidecar.Contains("own") && !File.Exists(Paths.sidecarFor(clip)) && discarded.Count == 1, sidecar);
            var upper = Path.Combine(dir, "ACE.mkv");
            ClipFiles.rename(target, upper);
            var names = Directory.GetFiles(dir).Select(Path.GetFileName).OrderBy(n => n).ToList();
            check("renomear só a caixa das letras funciona", names.SequenceEqual(new[] { "ACE.lance.json", "ACE.mkv" }), string.Join(", ", names));
            var other = Path.Combine(dir, "y.mkv");
            File.WriteAllText(other, "y");
            File.WriteAllText(Paths.sidecarFor(other), "{\"y\":true}");
            var failed = false;
            using (File.Open(other, FileMode.Open, FileAccess.Read, FileShare.None))
            {
                try { ClipFiles.rename(other, Path.Combine(dir, "z.mkv")); }
                catch (IOException) { failed = true; }
            }
            check("falha ao mover o clipe desfaz o sidecar", failed && File.Exists(Paths.sidecarFor(other)) && !File.Exists(Path.Combine(dir, "z.lance.json")), string.Join(", ", Directory.GetFiles(dir).Select(Path.GetFileName)));
        }
        finally
        {
            ClipFiles.discard = before;
        }
        return Task.CompletedTask;
    }

    static async Task pcmLease(string work)
    {
        var file = Path.Combine(work, "big.f32");
        var frames = 40_000_000L;
        using (var fs = new FileStream(file, FileMode.Create, FileAccess.Write))
        {
            fs.SetLength(frames * 8);
        }
        var crashes = 0;
        var built = 0;
        var cancelled = 0;
        for (var i = 0; i < 6; i++)
        {
            var track = PcmTrack.open(file);
            var task = Task.Run(() => WaveformPeaks.build(track));
            await Task.Delay(2 + i * 4);
            track.Dispose();
            try
            {
                var p = await task;
                if (p.count > 0) built++;
            }
            catch (OperationCanceledException)
            {
                cancelled++;
            }
            catch (Exception)
            {
                crashes++;
            }
        }
        check("Dispose durante o build não derruba o processo", crashes == 0 && built + cancelled == 6, $"{built} completos, {cancelled} cancelados");
        var t2 = PcmTrack.open(file);
        using var cts = new CancellationTokenSource();
        var watch = Stopwatch.StartNew();
        var running = Task.Run(() => WaveformPeaks.build(t2, cts.Token));
        await Task.Delay(5);
        cts.Cancel();
        t2.Dispose();
        var stopped = false;
        try { await running; } catch (OperationCanceledException) { stopped = true; }
        check("build cancelado para logo e o mapa é liberado", stopped && watch.ElapsedMilliseconds < 2000 && tryDelete(file), $"{watch.ElapsedMilliseconds} ms");
    }

    static bool tryDelete(string file)
    {
        try
        {
            File.Delete(file);
            return !File.Exists(file);
        }
        catch (Exception)
        {
            return false;
        }
    }

    static async Task<(string small, string big)?> makeClips(string work)
    {
        var small = Path.Combine(work, "small.mkv");
        var big = Path.Combine(work, "long.mkv");
        var okSmall = await synth(small, 5, 2);
        var okLong = await synth(big, 300, 2);
        check("clipes sintéticos criados", okSmall && okLong, Ffmpeg.ffmpeg);
        return okSmall && okLong ? (small, big) : null;
    }

    static async Task<bool> synth(string path, int seconds, int tracks)
    {
        foreach (var codec in new[] { "hevc_nvenc", "mpeg4" })
        {
            var args = new List<string> { "-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-f", "lavfi", "-i", $"testsrc2=s=320x180:r=30:d={seconds}" };
            for (var i = 0; i < tracks; i++) args.AddRange(["-f", "lavfi", "-i", $"sine=frequency={440 + i * 220}:sample_rate=48000:duration={seconds}"]);
            args.AddRange(["-map", "0:v"]);
            for (var i = 0; i < tracks; i++) args.AddRange(["-map", $"{i + 1}:a"]);
            args.AddRange(["-c:v", codec, "-c:a", "pcm_s16le", path]);
            var r = await Ffmpeg.run(Ffmpeg.ffmpeg, args);
            if (r.exitCode == 0 && File.Exists(path)) return true;
            Log.write("autoteste: " + codec + " falhou: " + MediaProbe.firstLine(r.stderr));
        }
        return false;
    }

    static async Task cancelReleasesFile(string work, string small)
    {
        var copy = Path.Combine(work, "busy.mkv");
        File.Copy(small, copy, true);
        using var cts = new CancellationTokenSource();
        var running = Ffmpeg.run(Ffmpeg.ffmpeg, ["-hide_banner", "-loglevel", "error", "-nostdin", "-re", "-stream_loop", "-1", "-i", copy, "-f", "null", "-"], cts.Token);
        await Task.Delay(700);
        cts.Cancel();
        var moved = Path.Combine(work, "busy2.mkv");
        string? error = null;
        try { File.Move(copy, moved); } catch (Exception ex) { error = ex.Message; }
        try { await running; } catch (OperationCanceledException) { }
        check("cancelar o ffmpeg libera o arquivo na hora", error is null && File.Exists(moved), error);
        tryDelete(moved);
        tryDelete(copy);
    }

    static async Task exports(string work, string small, string big)
    {
        var media = await MediaProbe.probe(small);
        var request = Exporter.fromClip(small, media, null, ExportPreset.Original, small);
        var size = new FileInfo(small).Length;
        var r = await Exporter.run(request, null, CancellationToken.None);
        check("exportar sobre o próprio clipe é recusado", !r.ok && File.Exists(small) && new FileInfo(small).Length == size, r.error);

        var echo = Log.echo;
        var cliSame = ExportCli.run([small, "original", small]);
        var existing = Path.Combine(work, "existing.mkv");
        File.WriteAllText(existing, "keep");
        var cliExisting = ExportCli.run([small, "original", existing]);
        Log.echo = echo;
        check("CLI recusa saída igual à entrada e saída existente", cliSame == 2 && cliExisting == 2 && File.Exists(small) && File.ReadAllText(existing) == "keep", $"{cliSame} {cliExisting}");

        var junk = Path.Combine(work, "junk.mkv");
        File.WriteAllText(junk, "isso não é vídeo");
        var bad = new ExportRequest { input = junk, output = existing, preset = ExportPreset.Original, inSeconds = 0, outSeconds = 3, media = media };
        var rb = await Exporter.run(bad, null, CancellationToken.None);
        var leftovers = Directory.GetFiles(work, "*" + Exporter.partMarker + ".*");
        check("falha do ffmpeg não mexe no arquivo existente", !rb.ok && File.ReadAllText(existing) == "keep" && leftovers.Length == 0, rb.error);

        var output = Path.Combine(work, "out", "ok_original.mkv");
        var good = Exporter.fromClip(small, media, null, ExportPreset.Original, output);
        var rg = await Exporter.run(good, null, CancellationToken.None);
        check("exportação normal grava o arquivo final sem sobras", rg.ok && File.Exists(output) && new FileInfo(output).Length > 0 && Directory.GetFiles(Path.GetDirectoryName(output)!, "*" + Exporter.partMarker + ".*").Length == 0, rg.error ?? $"{rg.size} bytes");

        var longMedia = await MediaProbe.probe(big);
        var slow = Path.Combine(work, "out", "slow.mp4");
        var slowRequest = Exporter.fromClip(big, longMedia, null, ExportPreset.HighQuality, slow);
        using var cts = new CancellationTokenSource();
        var running = Exporter.run(slowRequest, null, cts.Token);
        var part = Exporter.partFor(slow);
        var started = await until(() => File.Exists(part) && new FileInfo(part).Length > 0 || running.IsCompleted, 20);
        cts.Cancel();
        Exporter.deleteActiveParts();
        var goneNow = !File.Exists(part);
        var rs = await running;
        check("fechar durante a exportação apaga o parcial e não deixa arquivo final", started && goneNow && rs.cancelled && !File.Exists(slow), $"parcial apagado na hora: {goneNow}, resultado {(rs.ok ? "ok" : rs.error)}");

        var stale = Path.Combine(work, "out", "old" + Exporter.partMarker + ".mp4");
        var fresh = Path.Combine(work, "out", "new" + Exporter.partMarker + ".mp4");
        File.WriteAllText(stale, "x");
        File.WriteAllText(fresh, "x");
        File.SetLastWriteTimeUtc(stale, DateTime.UtcNow.AddHours(-1));
        var removed = Exporter.cleanupParts([Path.Combine(work, "out")], TimeSpan.FromMinutes(2));
        check("limpeza apaga parciais antigos e mantém os recentes", removed == 1 && !File.Exists(stale) && File.Exists(fresh), removed.ToString());

        var previous = UiSettings.current.exportDirectory;
        try
        {
            var letter = "QRSTUVWXYZ".Select(c => c + @":\").FirstOrDefault(d => !Directory.Exists(d));
            if (letter is not null)
            {
                UiSettings.current.exportDirectory = Path.Combine(letter, "Lance", "Exportados");
                var dialog = new ExportDialogVm(Exporter.fromClip(small, media, null, ExportPreset.Original, ""));
                dialog.startCommand.Execute(null);
                await until(() => dialog.stage != ExportStage.Choose, 5);
                await until(() => dialog.stage != ExportStage.Running, 10);
                check("exportar para disco removido termina em Falhou com os botões de fechar", dialog.stage == ExportStage.Failed && dialog.isChoosing && !dialog.isRunning, dialog.errorText);
            }
            var blocker = Path.Combine(work, "blocker.txt");
            File.WriteAllText(blocker, "x");
            UiSettings.current.exportDirectory = Path.Combine(blocker, "sub");
            var dialog2 = new ExportDialogVm(Exporter.fromClip(small, media, null, ExportPreset.Original, ""));
            dialog2.startCommand.Execute(null);
            await until(() => dialog2.stage is ExportStage.Failed or ExportStage.Done, 10);
            check("pasta impossível de criar termina em Falhou", dialog2.stage == ExportStage.Failed && dialog2.isChoosing, dialog2.errorText);
        }
        finally
        {
            UiSettings.current.exportDirectory = previous;
            UiSettings.current.save();
        }
    }

    static async Task endSeek(string small)
    {
        var media = await MediaProbe.probe(small);
        var decoder = new VideoDecoder(small, media.width, media.height, media.fps, 320, media.duration);
        try
        {
            var got = false;
            decoder.start(media.duration, true);
            await until(() => { if (decoder.tryTake(0, true, out _, out var slot, out _)) { decoder.release(slot); got = true; } return got || decoder.finished; }, 10);
            check("quadro no fim do clipe aparece e não desliga a GPU", got && (media.videoCodec != "hevc" || !VideoDecoder.hardwareDisabled), $"{media.videoCodec}, duração {media.duration:0.000}, gpu desligada {VideoDecoder.hardwareDisabled}");
        }
        finally
        {
            decoder.Dispose();
        }
    }

    static async Task editorRace(ShellViewModel shell, string small, string big)
    {
        var e = shell.editor;
        var watch = Stopwatch.StartNew();
        _ = e.load(big);
        await until(() => e.isLoaded, 20);
        var loadedAt = watch.Elapsed.TotalMilliseconds;
        await until(() => e.audioReady, 60);
        var readyAfter = watch.Elapsed.TotalMilliseconds - loadedAt;
        e.unload();
        var smallMedia = await MediaProbe.probe(small);
        var smallPeaks = (int)Math.Ceiling(smallMedia.duration * PcmTrack.sampleRate / WaveformPeaks.bucketFrames);
        var wrong = 0;
        var iterations = 0;
        for (var d = Math.Max(0, readyAfter - 260); d <= readyAfter + 40; d += 30)
        {
            iterations++;
            _ = e.load(big);
            await until(() => e.isLoaded, 20);
            await Task.Delay(TimeSpan.FromMilliseconds(d));
            _ = e.load(small);
            await until(() => e.audioReady && string.Equals(e.path, small, StringComparison.OrdinalIgnoreCase), 30);
            await Task.Delay(150);
            if (e.tracks.Any(t => t.peaks is null || Math.Abs(t.peaks.count - smallPeaks) > 2)) wrong++;
        }
        _ = e.load(big);
        await until(() => e.isLoaded, 20);
        await Task.Delay(TimeSpan.FromMilliseconds(readyAfter * 0.9));
        e.unload();
        await Task.Delay(TimeSpan.FromMilliseconds(readyAfter + 1500));
        check("trocar de clipe no meio do áudio não quebra nem mistura faixas", wrong == 0 && !e.audioReady && !e.isLoaded, $"{iterations} trocas, áudio pronto {readyAfter:0} ms após abrir, {wrong} com ondas erradas");
        var cache = Directory.Exists(Paths.cache) ? Directory.GetDirectories(Paths.cache).Length : 0;
        check("cache de áudio é apagado depois de fechar", cache == 0, $"{cache} pastas");
    }

    static async Task calibrationAfterAdd(ShellViewModel shell)
    {
        var s = shell.settings;
        var mock = (MockCore)shell.core;
        s.section = SettingsSection.Voice;
        shell.navigate(s);
        var vv = s.voice!;
        vv.newWord = "Xqzwy";
        vv.addWordCommand.Execute(null);
        await until(() => shell.dialog is CalibrationVm, 10);
        if (shell.dialog is not CalibrationVm cal)
        {
            check("calibração abre ao adicionar palavra desconhecida", false);
            return;
        }
        await Task.Delay(1500);
        await until(() => !s.hasPendingSave, 10);
        var reloaded = !ReferenceEquals(vv, s.voice);
        cal.startCommand.Execute(null);
        await until(() => cal.isDone || cal.isFailed, 20);
        cal.saveCommand.Execute(null);
        await until(() => shell.dialog is null, 5);
        await Task.Delay(900);
        await until(() => !s.hasPendingSave, 10);
        await Task.Delay(300);
        var word = mock.currentConfig.voice.wakeWords.FirstOrDefault(w => w.word == "Xqzwy");
        var sent = mock.lastSetConfig?.voice.wakeWords.FirstOrDefault(w => w.word == "Xqzwy");
        var lang = VoiceLanguage.effective(mock.currentConfig);
        var guess = lang == Loc.english ? "jarvis" : "jarbas";
        check("calibração da palavra nova chega ao core mesmo depois do recarregamento", reloaded && word is not null && word.aliasesFor(lang).Contains(guess) && sent is not null && sent.aliasesFor(lang).Contains(guess), $"recarregou {reloaded}; idioma {lang}; core [{string.Join(", ", word?.aliasesFor(lang) ?? [])}]");
        var live = s.voice!.words.FirstOrDefault(w => w.text == "Xqzwy");
        if (live is not null) s.voice.remove(live);
        await Task.Delay(900);
        await until(() => !s.hasPendingSave, 10);
    }

    static async Task voiceTestReset(ShellViewModel shell)
    {
        var s = shell.settings;
        var mock = (MockCore)shell.core;
        shell.navigate(s);
        s.section = SettingsSection.Voice;
        s.voice!.testing = true;
        await Task.Delay(100);
        var on = mock.isVoiceTesting;
        shell.navigate(shell.home);
        await Task.Delay(100);
        check("sair de Configurações desliga o teste de voz", on && !mock.isVoiceTesting && !s.voice.testing);
        shell.navigate(s);
        s.voice.testing = true;
        var other = mock.currentConfig;
        other.voice.sensitivity = Math.Abs(other.voice.sensitivity - 0.5f) < 0.01 ? 0.6f : 0.5f;
        s.onConfig(other);
        await Task.Delay(150);
        check("recarregar o config mantém o teste de voz ligado e visível", s.voice.testing && mock.isVoiceTesting);
        await shell.prepareClose();
        check("fechar a janela desliga o teste de voz", !mock.isVoiceTesting);
    }

    const string sampleChangelog = """
        # Changelog

        ## [Unreleased]
        - not released yet

        ## [1.2.0] - 2026-12-10
        - First **bold** item with `code`
          and a continuation line
        * See [the guide](https://example.com/guide)

        ### pt-BR
        - Primeiro item
        - Segundo item

        ## [1.10.0]
        - Ten

        ## [x.y]
        - broken heading
        """;

    static Task changelog()
    {
        var list = Changelog.parse(sampleChangelog);
        var order = string.Join(", ", list.Select(e => e.version));
        check("changelog: 2 versões em ordem decrescente", list.Count == 2 && list[0].version == "1.10.0" && list[1].version == "1.2.0" && list[1].date == new DateOnly(2026, 12, 10) && list[0].date is null, order);
        var e = list.FirstOrDefault(x => x.version == "1.2.0");
        var en = e?.notesFor("en") ?? [];
        var pt = e?.notesFor("pt-BR") ?? [];
        var fr = e?.notesFor("fr") ?? [];
        check("changelog: inglês, pt-BR e volta ao inglês", pt.SequenceEqual(["Primeiro item", "Segundo item"]) && en.SequenceEqual(["First bold item with code and a continuation line", "See the guide"]) && fr.SequenceEqual(en), string.Join(" | ", en) + " || " + string.Join(" | ", pt));
        var embedded = Changelog.embedded;
        var current = Changelog.parseVersion(AppInfo.version);
        var sorted = embedded.Zip(embedded.Skip(1)).All(p => p.First.number >= p.Second.number);
        check("changelog embutido tem a versão do build", embedded.Count > 0 && embedded.Any(x => x.number == current) && sorted, $"versão {AppInfo.version}; entradas: {string.Join(", ", embedded.Select(x => x.version))}");
        return Task.CompletedTask;
    }

    static Task versions()
    {
        var a = Changelog.compare("v1.2.0", "1.10.0");
        var b = Changelog.parseVersion("1.2.0-beta+abc");
        var c = Changelog.parseVersion("nope");
        var d = Changelog.compare("1.0", "1.0.0");
        var e = Changelog.compare("junk", "0.0.1");
        check("versões comparam por número", a < 0 && b == new Version(1, 2, 0) && c is null && d == 0 && e < 0, $"{a} {b} {c} {d} {e}");
        return Task.CompletedTask;
    }

    static Task autoShow()
    {
        var cur = "2.0.0";
        var both = Changelog.parse("## [2.0.0] - 2026-12-01\n- two\n\n## [1.5.0]\n- one and a half\n");
        var old = Changelog.parse("## [1.5.0]\n- one and a half\n");
        var rows = new (string lastSeen, bool upgraded, IReadOnlyList<ChangelogEntry> entries, bool expected)[]
        {
            ("", false, both, false),
            ("", true, both, true),
            ("1.0.0", false, both, true),
            ("2.0.0", false, both, false),
            ("3.0.0", false, both, false),
            ("1.9.0", false, old, false),
            ("garbage", false, both, false)
        };
        var wrong = rows.Where(r => WhatsNew.shouldAutoShow(r.lastSeen, cur, r.upgraded, r.entries) != r.expected).Select(r => $"'{r.lastSeen}'/{r.upgraded}").ToList();
        check("novidades abrem sozinhas só depois de atualizar", wrong.Count == 0, wrong.Count == 0 ? $"{rows.Length} casos" : "errados: " + string.Join(", ", wrong));
        return Task.CompletedTask;
    }

    sealed class DummyDialog : DialogVm
    {
    }

    static string? uiJson(string name)
    {
        try
        {
            using var doc = JsonDocument.Parse(File.ReadAllText(UiSettings.file));
            return doc.RootElement.TryGetProperty(name, out var v) ? v.ToString() : null;
        }
        catch (Exception ex)
        {
            return "erro: " + ex.Message;
        }
    }

    static async Task whatsNewWindow(ShellViewModel shell)
    {
        var fake = new FakeUpdates { available = new AvailableUpdate { version = "9.9.9", notes = "- a\n- b" } };
        shell.attachUpdates(fake);
        shell.openWhatsNew();
        await settle(300);
        var vm = shell.dialog as WhatsNewVm;
        var seen = uiJson("lastSeenVersion");
        check("novidades mostram a atualização no topo e marcam como vista", vm is not null && vm.entries.Count > 0 && vm.entries[0].isUpdate && vm.entries[0].bullets.Count == 2 && vm.hasUpdate && vm.updateVersion == "9.9.9" && shell.whatsNewBadge && shell.updateBadgeText == "Version 9.9.9 available" && seen == AppInfo.version, $"entradas {vm?.entries.Count}, badge {shell.whatsNewBadge}, texto '{shell.updateBadgeText}', vista {seen}");
        vm?.updateCommand.Execute(null);
        await until(() => fake.installCount == 1 && shell.dialog is null, 3);
        check("Atualizar agora fecha a janela e instala", fake.installCount == 1 && shell.dialog is null, $"instalações {fake.installCount}");
        var other = new DummyDialog();
        _ = shell.showDialog(other);
        shell.openWhatsNew();
        var kept = ReferenceEquals(shell.dialog, other);
        other.close(false);
        await settle(100);
        check("novidades não substituem outro diálogo aberto", kept && shell.dialog is null);
        fake.available = null;
        fake.raise();
        await settle(100);
        check("sem atualização e já vistas, o ponto some", !shell.whatsNewBadge && shell.updateBadgeText is null);
    }

    static async Task updateContract()
    {
        const string json = "{\"state\":\"downloading\",\"current\":\"1.0.0\",\"latest\":\"1.1.0\",\"notes\":\"- a\",\"publishedAt\":\"2026-12-20T12:00:00Z\",\"pageUrl\":\"https://github.com/o/r/releases/tag/v1.1.0\",\"downloaded\":5,\"total\":121705130,\"lastCheck\":\"2026-12-20T09:30:00\",\"mode\":\"portable\",\"blockedBy\":\"recording\",\"errorCode\":\"\",\"error\":\"\",\"attempts\":2,\"canInstall\":false,\"justUpdatedFrom\":\"0.9.0\"}";
        var i = JsonSerializer.Deserialize<UpdateInfo>(json, Json.options)!;
        check("atualização: UpdateInfo lê o JSON do core", i.state == UpdateState.Downloading && i.latest == "1.1.0" && i.downloaded == 5 && i.total == 121705130 && i.mode == "portable" && i.blockedBy == "recording" && i.attempts == 2 && !i.canInstall && i.justUpdatedFrom == "0.9.0", JsonSerializer.Serialize(i, Json.options));
        var names = Enum.GetValues<UpdateState>().Select(s => JsonSerializer.Serialize(s, Json.options).Trim('"')).ToList();
        check("atualização: estados em camelCase como no Rust", string.Join(",", names) == "idle,disabled,checking,available,downloading,ready,installing,failed", string.Join(",", names));
        var c = JsonSerializer.Deserialize<Config>("{\"general\":{\"language\":\"en\"}}", Json.options)!;
        var text = JsonSerializer.Serialize(new Config(), Json.options);
        var custom = JsonSerializer.Deserialize<Config>("{\"updates\":{\"check\":true,\"auto\":false,\"skipVersion\":\"1.2.0\",\"future\":1}}", Json.options)!;
        var back = JsonSerializer.Serialize(custom, Json.options);
        check("atualização: config.updates com padrões e campos desconhecidos preservados", c.updates.check && c.updates.auto && c.updates.skipVersion == "" && text.Contains("\"updates\":{\"check\":true,\"auto\":true,\"skipVersion\":\"\"}") && !custom.updates.auto && custom.updates.skipVersion == "1.2.0" && back.Contains("\"future\":1"), back);
        var accepted = JsonSerializer.Deserialize<InstallAccepted>("{\"accepted\":true,\"state\":\"installing\"}", Json.options)!;
        check("atualização: InstallAccepted", accepted.accepted && accepted.state == UpdateState.Installing);
        check("atualização: nomes de método e evento", Methods.getUpdate == "getUpdate" && Methods.checkUpdates == "checkUpdates" && Methods.installUpdate == "installUpdate" && Events.updateChanged == "updateChanged");
        using var client = new CoreClient(false);
        UpdateInfo? got = null;
        var down = 0;
        client.updateChanged += u => got = u;
        client.shuttingDown += () => down++;
        client.handleLineForTest("{\"event\":\"updateChanged\",\"data\":" + json + "}");
        client.handleLineForTest("{\"event\":\"shuttingDown\",\"data\":null}");
        await until(() => got is not null && down == 1, 3);
        check("atualização: CoreClient entrega updateChanged e shuttingDown", got?.latest == "1.1.0" && got.state == UpdateState.Downloading && down == 1 && client.coreStoppedByUser, $"recebido {got?.latest}, shuttingDown {down}");
    }

    static async Task updateBanner(ShellViewModel shell)
    {
        var mock = (MockCore)shell.core;
        var u = shell.updater;
        var exits = 0;
        var originalExit = shell.exitForUpdate;
        shell.exitForUpdate = () => { exits++; return Task.CompletedTask; };
        shell.attachUpdates(u);
        mock.exitOnInstall = false;
        try
        {
            foreach (var t in shell.toasts.ToList()) t.dismiss?.Execute(null);
            mock.setUpdate(MockCore.sampleUpdate(UpdateState.Ready));
            await until(() => u.state == UpdateState.Ready, 3);
            check("atualização: pronta mostra o aviso na barra lateral", u.showBanner && u.showBannerButtons && u.bannerTitle == "Update ready" && u.bannerVersion == "v1.1.0" && u.installCommand.CanExecute(null) && shell.whatsNewBadge && shell.updateBadgeText is null && shell.updates?.available?.version == "1.1.0", $"aviso {u.showBanner}, título '{u.bannerTitle}', badge '{shell.updateBadgeText}'");
            u.laterCommand.Execute(null);
            await settle(100);
            check("atualização: Depois esconde o aviso e deixa a legenda do Novidades", !u.showBanner && shell.updateBadgeText == "Version 1.1.0 available" && shell.whatsNewBadge, $"aviso {u.showBanner}, legenda '{shell.updateBadgeText}'");

            shell.openWhatsNew();
            await settle(300);
            var vm = shell.dialog as WhatsNewVm;
            var entry = vm?.entries.FirstOrDefault();
            check("atualização: Novidades mostra as notas da nova versão no topo", vm is { hasUpdate: true } && entry is { isUpdate: true } && entry.bullets.Count == 3 && entry.bullets[0].StartsWith("Clips can be trimmed") && entry.dateText is not null, $"bullets [{string.Join(" | ", entry?.bullets ?? [])}], data {entry?.dateText}");
            var before = mock.installUpdateCount;
            vm?.updateCommand.Execute(null);
            await until(() => mock.installUpdateCount == before + 1 && exits == 1, 3);
            check("atualização: Atualizar agora chama installUpdate e o estado installing fecha a UI", mock.installUpdateCount == before + 1 && shell.dialog is null && exits == 1 && shell.closingForUpdate && u.state == UpdateState.Installing, $"installUpdate {mock.installUpdateCount - before}, saídas {exits}, estado {u.state}");
            shell.closingForUpdate = false;

            mock.setUpdate(MockCore.sampleUpdate(UpdateState.Installing));
            await settle(200);
            check("atualização: installing repetido não fecha de novo", exits == 1, $"saídas {exits}");
            mock.setUpdate(new UpdateInfo { current = AppInfo.version, mode = "installed" });
            await settle(100);
            u.apply(MockCore.sampleUpdate(UpdateState.Installing), false);
            await settle(100);
            check("atualização: installing vindo do getUpdate não fecha a UI", exits == 1 && !shell.closingForUpdate);

            var blocked = MockCore.sampleUpdate(UpdateState.Ready);
            blocked.blockedBy = "recording";
            mock.setUpdate(blocked);
            await settle(200);
            var disabled = !u.installCommand.CanExecute(null);
            await u.install();
            await settle(200);
            var busyText = Loc.f("core.update.busy", "a recording is in progress");
            check("atualização: gravando bloqueia e o erro do core vem traduzido", disabled && u.bannerText == "Waits until the recording ends." && !u.installRequested && shell.toasts.Any(t => t.isError && t.message == busyText), $"desabilitado {disabled}, texto '{u.bannerText}', toasts [{string.Join(" | ", shell.toasts.Select(t => t.message))}]");

            mock.exitOnInstall = true;
            mock.setUpdate(MockCore.sampleUpdate(UpdateState.Ready));
            await settle(200);
            mock.setUpdate(MockCore.sampleUpdate(UpdateState.Downloading));
            await settle(100);
            await u.install();
            mock.raiseShuttingDown();
            await until(() => exits == 2, 3);
            check("atualização: shuttingDown depois de Atualizar agora fecha a UI", exits == 2 && shell.closingForUpdate, $"saídas {exits}");
            shell.closingForUpdate = false;
            await settle(700);
            shell.closingForUpdate = false;
            mock.exitOnInstall = false;

            var failed = MockCore.sampleUpdate(UpdateState.Failed);
            failed.errorCode = "checksum";
            mock.setUpdate(failed);
            await settle(200);
            var failedOk = u.showBanner && u.bannerTitle == "Update failed" && u.bannerText == Loc.t("updates.error.checksum") && u.installText == Loc.t("common.retry") && !u.installRequested;
            failed.errorCode = "somethingNew";
            mock.setUpdate(failed);
            await settle(200);
            check("atualização: falha traduz o código e oferece Tentar de novo", failedOk && u.errorText == Loc.t("updates.error.unknown"), u.errorText);

            var dev = MockCore.sampleUpdate(UpdateState.Available);
            dev.mode = "dev";
            mock.setUpdate(dev);
            await settle(200);
            check("atualização: build de desenvolvimento não mostra aviso nem botão", !u.hasUpdate && !u.showBanner && shell.updates?.available is null && u.statusText == "Development build: updates are off", u.statusText);

            mock.setUpdate(MockCore.sampleUpdate(UpdateState.Ready));
            await useLanguage(shell, Loc.portuguese);
            shell.openWhatsNew();
            await settle(300);
            var ptEntry = (shell.dialog as WhatsNewVm)?.entries.FirstOrDefault();
            var ptOk = u.bannerTitle == "Atualização pronta" && u.statusText == "A versão 1.1.0 está pronta para instalar" && ptEntry is { isUpdate: true } && ptEntry.bullets.FirstOrDefault()?.StartsWith("Dá para cortar") == true;
            shell.dialog?.close(false);
            await useLanguage(shell, Loc.english);
            check("atualização: aviso, status e notas em pt-BR", ptOk, $"'{u.bannerTitle}' / '{ptEntry?.bullets.FirstOrDefault()}'");
        }
        finally
        {
            shell.dialog?.close(false);
            shell.exitForUpdate = originalExit;
            shell.closingForUpdate = false;
            mock.exitOnInstall = true;
            mock.setUpdate(new UpdateInfo { current = AppInfo.version, mode = "installed" });
            foreach (var t in shell.toasts.ToList()) t.dismiss?.Execute(null);
            await settle(200);
        }
    }

    static async Task updateSettings(ShellViewModel shell)
    {
        var mock = (MockCore)shell.core;
        var s = shell.settings;
        var u = shell.updater;
        var opened = new List<string>();
        UpdateVm.urlOpener = opened.Add;
        mock.exitOnInstall = false;
        var step = mock.downloadStep;
        try
        {
            shell.navigate(s);
            s.section = SettingsSection.General;
            await until(() => s.general is not null, 5);
            var g = s.general!;
            check("atualização: Configurações > Geral mostra a versão atual", ReferenceEquals(g.updates, u) && u.statusText == "Lance is up to date" && u.detailText.Contains("Current version " + AppInfo.version), $"'{u.statusText}' / '{u.detailText}'");

            g.checkUpdates = false;
            await until(() => !s.hasPendingSave && u.state == UpdateState.Disabled, 5);
            var off = mock.lastSetConfig?.updates.check == false && u.statusText == "Checking for new versions is off" && !u.checkCommand.CanExecute(null);
            g.checkUpdates = true;
            await until(() => !s.hasPendingSave && u.state == UpdateState.Idle, 5);
            check("atualização: desligar a procura vai para o core e desativa Procurar", off && mock.lastSetConfig?.updates.check == true && u.checkCommand.CanExecute(null), $"estado {u.state}, check {mock.lastSetConfig?.updates.check}");

            g.autoUpdates = false;
            await until(() => !s.hasPendingSave, 5);
            mock.offeredVersion = "1.1.0";
            var checks = mock.checkUpdatesCount;
            u.checkCommand.Execute(null);
            await until(() => mock.checkUpdatesCount == checks + 1 && !u.isChecking, 5);
            await settle(200);
            check("atualização: Procurar atualizações encontra a versão sem baixar quando automático está desligado", mock.lastSetConfig?.updates.auto == false && u.state == UpdateState.Available && u.statusText == "Version 1.1.0 is available" && u.showInstall && u.hasPage && u.showSkip, $"estado {u.state}, '{u.statusText}'");

            u.openPageCommand.Execute(null);
            var bad = mock.currentUpdate;
            bad.pageUrl = "https://example.com/evil";
            u.apply(bad, false);
            var hidden = !u.hasPage;
            u.openPageCommand.Execute(null);
            check("atualização: página da versão só abre link do GitHub", opened.Count == 1 && opened[0].StartsWith("https://github.com/") && hidden, string.Join(", ", opened));

            g.autoUpdates = true;
            await until(() => !s.hasPendingSave, 5);
            mock.downloadStep = TimeSpan.FromMilliseconds(40);
            mock.setUpdate(new UpdateInfo { current = AppInfo.version, mode = "installed" });
            await settle(100);
            var sawDownload = false;
            void watch(UpdateInfo i) { if (i.state == UpdateState.Downloading && i.downloaded > 0) sawDownload = true; }
            mock.updateChanged += watch;
            u.checkCommand.Execute(null);
            await until(() => u.state == UpdateState.Ready, 8);
            mock.updateChanged -= watch;
            check("atualização: com automático ligado baixa em segundo plano até ficar pronta", sawDownload && u.state == UpdateState.Ready && u.showBanner && u.bannerTitle == "Update ready", $"viu download {sawDownload}, estado {u.state}");

            u.skipCommand.Execute(null);
            await until(() => !s.hasPendingSave && u.state == UpdateState.Idle, 5);
            check("atualização: Pular esta versão grava skipVersion e esconde o aviso", mock.lastSetConfig?.updates.skipVersion == "1.1.0" && !u.showBanner && u.statusText == "Lance is up to date", $"skip '{mock.lastSetConfig?.updates.skipVersion}', estado {u.state}");
        }
        finally
        {
            UpdateVm.urlOpener = null;
            mock.offeredVersion = null;
            mock.downloadStep = step;
            mock.exitOnInstall = true;
            if (s.working is { } w)
            {
                w.updates.skipVersion = "";
                w.updates.auto = true;
                w.updates.check = true;
                s.changed();
                await s.flush();
            }
            mock.setUpdate(new UpdateInfo { current = AppInfo.version, mode = "installed" });
            await settle(300);
        }
    }

    static async Task updateClosesWindow(ShellViewModel shell, MainWindow window)
    {
        var mock = (MockCore)shell.core;
        var exited = false;
        var original = window.exitApp;
        window.exitApp = () => exited = true;
        UiSettings.current.closeAction = "ask";
        shell.exitForUpdate = window.closeForUpdate;
        shell.closingForUpdate = false;
        mock.exitOnInstall = false;
        try
        {
            window.Show();
            await settle(300);
            mock.setUpdate(MockCore.sampleUpdate(UpdateState.Installing));
            await until(() => exited, 5);
            check("atualização: installing fecha a janela sem perguntar (closingForUpdate)", exited && window.closingForUpdate && shell.closePrompt is null && !window.IsVisible, $"saiu {exited}, closingForUpdate {window.closingForUpdate}, prompt {shell.closePrompt is not null}");
        }
        finally
        {
            window.exitApp = original;
            shell.exitForUpdate = null;
            mock.setUpdate(new UpdateInfo { current = AppInfo.version, mode = "installed" });
        }
    }

    static Task closeDecision()
    {
        var connections = Enum.GetValues<CoreConnection>();
        var wrong = new List<string>();
        var count = 0;
        foreach (var setting in new[] { "ask", "tray", "quit", "junk", null })
        {
            foreach (var c in connections)
            {
                foreach (var recording in new[] { false, true })
                {
                    count++;
                    CloseAction expected;
                    if (c is CoreConnection.Connecting or CoreConnection.Starting or CoreConnection.Unavailable or CoreConnection.Stopped) expected = CloseAction.ExitUi;
                    else if (setting == "tray") expected = CloseAction.Tray;
                    else if (setting == "quit" && !recording) expected = CloseAction.Quit;
                    else expected = CloseAction.Ask;
                    var got = CloseFlow.decide(setting, c, recording);
                    if (got != expected) wrong.Add($"{setting ?? "null"}/{c}/{recording}: {got} em vez de {expected}");
                }
            }
        }
        check("fechar: tabela de decisão", wrong.Count == 0, wrong.Count == 0 ? $"{count} casos" : string.Join("; ", wrong));
        return Task.CompletedTask;
    }

    static async Task closeDialog(ShellViewModel shell)
    {
        try
        {
            var vm = new CloseDialogVm(false) { dontAsk = true };
            var shown = shell.showClosePrompt(vm);
            var visible = ReferenceEquals(shell.closePrompt, vm);
            await settle(200);
            vm.trayCommand.Execute(null);
            var action = shell.resolveClose(vm, await shown);
            var stored = uiJson("closeAction");
            check("Não perguntar de novo + bandeja grava tray", visible && action == CloseAction.Tray && stored == "tray" && Equals(shell.settings.prefs.closeAction.value, "tray") && shell.closePrompt is null, $"ação {action}, ui.json {stored}, opção {shell.settings.prefs.closeAction.value}");
            var cancel = new CloseDialogVm(true) { dontAsk = true };
            var shown2 = shell.showClosePrompt(cancel);
            cancel.closeCommand.Execute(null);
            var action2 = shell.resolveClose(cancel, await shown2);
            check("cancelar com Não perguntar de novo não grava nada", action2 == CloseAction.Cancel && uiJson("closeAction") == "tray" && shell.closePrompt is null, $"ação {action2}, ui.json {uiJson("closeAction")}");
            var quit = new CloseDialogVm(true) { dontAsk = true };
            var shown3 = shell.showClosePrompt(quit);
            quit.quitCommand.Execute(null);
            var action3 = shell.resolveClose(quit, await shown3);
            check("Não perguntar de novo + sair grava quit", action3 == CloseAction.Quit && uiJson("closeAction") == "quit" && Equals(shell.settings.prefs.closeAction.value, "quit"), $"ação {action3}, ui.json {uiJson("closeAction")}");
        }
        finally
        {
            UiSettings.current.closeAction = "ask";
            UiSettings.current.save();
            shell.settings.prefs.refresh();
        }
    }

    static async Task tray(ShellViewModel shell, MainWindow window)
    {
        var mock = (MockCore)shell.core;
        var before = uiJson("windowBounds");
        window.Show();
        await settle(500);
        var shownFirst = window.IsVisible;
        await window.hideToTray();
        var hidden = !window.IsVisible && window.hiddenToTray;
        var after = uiJson("windowBounds");
        check("minimizar para a bandeja esconde a janela sem gravar a posição de teste", shownFirst && hidden && after == before, $"visível antes {shownFirst}, escondida {hidden}, windowBounds {before} -> {after}");
        window.restoreFromTray();
        window.Show();
        await settle(300);
        check("voltar da bandeja mostra a mesma janela", window.IsVisible && !window.hiddenToTray);
        await window.hideToTray();
        var exited = false;
        var original = window.exitApp;
        window.exitApp = () => exited = true;
        try
        {
            mock.simulateConnection(CoreConnection.Stopped);
            await until(() => exited, 2);
            check("core encerrado com a janela na bandeja fecha a UI", exited, shell.connection.ToString());
        }
        finally
        {
            window.exitApp = original;
            mock.simulateConnection(CoreConnection.Mock);
            await settle(400);
            window.restoreFromTray();
            window.Show();
            await settle(300);
        }
    }

    static async Task quitCore(ShellViewModel shell)
    {
        var mock = (MockCore)shell.core;
        var before = mock.shutdownCount;
        var watch = Stopwatch.StartNew();
        await shell.quitCore(TimeSpan.FromSeconds(1));
        check("Sair por completo encerra o core", mock.shutdownCount == before + 1 && watch.Elapsed.TotalSeconds < 1.5, $"{mock.shutdownCount - before} pedido(s) em {watch.ElapsedMilliseconds} ms");
    }

    static async Task titleBarGeometry(MainWindow window)
    {
        if (!window.IsVisible) window.Show();
        await settle(300);
        window.UpdateLayout();
        var bar = window.titleBar;
        var rects = new List<Rect>();
        foreach (var name in new[] { "PART_MinimizeButton", "PART_MaximizeButton", "PART_CloseButton" })
        {
            if (bar.Template?.FindName(name, bar) is not FrameworkElement el || !el.IsVisible)
            {
                check("barra de título: botão " + name + " encontrado", false);
                return;
            }
            rects.Add(el.TransformToAncestor(bar).TransformBounds(new Rect(el.RenderSize)));
        }
        var sized = rects.All(r => Math.Abs(r.Top) < 0.5 && Math.Abs(r.Height - bar.ActualHeight) < 0.5 && Math.Abs(r.Width - 46) < 0.5);
        var together = Math.Abs(rects[0].Right - rects[1].Left) < 0.5 && Math.Abs(rects[1].Right - rects[2].Left) < 0.5;
        var flush = Math.Abs(rects[2].Right - bar.ActualWidth) < 0.5;
        var panelTop = window.contentPanel.TransformToAncestor(window.rootElement).Transform(new Point(0, 0)).Y;
        var detail = $"barra {bar.ActualWidth:0.#}x{bar.ActualHeight:0.#}, painel em y={panelTop:0.#}; " + string.Join("; ", rects.Select(r => $"[{r.Left:0.#},{r.Top:0.#} {r.Width:0.#}x{r.Height:0.#}]"));
        check("barra de título: botões ocupam a faixa inteira de 48", sized && together && flush && Math.Abs(bar.ActualHeight - 48) < 0.5 && Math.Abs(panelTop - 48) < 0.5, detail);
    }

    [DllImport("dwmapi.dll", EntryPoint = "DwmGetWindowAttribute")]
    static extern int dwmGetWindowAttribute(IntPtr hwnd, int attribute, out int value, int size);

    static async Task backdrops(MainWindow window)
    {
        var hwnd = new WindowInteropHelper(window).EnsureHandle();
        var fallback = (Brush)window.FindResource("micaFallbackBrush");
        var log = new List<string>();
        var ok = true;
        try
        {
            foreach (var k in new[] { BackdropKind.Mica, BackdropKind.Acrylic, BackdropKind.None, BackdropKind.Mica })
            {
                window.applyBackdrop(k);
                await settle(250);
                var hr = dwmGetWindowAttribute(hwnd, 38, out var v, 4);
                var eff = Backdrop.effective(k);
                var dwmOk = eff switch { BackdropKind.Mica => v == 2, BackdropKind.Acrylic => v == 3, _ => v is 0 or 1 };
                var bgOk = eff == BackdropKind.None ? ReferenceEquals(window.rootElement is System.Windows.Controls.Panel p ? p.Background : null, fallback) : (window.rootElement as System.Windows.Controls.Panel)?.Background == Brushes.Transparent;
                var applied = window.appliedBackdrop == eff;
                ok &= hr == 0 && dwmOk && bgOk && applied;
                log.Add($"{k}->{eff}: dwm {v} (hr {hr}), fundo {(bgOk ? "ok" : "errado")}");
            }
        }
        finally
        {
            window.applyBackdrop(BackdropKind.None);
        }
        check("fundo da janela troca ao vivo (Mica, Acrílico, Sólido)", ok, string.Join("; ", log));
    }

    static Task uiMutex()
    {
        var env = Environment.GetEnvironmentVariable("LANCE_PIPE");
        var tag = CoreLocator.pipeTag(Ipc.resolvePipeName(env));
        var perPipe = Program.uiMutexName == @"Local\LanceUi-" + tag && Program.showEventName == @"Local\LanceUiShow-" + tag && Program.exitEventName == @"Local\LanceUiExit-" + tag;
        var literal = env != "lance-shelltest" || Program.uiMutexName == @"Local\LanceUi-lance-shelltest";
        var defaults = @"Local\LanceUi" + Program.suffixFor(Ipc.defaultPipeName) == @"Local\LanceUi" && Program.suffixFor(null) == "" && Program.suffixFor(@"\\.\pipe\lance-core") == "" && Program.suffixFor(@"\\.\pipe\lance x") == "-lance_x";
        check("mutex e eventos da UI separados por pipe; o padrão não muda", perPipe && literal && defaults, $"{Program.uiMutexName} | {Program.showEventName} | {Program.exitEventName}");
        return Task.CompletedTask;
    }

    static async Task flushOnClose(ShellViewModel shell)
    {
        var s = shell.settings;
        var mock = (MockCore)shell.core;
        var g = s.general!;
        var target = !g.playSounds;
        g.playSounds = target;
        var pending = s.hasPendingSave;
        var watch = Stopwatch.StartNew();
        await shell.prepareClose();
        check("fechar logo depois de mudar uma opção salva a mudança", pending && mock.currentConfig.general.playSounds == target && !s.hasPendingSave, $"{watch.ElapsedMilliseconds} ms");
        g = s.general!;
        g.playSounds = !target;
        await s.flush();
    }

    static async Task externalChange(ShellViewModel shell)
    {
        var s = shell.settings;
        var mock = (MockCore)shell.core;
        var voiceBefore = mock.currentConfig.voice.enabled;
        mock.setConfigDelay = TimeSpan.FromMilliseconds(400);
        try
        {
            s.general!.soundVolume = 33;
            await mock.setVoiceEnabled(!voiceBefore);
            await Task.Delay(100);
            await until(() => !s.hasPendingSave, 10);
            await Task.Delay(300);
            var c = mock.currentConfig;
            var first = c.voice.enabled == !voiceBefore && Math.Abs(c.general.soundVolume - 0.33f) < 0.01;
            s.general!.soundVolume = 40;
            await Task.Delay(200);
            await mock.setBufferEnabled(false);
            s.general!.soundVolume = 41;
            await until(() => !s.hasPendingSave, 10);
            await Task.Delay(300);
            c = mock.currentConfig;
            var second = c.voice.enabled == !voiceBefore && !c.buffer.enabled && Math.Abs(c.general.soundVolume - 0.41f) < 0.01;
            check("mudança da bandeja ou atalho durante um salvamento não é desfeita", first && second && s.voice!.enabled == !voiceBefore, $"voz {c.voice.enabled}, buffer {c.buffer.enabled}, volume {c.general.soundVolume:0.00}");
        }
        finally
        {
            mock.setConfigDelay = TimeSpan.FromMilliseconds(120);
            await mock.setVoiceEnabled(voiceBefore);
            await mock.setBufferEnabled(true);
            await Task.Delay(300);
        }
    }
}
