using System.ComponentModel;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;

namespace Lance.Services;

public sealed record ProcessResult(int exitCode, string stdout, string stderr);

public static class Ffmpeg
{
    static string? ffmpegPath;
    static string? ffprobePath;

    public static string ffmpeg => ffmpegPath ??= locate("ffmpeg.exe");
    public static string ffprobe => ffprobePath ??= locate("ffprobe.exe");
    public static bool available => File.Exists(ffmpeg);

    static string locate(string exe)
    {
        var dirs = new List<string>();
        if (!string.IsNullOrWhiteSpace(UiSettings.current.ffmpegDirectory)) dirs.Add(UiSettings.current.ffmpegDirectory);
        var env = Environment.GetEnvironmentVariable("LANCE_FFMPEG");
        if (!string.IsNullOrWhiteSpace(env)) dirs.Add(env);
        var baseDir = AppContext.BaseDirectory;
        dirs.Add(Path.Combine(baseDir, "ffmpeg"));
        dirs.Add(baseDir);
        var parent = Directory.GetParent(baseDir.TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar));
        if (parent is not null) dirs.Add(Path.Combine(parent.FullName, "ffmpeg"));
        dirs.AddRange(DevPaths.list("LanceDevFfmpeg"));
        foreach (var d in dirs)
        {
            var p = Path.Combine(d, exe);
            if (File.Exists(p)) return announce(Path.GetFullPath(p));
        }
        foreach (var d in (Environment.GetEnvironmentVariable("PATH") ?? "").Split(';', StringSplitOptions.RemoveEmptyEntries))
        {
            try
            {
                var p = Path.Combine(d.Trim(), exe);
                if (File.Exists(p)) return announce(p);
            }
            catch (Exception)
            {
            }
        }
        Log.write("ffmpeg: " + exe + " não encontrado");
        return exe;
    }

    static string announce(string path)
    {
        Log.write("ffmpeg: usando " + path);
        return path;
    }

    public static ProcessStartInfo startInfo(string exe, IEnumerable<string> args, bool binaryStdout = false)
    {
        var info = new ProcessStartInfo(exe)
        {
            UseShellExecute = false,
            CreateNoWindow = true,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
            RedirectStandardInput = false,
            StandardErrorEncoding = Encoding.UTF8
        };
        if (!binaryStdout) info.StandardOutputEncoding = Encoding.UTF8;
        foreach (var a in args) info.ArgumentList.Add(a);
        return info;
    }

    public static Process launch(ProcessStartInfo info)
    {
        var p = Process.Start(info) ?? throw new InvalidOperationException("Não foi possível iniciar o ffmpeg.");
        ChildJob.attach(p);
        return p;
    }

    public static async Task<ProcessResult> run(string exe, IEnumerable<string> args, CancellationToken ct = default)
    {
        using var p = launch(startInfo(exe, args));
        using var reg = ct.Register(() => kill(p, 1000));
        var outTask = p.StandardOutput.ReadToEndAsync(ct);
        var errTask = p.StandardError.ReadToEndAsync(ct);
        try
        {
            await p.WaitForExitAsync(ct);
        }
        catch (OperationCanceledException)
        {
            kill(p, 1000);
            throw;
        }
        var stdout = await outTask;
        var stderr = await errTask;
        return new ProcessResult(p.ExitCode, stdout, stderr);
    }

    public static void kill(Process? p) => kill(p, 0);

    public static void kill(Process? p, int waitMs)
    {
        if (p is null) return;
        try
        {
            if (p.HasExited) return;
            p.Kill(true);
            if (waitMs > 0) p.WaitForExit(waitMs);
        }
        catch (Exception)
        {
        }
    }

    public static string num(double v) => v.ToString("0.######", CultureInfo.InvariantCulture);
}

public sealed class MediaInfo
{
    public double duration { get; set; }
    public string videoCodec { get; set; } = "";
    public int width { get; set; }
    public int height { get; set; }
    public double fps { get; set; }
    public List<MediaAudioTrack> audio { get; set; } = new();
    public bool hasVideo => width > 0;
}

public sealed class MediaAudioTrack
{
    public int index { get; set; }
    public string title { get; set; } = "";
    public int channels { get; set; }
    public string codec { get; set; } = "";
}

public static class MediaProbe
{
    public static async Task<MediaInfo> probe(string path, CancellationToken ct = default)
    {
        var r = await Ffmpeg.run(Ffmpeg.ffprobe, ["-v", "error", "-show_entries", "format=duration:stream=index,codec_type,codec_name,width,height,r_frame_rate,avg_frame_rate,channels:stream_tags=title", "-of", "json", path], ct);
        if (r.exitCode != 0) throw new IOException("Não foi possível ler o arquivo de vídeo. " + firstLine(r.stderr));
        var info = new MediaInfo();
        using var doc = JsonDocument.Parse(r.stdout);
        var root = doc.RootElement;
        if (root.TryGetProperty("format", out var format) && format.TryGetProperty("duration", out var dur)) info.duration = parse(dur.GetString());
        if (root.TryGetProperty("streams", out var streams))
        {
            var audioIndex = 0;
            foreach (var s in streams.EnumerateArray())
            {
                var type = s.TryGetProperty("codec_type", out var t) ? t.GetString() : "";
                var codec = s.TryGetProperty("codec_name", out var c) ? c.GetString() ?? "" : "";
                if (type == "video" && info.width == 0)
                {
                    info.videoCodec = codec;
                    info.width = s.TryGetProperty("width", out var w) ? w.GetInt32() : 0;
                    info.height = s.TryGetProperty("height", out var h) ? h.GetInt32() : 0;
                    info.fps = rate(s.TryGetProperty("avg_frame_rate", out var a) ? a.GetString() : null);
                    if (info.fps <= 0 || info.fps > 1000) info.fps = rate(s.TryGetProperty("r_frame_rate", out var rr) ? rr.GetString() : null);
                }
                else if (type == "audio")
                {
                    var title = s.TryGetProperty("tags", out var tags) && tags.TryGetProperty("title", out var tt) ? tt.GetString() ?? "" : "";
                    info.audio.Add(new MediaAudioTrack { index = audioIndex++, title = title, channels = s.TryGetProperty("channels", out var ch) ? ch.GetInt32() : 2, codec = codec });
                }
            }
        }
        if (info.fps <= 0) info.fps = 60;
        return info;
    }

    static double rate(string? s)
    {
        if (string.IsNullOrEmpty(s)) return 0;
        var parts = s.Split('/');
        if (parts.Length == 2 && double.TryParse(parts[0], NumberStyles.Float, CultureInfo.InvariantCulture, out var n) && double.TryParse(parts[1], NumberStyles.Float, CultureInfo.InvariantCulture, out var d) && d > 0) return n / d;
        return parse(s);
    }

    static double parse(string? s) => double.TryParse(s, NumberStyles.Float, CultureInfo.InvariantCulture, out var v) ? v : 0;

    public static string firstLine(string s)
    {
        var lines = s.Split('\n', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries);
        return lines.Length == 0 ? "" : lines[^1];
    }
}

public static class ChildJob
{
    static IntPtr job = IntPtr.Zero;
    static readonly object gate = new();

    public static void attach(Process p)
    {
        try
        {
            lock (gate)
            {
                if (job == IntPtr.Zero) job = create();
                if (job != IntPtr.Zero) assignProcessToJobObject(job, p.Handle);
            }
        }
        catch (Win32Exception)
        {
        }
        catch (InvalidOperationException)
        {
        }
    }

    static IntPtr create()
    {
        var h = createJobObject(IntPtr.Zero, null);
        if (h == IntPtr.Zero) return h;
        var info = new JobExtendedLimits();
        info.basic.limitFlags = 0x2000;
        var size = Marshal.SizeOf<JobExtendedLimits>();
        var ptr = Marshal.AllocHGlobal(size);
        try
        {
            Marshal.StructureToPtr(info, ptr, false);
            setInformationJobObject(h, 9, ptr, (uint)size);
        }
        finally
        {
            Marshal.FreeHGlobal(ptr);
        }
        return h;
    }

    [StructLayout(LayoutKind.Sequential)]
    struct JobBasicLimits
    {
        public long perProcessUserTimeLimit;
        public long perJobUserTimeLimit;
        public uint limitFlags;
        public UIntPtr minimumWorkingSetSize;
        public UIntPtr maximumWorkingSetSize;
        public uint activeProcessLimit;
        public UIntPtr affinity;
        public uint priorityClass;
        public uint schedulingClass;
    }

    [StructLayout(LayoutKind.Sequential)]
    struct IoCounters
    {
        public ulong readOperationCount;
        public ulong writeOperationCount;
        public ulong otherOperationCount;
        public ulong readTransferCount;
        public ulong writeTransferCount;
        public ulong otherTransferCount;
    }

    [StructLayout(LayoutKind.Sequential)]
    struct JobExtendedLimits
    {
        public JobBasicLimits basic;
        public IoCounters io;
        public UIntPtr processMemoryLimit;
        public UIntPtr jobMemoryLimit;
        public UIntPtr peakProcessMemoryUsed;
        public UIntPtr peakJobMemoryUsed;
    }

    [DllImport("kernel32.dll", EntryPoint = "CreateJobObjectW", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern IntPtr createJobObject(IntPtr attributes, string? name);

    [DllImport("kernel32.dll", EntryPoint = "SetInformationJobObject", SetLastError = true)]
    static extern bool setInformationJobObject(IntPtr job, int infoClass, IntPtr info, uint length);

    [DllImport("kernel32.dll", EntryPoint = "AssignProcessToJobObject", SetLastError = true)]
    static extern bool assignProcessToJobObject(IntPtr job, IntPtr process);
}
