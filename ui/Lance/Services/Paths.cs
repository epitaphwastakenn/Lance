using System.IO;
using System.Text.Json;
using Lance.Models;

namespace Lance.Services;

public static class Paths
{
    static string? dataDir;
    static string? logDir;
    public static string localData => dataDir ??= ensure(Environment.GetEnvironmentVariable("LANCE_DATA") is { Length: > 0 } custom ? custom : Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Lance"));
    public static string thumbs => ensure(Path.Combine(localData, "thumbs"));
    public static string cache => ensure(Path.Combine(localData, "cache"));
    public static string logs => logDir ??= ensure(Path.Combine(localData, "logs"));
    static string videosRoot => Environment.GetEnvironmentVariable("LANCE_HOME") is { Length: > 0 } home ? Path.Combine(home, "Videos") : Environment.GetFolderPath(Environment.SpecialFolder.MyVideos);
    public static string defaultClips => Path.Combine(videosRoot, "Lance");
    public static string defaultRecordings => legacy(defaultClips, "Gravacoes", "Recordings");
    public static string defaultBuffer => Path.Combine(localData, "buffer");

    public static string clipsDirectory(Config? config) => !string.IsNullOrWhiteSpace(config?.output.clipsDirectory) ? config!.output.clipsDirectory : !string.IsNullOrWhiteSpace(UiSettings.current.lastClipsDirectory) ? UiSettings.current.lastClipsDirectory : defaultClips;
    public static string recordingsDirectory(Config? config) => !string.IsNullOrWhiteSpace(config?.output.recordingsDirectory) ? config!.output.recordingsDirectory : !string.IsNullOrWhiteSpace(UiSettings.current.lastRecordingsDirectory) ? UiSettings.current.lastRecordingsDirectory : defaultRecordings;
    public static string exportsDirectory(Config? config) => legacy(clipsDirectory(config), "Exportados", "Exports");

    public static string legacy(string root, string old, string fresh)
    {
        var o = Path.Combine(root, old);
        return Directory.Exists(o) ? o : Path.Combine(root, fresh);
    }

    public static bool isUnder(string path, string dir)
    {
        if (string.IsNullOrWhiteSpace(path) || string.IsNullOrWhiteSpace(dir)) return false;
        try
        {
            var p = Path.GetFullPath(path);
            var d = Path.TrimEndingDirectorySeparator(Path.GetFullPath(dir)) + Path.DirectorySeparatorChar;
            return p.StartsWith(d, StringComparison.OrdinalIgnoreCase);
        }
        catch (Exception)
        {
            return false;
        }
    }

    public static void remember(Config config)
    {
        var s = UiSettings.current;
        var clips = config.output.clipsDirectory;
        var recordings = config.output.recordingsDirectory;
        if (string.IsNullOrWhiteSpace(clips) || s.lastClipsDirectory == clips && s.lastRecordingsDirectory == recordings) return;
        s.lastClipsDirectory = clips;
        s.lastRecordingsDirectory = recordings;
        s.save();
    }

    public static string ensure(string dir)
    {
        try { Directory.CreateDirectory(dir); } catch (Exception) { }
        return dir;
    }

    public static string sidecarFor(string clipPath) => Path.Combine(Path.GetDirectoryName(clipPath) ?? "", Path.GetFileNameWithoutExtension(clipPath) + ".lance.json");
}

public sealed class UiSettings
{
    public List<string> coreSearchPaths { get; set; } = new();
    public string ffmpegDirectory { get; set; } = "";
    public string exportDirectory { get; set; } = "";
    public string lastClipsDirectory { get; set; } = "";
    public string lastRecordingsDirectory { get; set; } = "";
    public string lastPreset { get; set; } = "share";
    public double[]? windowBounds { get; set; }
    public bool maximized { get; set; }
    public string backdrop { get; set; } = "mica";
    public string closeAction { get; set; } = "ask";
    public string lastSeenVersion { get; set; } = "";
    public string language { get; set; } = "";

    static UiSettings? loaded;
    public static string file => Path.Combine(Paths.localData, "ui.json");
    public static bool existedAtStart { get; private set; }

    public static UiSettings current => loaded ??= load();

    static UiSettings load()
    {
        try
        {
            existedAtStart = File.Exists(file);
            if (existedAtStart) return JsonSerializer.Deserialize<UiSettings>(File.ReadAllText(file), Json.options) ?? new UiSettings();
        }
        catch (Exception ex)
        {
            Log.write("ui.json inválido: " + ex.Message);
        }
        return new UiSettings();
    }

    public void save()
    {
        try { File.WriteAllText(file, JsonSerializer.Serialize(this, Json.indented)); } catch (Exception ex) { Log.write("ui.json: " + ex.Message); }
    }
}

public static class Log
{
    static readonly object gate = new();
    public static string? extraFile;
    public static bool echo;
    public static long maxLogBytes = 2 * 1024 * 1024;
    static int writes;

    public static string file => Path.Combine(Paths.logs, "ui.log");

    public static void rotateIfNeeded(string path)
    {
        try
        {
            var info = new FileInfo(path);
            if (!info.Exists || info.Length < maxLogBytes) return;
            File.Move(path, path + ".1", true);
        }
        catch (Exception)
        {
        }
    }

    public static void write(string message)
    {
        var line = DateTime.Now.ToString("HH:mm:ss.fff") + " " + message;
        lock (gate)
        {
            var target = file;
            if (writes++ % 64 == 0) rotateIfNeeded(target);
            try { File.AppendAllText(target, line + Environment.NewLine); } catch (Exception) { }
            if (extraFile is not null)
            {
                try { File.AppendAllText(extraFile, line + Environment.NewLine); } catch (Exception) { }
            }
            if (echo)
            {
                try { Console.WriteLine(line); } catch (Exception) { }
            }
        }
    }
}
