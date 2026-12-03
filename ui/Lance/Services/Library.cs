using System.Collections.Concurrent;
using System.IO;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using System.Windows.Media.Imaging;
using Lance.Models;

namespace Lance.Services;

public static class Sidecar
{
    public static ClipMeta? read(string clipPath)
    {
        var path = Paths.sidecarFor(clipPath);
        try
        {
            if (!File.Exists(path)) return null;
            return JsonSerializer.Deserialize<ClipMeta>(File.ReadAllText(path), Json.options);
        }
        catch (Exception ex)
        {
            Log.write("sidecar inválido " + path + ": " + ex.Message);
            return null;
        }
    }

    public static void write(string clipPath, ClipMeta meta)
    {
        var path = Paths.sidecarFor(clipPath);
        var tmp = path + ".tmp";
        File.WriteAllText(tmp, JsonSerializer.Serialize(meta, Json.indented));
        File.Move(tmp, path, true);
    }
}

public sealed class Toast
{
    public string message { get; init; } = "";
    public bool isError { get; init; }
    public string? actionText { get; init; }
    public Action? action { get; init; }
}

public static class Toasts
{
    public static event Action<Toast>? shown;

    public static void info(string message, string? actionText = null, Action? action = null) => shown?.Invoke(new Toast { message = message, actionText = actionText, action = action });

    public static void error(string message) => shown?.Invoke(new Toast { message = message, isError = true });
}

public static class Thumbnails
{
    static readonly SemaphoreSlim gate = new(2, 2);
    static readonly ConcurrentDictionary<string, Task<string?>> inflight = new();

    public static string keyFor(FileInfo file)
    {
        var raw = file.FullName.ToLowerInvariant() + "|" + file.Length + "|" + file.LastWriteTimeUtc.Ticks;
        return Convert.ToHexString(SHA1.HashData(Encoding.UTF8.GetBytes(raw)))[..20];
    }

    public static Task<string?> ensure(string clipPath)
    {
        FileInfo file;
        try
        {
            file = new FileInfo(clipPath);
            if (!file.Exists) return Task.FromResult<string?>(null);
        }
        catch (Exception)
        {
            return Task.FromResult<string?>(null);
        }
        var target = Path.Combine(Paths.thumbs, keyFor(file) + ".jpg");
        if (File.Exists(target)) return Task.FromResult<string?>(target);
        return inflight.GetOrAdd(target, t => Task.Run(() => generate(clipPath, t)));
    }

    static async Task<string?> generate(string clipPath, string target)
    {
        await gate.WaitAsync();
        try
        {
            foreach (var seek in new[] { "1", "0" })
            {
                var tmp = target + ".tmp.jpg";
                var r = await Ffmpeg.run(Ffmpeg.ffmpeg, ["-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-ss", seek, "-i", clipPath, "-map", "0:v:0", "-frames:v", "1", "-vf", "scale=480:-1", "-q:v", "3", tmp]);
                if (r.exitCode == 0 && File.Exists(tmp) && new FileInfo(tmp).Length > 0)
                {
                    File.Move(tmp, target, true);
                    return target;
                }
                try { File.Delete(tmp); } catch (Exception) { }
            }
            return null;
        }
        catch (Exception ex)
        {
            Log.write("miniatura falhou " + clipPath + ": " + ex.Message);
            return null;
        }
        finally
        {
            gate.Release();
            inflight.TryRemove(target, out _);
        }
    }

    public static BitmapImage? load(string? path, int decodeWidth = 320)
    {
        if (path is null || !File.Exists(path)) return null;
        try
        {
            var img = new BitmapImage();
            img.BeginInit();
            img.CacheOption = BitmapCacheOption.OnLoad;
            img.CreateOptions = BitmapCreateOptions.IgnoreColorProfile;
            img.DecodePixelWidth = decodeWidth;
            img.UriSource = new Uri(path);
            img.EndInit();
            img.Freeze();
            return img;
        }
        catch (Exception)
        {
            return null;
        }
    }
}

public sealed class ClipFile
{
    public string path { get; init; } = "";
    public string name { get; init; } = "";
    public DateTime createdAt { get; init; }
    public double durationSeconds { get; set; }
    public long size { get; init; }
    public Trigger trigger { get; init; }
    public bool isRecording { get; init; }
    public bool hasSidecar { get; init; }
    public DateTime lastWrite { get; init; }
}

public sealed class ClipLibrary : IDisposable
{
    readonly List<FileSystemWatcher> watchers = new();
    readonly SynchronizationContext? ui = SynchronizationContext.Current;
    Timer? debounce;
    string clipsDir = "";
    string recordingsDir = "";

    public event Action? changed;

    public void watch(string clips, string recordings)
    {
        if (string.Equals(clips, clipsDir, StringComparison.OrdinalIgnoreCase) && string.Equals(recordings, recordingsDir, StringComparison.OrdinalIgnoreCase) && watchers.Count > 0) return;
        clipsDir = clips;
        recordingsDir = recordings;
        foreach (var w in watchers) w.Dispose();
        watchers.Clear();
        foreach (var dir in new[] { clips, recordings }.Distinct(StringComparer.OrdinalIgnoreCase))
        {
            try
            {
                if (!Directory.Exists(dir)) continue;
                var w = new FileSystemWatcher(dir) { IncludeSubdirectories = false, NotifyFilter = NotifyFilters.FileName | NotifyFilters.LastWrite | NotifyFilters.Size };
                w.Filters.Add("*.mkv");
                w.Filters.Add("*.mp4");
                w.Filters.Add("*.lance.json");
                w.Created += onFs;
                w.Deleted += onFs;
                w.Renamed += onFs;
                w.Changed += onFs;
                w.EnableRaisingEvents = true;
                watchers.Add(w);
            }
            catch (Exception ex)
            {
                Log.write("watcher: " + ex.Message);
            }
        }
    }

    void onFs(object sender, FileSystemEventArgs e) => poke();

    public void poke()
    {
        debounce?.Dispose();
        debounce = new Timer(_ =>
        {
            if (ui is null) changed?.Invoke();
            else ui.Post(_ => changed?.Invoke(), null);
        }, null, 600, Timeout.Infinite);
    }

    public static List<ClipFile> scan(string clips, string recordings)
    {
        var result = new List<ClipFile>();
        var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach (var (dir, recording) in new[] { (clips, false), (recordings, true) })
        {
            if (string.IsNullOrWhiteSpace(dir) || !Directory.Exists(dir)) continue;
            IEnumerable<FileInfo> files;
            try
            {
                files = new DirectoryInfo(dir).EnumerateFiles("*.mkv").ToList();
            }
            catch (Exception)
            {
                continue;
            }
            foreach (var f in files)
            {
                if (!seen.Add(f.FullName)) continue;
                var meta = Sidecar.read(f.FullName);
                var baseName = Path.GetFileNameWithoutExtension(f.Name);
                var created = Format.parseClipName(baseName) ?? f.CreationTime;
                if (meta?.createdAt is { Length: > 0 } iso && DateTimeOffset.TryParse(iso, System.Globalization.CultureInfo.InvariantCulture, System.Globalization.DateTimeStyles.None, out var dto)) created = dto.LocalDateTime;
                result.Add(new ClipFile
                {
                    path = f.FullName,
                    name = baseName,
                    createdAt = created,
                    durationSeconds = meta?.durationSeconds ?? 0,
                    size = f.Length,
                    trigger = meta?.trigger ?? Trigger.Ui,
                    isRecording = meta is not null ? meta.kind == "recording" : recording,
                    hasSidecar = meta is not null,
                    lastWrite = f.LastWriteTime
                });
            }
        }
        return result.OrderByDescending(c => c.createdAt).ToList();
    }

    public void Dispose()
    {
        foreach (var w in watchers) w.Dispose();
        watchers.Clear();
        debounce?.Dispose();
    }
}
