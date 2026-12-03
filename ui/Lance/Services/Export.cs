using System.Collections.Concurrent;
using System.Globalization;
using System.IO;
using System.Text;
using Lance.Models;

namespace Lance.Services;

public enum ExportPreset { Share, HighQuality, Discord, Original }

public sealed class TrackMix
{
    public int index { get; init; }
    public float volumeDb { get; init; }
    public bool muted { get; init; }
}

public sealed class ExportRequest
{
    public string input { get; init; } = "";
    public string output { get; set; } = "";
    public ExportPreset preset { get; init; }
    public double inSeconds { get; init; }
    public double outSeconds { get; init; }
    public List<TrackMix> tracks { get; init; } = new();
    public MediaInfo media { get; init; } = new();
    public double duration => Math.Max(0.05, outSeconds - inSeconds);
}

public sealed class ExportResult
{
    public bool ok { get; init; }
    public bool cancelled { get; init; }
    public string output { get; init; } = "";
    public long size { get; init; }
    public string? error { get; init; }
    public string commandLine { get; init; } = "";
    public bool usedGpuDecode { get; init; }
    public double seconds { get; init; }
}

public static class Exporter
{
    public const long discordLimitBytes = 10L * 1024 * 1024;
    const long discordTargetBytes = 9_400_000;
    const int discordAudioKbps = 128;
    public const string partMarker = ".lance-part";
    static readonly ConcurrentDictionary<string, byte> activeParts = new(StringComparer.OrdinalIgnoreCase);

    public static string partFor(string output) => Path.Combine(Path.GetDirectoryName(output) ?? "", Path.GetFileNameWithoutExtension(output) + partMarker + Path.GetExtension(output));

    public static bool samePath(string a, string b)
    {
        try { return string.Equals(Path.GetFullPath(a), Path.GetFullPath(b), StringComparison.OrdinalIgnoreCase); }
        catch (Exception) { return false; }
    }

    public static void deleteActiveParts()
    {
        foreach (var p in activeParts.Keys) tryDelete(p);
    }

    public static int cleanupParts(IEnumerable<string> directories, TimeSpan minAge)
    {
        var removed = 0;
        foreach (var dir in directories.Where(d => !string.IsNullOrWhiteSpace(d)).Distinct(StringComparer.OrdinalIgnoreCase))
        {
            try
            {
                if (!Directory.Exists(dir)) continue;
                foreach (var f in Directory.EnumerateFiles(dir, "*" + partMarker + ".*"))
                {
                    if (activeParts.ContainsKey(f) || DateTime.UtcNow - File.GetLastWriteTimeUtc(f) < minAge) continue;
                    tryDelete(f);
                    if (!File.Exists(f)) removed++;
                }
            }
            catch (Exception ex)
            {
                Log.write("exportar: limpeza de " + dir + ": " + ex.Message);
            }
        }
        return removed;
    }

    public static string extension(ExportPreset p) => p == ExportPreset.Original ? ".mkv" : ".mp4";

    public static string suffix(ExportPreset p) => p switch
    {
        ExportPreset.Share => "",
        ExportPreset.HighQuality => "_hq",
        ExportPreset.Discord => "_discord",
        _ => "_original"
    };

    public static string title(ExportPreset p) => p switch
    {
        ExportPreset.Share => "Compartilhar",
        ExportPreset.HighQuality => "Alta qualidade",
        ExportPreset.Discord => "Discord 10 MB",
        _ => "Original"
    };

    public static string description(ExportPreset p) => p switch
    {
        ExportPreset.Share => "MP4 em H.264 com o mix em uma faixa estéreo. Abre em qualquer lugar.",
        ExportPreset.HighQuality => "MP4 em HEVC. Mais nitidez no mesmo tamanho; alguns celulares antigos não abrem.",
        ExportPreset.Discord => "Ajusta a taxa de bits para caber no limite de 10 MB do Discord.",
        _ => "Cópia direta do trecho em MKV com todas as faixas separadas. Sem perda."
    };

    public static ExportPreset? parse(string s) => s.Trim().ToLowerInvariant() switch
    {
        "share" or "compartilhar" or "mp4" => ExportPreset.Share,
        "hq" or "high" or "highquality" or "alta" or "altaqualidade" => ExportPreset.HighQuality,
        "discord" or "discord10" or "10mb" => ExportPreset.Discord,
        "original" or "copy" or "mkv" => ExportPreset.Original,
        _ => null
    };

    public static string defaultOutput(string input, ExportPreset preset, string? directory = null)
    {
        var dir = string.IsNullOrWhiteSpace(directory) ? Paths.ensure(Paths.exportsDirectory(ViewModels.ShellViewModel.current?.config)) : Paths.ensure(directory);
        var name = Path.GetFileNameWithoutExtension(input) + suffix(preset);
        var candidate = Path.Combine(dir, name + extension(preset));
        for (var i = 2; File.Exists(candidate) && i < 1000; i++) candidate = Path.Combine(dir, $"{name} ({i}){extension(preset)}");
        return candidate;
    }

    public static string audioGraph(IReadOnlyList<TrackMix> tracks, int audioCount, string label = "aout", string tail = "alimiter=limit=0.97:level=false")
    {
        var active = tracks.Where(t => !t.muted && t.index < audioCount).ToList();
        var silent = active.Count == 0;
        if (silent) active = [new TrackMix { index = 0, volumeDb = 0, muted = true }];
        var sb = new StringBuilder();
        for (var i = 0; i < active.Count; i++)
        {
            var t = active[i];
            var volume = silent ? "volume=0" : "volume=" + t.volumeDb.ToString("0.###", CultureInfo.InvariantCulture) + "dB";
            sb.Append($"[0:a:{t.index}]{volume}[a{i}];");
        }
        if (active.Count == 1)
        {
            sb.Append($"[a0]{tail}[{label}]");
        }
        else
        {
            for (var i = 0; i < active.Count; i++) sb.Append($"[a{i}]");
            sb.Append($"amix=inputs={active.Count}:normalize=0:duration=longest,{tail}[{label}]");
        }
        return sb.ToString();
    }

    public static int discordVideoKbps(double duration, double factor = 1.0)
    {
        var totalKbps = discordTargetBytes * 8.0 / 1000.0 / Math.Max(1, duration);
        var video = (totalKbps - discordAudioKbps) * 0.96 * factor;
        return (int)Math.Clamp(video, 150, 40_000);
    }

    public static long estimateBytes(ExportRequest r)
    {
        var d = r.duration;
        var slice = r.media.duration > 0 && File.Exists(r.input) ? new FileInfo(r.input).Length * (d / r.media.duration) : 0;
        long reencoded(int ceilingKbps, double share) => (long)(slice > 0 ? Math.Min(d * ceilingKbps * 125, slice * share) + d * 192 * 125 : d * (ceilingKbps + 192) * 125);
        return r.preset switch
        {
            ExportPreset.Share => reencoded(r.media.height >= 1400 ? 24_000 : 14_000, 0.5),
            ExportPreset.HighQuality => reencoded(r.media.height >= 1400 ? 20_000 : 12_000, 0.4),
            ExportPreset.Discord => Math.Min(discordTargetBytes, (long)(d * (discordVideoKbps(d) + discordAudioKbps) * 125)),
            _ => (long)slice
        };
    }

    public static List<string> buildArgs(ExportRequest r, bool gpu, double discordFactor = 1.0, string? target = null)
    {
        var dest = target ?? r.output;
        var a = new List<string> { "-hide_banner", "-nostdin", "-y", "-loglevel", "error", "-progress", "pipe:1", "-nostats" };
        var hasAudio = r.media.audio.Count > 0;
        if (r.preset == ExportPreset.Original)
        {
            a.AddRange(["-ss", Ffmpeg.num(r.inSeconds), "-to", Ffmpeg.num(r.outSeconds), "-i", r.input, "-map", "0", "-c", "copy", "-avoid_negative_ts", "make_zero", "-map_metadata", "0", dest]);
            return a;
        }
        if (gpu) a.AddRange(["-hwaccel", "cuda", "-hwaccel_output_format", "cuda"]);
        a.AddRange(["-ss", Ffmpeg.num(r.inSeconds), "-to", Ffmpeg.num(r.outSeconds), "-i", r.input]);
        var graph = new StringBuilder();
        string videoMap = "0:v:0";
        var kbps = r.preset == ExportPreset.Discord ? discordVideoKbps(r.duration, discordFactor) : 0;
        var targetHeight = 0;
        var halveFps = false;
        if (r.preset == ExportPreset.Discord)
        {
            if (kbps < 1400) targetHeight = 720;
            else if (kbps < 4500) targetHeight = 1080;
            halveFps = kbps < 900 && r.media.fps > 40;
            if (targetHeight >= r.media.height) targetHeight = 0;
        }
        if (targetHeight > 0)
        {
            graph.Append(gpu ? $"[0:v:0]scale_cuda=-2:{targetHeight}[vout]" : $"[0:v:0]scale=-2:{targetHeight}:flags=lanczos,format=yuv420p[vout]");
            videoMap = "[vout]";
        }
        if (hasAudio)
        {
            if (graph.Length > 0) graph.Append(';');
            graph.Append(audioGraph(r.tracks, r.media.audio.Count));
        }
        if (graph.Length > 0) a.AddRange(["-filter_complex", graph.ToString()]);
        a.AddRange(["-map", videoMap]);
        if (hasAudio) a.AddRange(["-map", "[aout]"]);
        switch (r.preset)
        {
            case ExportPreset.Share:
                a.AddRange(["-c:v", "h264_nvenc", "-preset", "p5", "-tune", "hq", "-rc", "vbr", "-cq", "19", "-b:v", "0", "-maxrate", "80M", "-bufsize", "160M", "-profile:v", "high", "-spatial-aq", "1"]);
                break;
            case ExportPreset.HighQuality:
                a.AddRange(["-c:v", "hevc_nvenc", "-preset", "p7", "-tune", "hq", "-rc", "vbr", "-cq", "20", "-b:v", "0", "-maxrate", "80M", "-bufsize", "160M", "-profile:v", "main", "-tag:v", "hvc1", "-spatial-aq", "1"]);
                break;
            case ExportPreset.Discord:
                a.AddRange(["-c:v", "h264_nvenc", "-preset", "p6", "-tune", "hq", "-rc", "vbr", "-b:v", $"{kbps}k", "-maxrate", $"{(int)(kbps * 1.25)}k", "-bufsize", $"{kbps * 2}k", "-multipass", "fullres", "-profile:v", "high"]);
                if (halveFps) a.AddRange(["-r", "30"]);
                break;
        }
        if (!gpu) a.AddRange(["-pix_fmt", "yuv420p"]);
        if (hasAudio) a.AddRange(["-c:a", "aac", "-b:a", r.preset == ExportPreset.Discord ? $"{discordAudioKbps}k" : "192k", "-ac", "2", "-ar", "48000"]);
        a.AddRange(["-movflags", "+faststart", "-map_metadata", "-1", "-metadata", "encoder=Lance", dest]);
        return a;
    }

    static ExportResult failure(ExportRequest r, string error, string cmd = "") => new() { ok = false, output = r.output, error = error, commandLine = cmd };

    public static async Task<ExportResult> run(ExportRequest r, IProgress<double>? progress, CancellationToken ct)
    {
        var started = DateTime.UtcNow;
        if (string.IsNullOrWhiteSpace(r.output)) return failure(r, "Escolha onde salvar o arquivo.");
        if (samePath(r.input, r.output)) return failure(r, "A saída não pode ser o próprio clipe. Escolha outro nome.");
        try
        {
            Directory.CreateDirectory(Path.GetDirectoryName(Path.GetFullPath(r.output))!);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or ArgumentException or NotSupportedException)
        {
            Log.write("exportar: pasta de destino: " + ex.Message);
            return failure(r, "Não foi possível criar a pasta de destino: " + ex.Message);
        }
        var part = partFor(r.output);
        activeParts[part] = 0;
        try
        {
            return await runAttempts(r, part, started, progress, ct);
        }
        finally
        {
            activeParts.TryRemove(part, out _);
            tryDelete(part);
        }
    }

    static async Task<ExportResult> runAttempts(ExportRequest r, string part, DateTime started, IProgress<double>? progress, CancellationToken ct)
    {
        var gpu = r.preset != ExportPreset.Original;
        var factor = 1.0;
        for (var attempt = 0; attempt < 4; attempt++)
        {
            var args = buildArgs(r, gpu, factor, part);
            var cmd = string.Join(' ', args.Select(x => x.Contains(' ') || x.Contains(';') ? "\"" + x + "\"" : x));
            Log.write("exportar: ffmpeg " + cmd);
            int code;
            string err;
            try
            {
                (code, err) = await runOnce(args, r.duration, progress, ct);
            }
            catch (Exception ex) when (!ct.IsCancellationRequested)
            {
                Log.write("exportar: ffmpeg não abriu: " + ex.Message);
                return failure(r, "Não foi possível iniciar o ffmpeg: " + ex.Message, cmd);
            }
            catch (Exception)
            {
                code = -1;
                err = "";
            }
            if (ct.IsCancellationRequested)
            {
                return new ExportResult { cancelled = true, output = r.output, error = "Exportação cancelada.", commandLine = cmd };
            }
            if (code != 0)
            {
                Log.write("exportar falhou (" + code + "): " + err);
                tryDelete(part);
                if (gpu)
                {
                    gpu = false;
                    continue;
                }
                return failure(r, "O ffmpeg não conseguiu exportar. " + MediaProbe.firstLine(err), cmd);
            }
            if (!File.Exists(part)) return failure(r, "O ffmpeg terminou sem gerar o arquivo.", cmd);
            var size = new FileInfo(part).Length;
            if (r.preset == ExportPreset.Discord && size > discordLimitBytes && attempt < 3)
            {
                factor *= discordTargetBytes / (double)size * 0.97;
                Log.write($"exportar: {size} bytes passou do limite, tentando de novo com fator {factor:0.000}");
                continue;
            }
            try
            {
                File.Move(part, r.output, true);
            }
            catch (Exception ex)
            {
                Log.write("exportar: mover " + part + ": " + ex.Message);
                return failure(r, "Não foi possível gravar o arquivo final: " + ex.Message, cmd);
            }
            progress?.Report(1);
            return new ExportResult { ok = true, output = r.output, size = size, commandLine = cmd, usedGpuDecode = gpu, seconds = (DateTime.UtcNow - started).TotalSeconds };
        }
        return failure(r, "Não foi possível exportar o clipe.");
    }

    static async Task<(int code, string stderr)> runOnce(List<string> args, double duration, IProgress<double>? progress, CancellationToken ct)
    {
        using var p = Ffmpeg.launch(Ffmpeg.startInfo(Ffmpeg.ffmpeg, args));
        var errTask = p.StandardError.ReadToEndAsync();
        using var reg = ct.Register(() => Ffmpeg.kill(p, 2000));
        string? line;
        while ((line = await p.StandardOutput.ReadLineAsync()) is not null)
        {
            if (line.StartsWith("out_time_us=", StringComparison.Ordinal) || line.StartsWith("out_time_ms=", StringComparison.Ordinal))
            {
                if (long.TryParse(line.AsSpan(12), NumberStyles.Integer, CultureInfo.InvariantCulture, out var us) && us > 0) progress?.Report(Math.Clamp(us / 1_000_000.0 / duration, 0, 0.999));
            }
        }
        await p.WaitForExitAsync(CancellationToken.None);
        var err = await errTask;
        return (p.ExitCode, err);
    }

    static void tryDelete(string path)
    {
        try { if (File.Exists(path)) File.Delete(path); } catch (Exception) { }
    }

    public static ExportRequest fromClip(string input, MediaInfo media, ClipMeta? meta, ExportPreset preset, string output)
    {
        var inS = Math.Clamp(meta?.trim?.inSeconds ?? 0, 0, media.duration);
        var outS = meta?.trim is { } t && t.outSeconds > inS ? Math.Min(t.outSeconds, media.duration) : media.duration;
        var tracks = new List<TrackMix>();
        for (var i = 0; i < media.audio.Count; i++)
        {
            var id = meta?.tracks.FirstOrDefault(x => x.index == i)?.id ?? $"a{i}";
            var mix = meta?.mix.FirstOrDefault(m => m.trackId == id);
            tracks.Add(new TrackMix { index = i, volumeDb = mix?.volumeDb ?? 0, muted = mix?.muted ?? false });
        }
        return new ExportRequest { input = input, output = output, preset = preset, inSeconds = inS, outSeconds = outS, tracks = tracks, media = media };
    }
}

public sealed class LoudnessResult
{
    public double integrated { get; init; } = double.NegativeInfinity;
    public double truePeak { get; init; } = double.NegativeInfinity;
    public bool valid => double.IsFinite(integrated);
}

public static class Loudness
{
    public static async Task<LoudnessResult> measure(string input, double inSeconds, double outSeconds, string filterComplex, CancellationToken ct)
    {
        var args = new List<string> { "-hide_banner", "-nostats", "-nostdin", "-ss", Ffmpeg.num(inSeconds), "-to", Ffmpeg.num(outSeconds), "-i", input, "-vn", "-sn", "-dn", "-filter_complex", filterComplex, "-map", "[m]", "-f", "null", "-" };
        var r = await Ffmpeg.run(Ffmpeg.ffmpeg, args, ct);
        return parse(r.stderr);
    }

    public static Task<LoudnessResult> track(string input, int index, double inSeconds, double outSeconds, CancellationToken ct) =>
        measure(input, inSeconds, outSeconds, $"[0:a:{index}]ebur128=peak=true:framelog=verbose[m]", ct);

    public static Task<LoudnessResult> mix(string input, IReadOnlyList<TrackMix> tracks, int audioCount, double inSeconds, double outSeconds, CancellationToken ct) =>
        measure(input, inSeconds, outSeconds, Exporter.audioGraph(tracks, audioCount, "mx") + ";[mx]ebur128=peak=true:framelog=verbose[m]", ct);

    public static LoudnessResult parse(string stderr)
    {
        var idx = stderr.LastIndexOf("Summary:", StringComparison.Ordinal);
        if (idx < 0) return new LoudnessResult();
        var summary = stderr[idx..];
        double integrated = double.NegativeInfinity, peak = double.NegativeInfinity;
        foreach (var raw in summary.Split('\n'))
        {
            var line = raw.Trim();
            if (line.StartsWith("I:", StringComparison.Ordinal)) integrated = number(line[2..]);
            else if (line.StartsWith("Peak:", StringComparison.Ordinal)) peak = number(line[5..]);
        }
        return new LoudnessResult { integrated = integrated, truePeak = peak };
    }

    static double number(string s)
    {
        var token = s.Trim().Split(' ', StringSplitOptions.RemoveEmptyEntries).FirstOrDefault() ?? "";
        if (token.Equals("-inf", StringComparison.OrdinalIgnoreCase)) return double.NegativeInfinity;
        return double.TryParse(token, NumberStyles.Float, CultureInfo.InvariantCulture, out var v) && v > -70 ? v : double.NegativeInfinity;
    }
}
