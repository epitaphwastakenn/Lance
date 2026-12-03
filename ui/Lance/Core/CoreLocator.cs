using System.Diagnostics;
using System.IO;
using Lance.Services;

namespace Lance.Core;

public static class CoreLocator
{
    public const string exeName = "lance-core.exe";
    static string? announced;

    public static IEnumerable<string> candidates()
    {
        var env = Environment.GetEnvironmentVariable("LANCE_CORE");
        if (!string.IsNullOrWhiteSpace(env)) yield return Directory.Exists(env) ? Path.Combine(env, exeName) : env;
        var baseDir = AppContext.BaseDirectory;
        yield return Path.Combine(baseDir, exeName);
        var parent = Directory.GetParent(baseDir.TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar));
        if (parent is not null) yield return Path.Combine(parent.FullName, exeName);
        foreach (var dir in UiSettings.current.coreSearchPaths)
        {
            if (string.IsNullOrWhiteSpace(dir)) continue;
            var expanded = Environment.ExpandEnvironmentVariables(dir);
            yield return expanded.EndsWith(".exe", StringComparison.OrdinalIgnoreCase) ? expanded : Path.Combine(expanded, exeName);
        }
        foreach (var dir in DevPaths.list("LanceDevCore")) yield return Path.Combine(dir, exeName);
    }

    public static string? find()
    {
        foreach (var c in candidates())
        {
            try
            {
                if (!File.Exists(c)) continue;
                var full = Path.GetFullPath(c);
                if (announced != full)
                {
                    announced = full;
                    Log.write("core: usando " + full);
                }
                return full;
            }
            catch (Exception)
            {
            }
        }
        return null;
    }

    public static string? bundled()
    {
        var baseDir = AppContext.BaseDirectory;
        var parent = Directory.GetParent(baseDir.TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar));
        foreach (var c in new[] { Path.Combine(baseDir, exeName), parent is null ? null : Path.Combine(parent.FullName, exeName) })
        {
            if (c is not null && File.Exists(c)) return Path.GetFullPath(c);
        }
        return null;
    }

    public const string defaultPipePath = @"\\.\pipe\lance-core";
    const string mutexBase = @"Local\LanceCore";

    public static string instanceMutexFor(string? pipe)
    {
        var raw = string.IsNullOrEmpty(pipe) ? defaultPipePath : pipe;
        if (string.Equals(raw, defaultPipePath, StringComparison.OrdinalIgnoreCase)) return mutexBase;
        var last = raw[(raw.LastIndexOf('\\') + 1)..];
        var tag = new string(last.Select(c => char.IsAsciiLetterOrDigit(c) || c == '-' || c == '_' ? c : '_').ToArray());
        return mutexBase + "-" + tag;
    }

    public static string instanceMutex => instanceMutexFor(Environment.GetEnvironmentVariable("LANCE_PIPE"));

    public static bool isRunning()
    {
        try
        {
            if (!Mutex.TryOpenExisting(instanceMutex, out var m)) return false;
            m.Dispose();
            return true;
        }
        catch (UnauthorizedAccessException)
        {
            return true;
        }
        catch (Exception)
        {
            var list = Process.GetProcessesByName("lance-core");
            var running = list.Length > 0;
            foreach (var p in list) p.Dispose();
            return running;
        }
    }

    public static bool tryLaunch()
    {
        var path = find();
        if (path is null)
        {
            Log.write("core: lance-core.exe não encontrado");
            return false;
        }
        try
        {
            var info = new ProcessStartInfo(path) { UseShellExecute = false, CreateNoWindow = true, WorkingDirectory = Path.GetDirectoryName(path)! };
            info.ArgumentList.Add("--background");
            using var p = Process.Start(info);
            Log.write("core: iniciado " + path);
            return p is not null;
        }
        catch (Exception ex)
        {
            Log.write("core: falha ao iniciar: " + ex.Message);
            return false;
        }
    }
}
