using System.Diagnostics;
using System.IO;
using System.Text.Encodings.Web;
using System.Text.Json;
using Lance.Core;
using Lance.Editor;
using Lance.Models;
using Lance.Services;
using Lance.ViewModels;
using static Lance.RenderScreens;

namespace Lance;

public static class SelfTests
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

    public static async Task run(App app, ShellViewModel shell, string dir)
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
            await step("teste de voz", () => voiceTestReset(shell));
            await step("salvar ao fechar", () => flushOnClose(shell));
            await step("mudança externa", () => externalChange(shell));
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
        check("calibração da palavra nova chega ao core mesmo depois do recarregamento", reloaded && word is not null && word.aliases.Contains("jarbas") && sent is not null && sent.aliases.Contains("jarbas"), $"recarregou {reloaded}; core [{string.Join(", ", word?.aliases ?? [])}]");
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
