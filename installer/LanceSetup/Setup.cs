using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;

namespace LanceSetup
{
    public sealed class SetupError : Exception
    {
        public readonly int code;
        public SetupError(string message, int code = ExitCodes.failed) : base(message) { this.code = code; }
        public SetupError(string message, Exception inner) : base(message, inner) { code = ExitCodes.failed; }
    }

    public static class ExitCodes
    {
        public const int ok = 0;
        public const int failed = 1;
        public const int cancelled = 2;
        public const int partial = 3;
        public const int busy = 4;
        public const int badTarget = 5;
        public const int alreadyRunning = 6;
        public const int badArgs = 7;
        public const int testEnv = 9;
    }

    public static class TestMode
    {
        public static readonly string tag = sanitize(Environment.GetEnvironmentVariable("LANCE_SETUP_TEST"));
        public static bool active => tag.Length > 0;
        public static string home => envDir("LANCE_HOME");
        public static string data => envDir("LANCE_DATA");
        public static bool valid => !active || home != null && data != null;
        public static string shotsDir => active ? envDir("LANCE_SETUP_SHOTS") : null;
        public static string monitor => active ? Environment.GetEnvironmentVariable("LANCE_SETUP_MONITOR") : null;
        public static bool noRuntime => active && Environment.GetEnvironmentVariable("LANCE_SETUP_NORUNTIME") == "1";
        public static string failAt => active ? Environment.GetEnvironmentVariable("LANCE_SETUP_FAIL") ?? "" : "";

        static string sanitize(string raw)
        {
            if (string.IsNullOrWhiteSpace(raw)) return "";
            var clean = new string(raw.Trim().Where(c => c < 128 && (char.IsLetterOrDigit(c) || c == '-' || c == '_')).ToArray());
            return clean.Length > 32 ? clean.Substring(0, 32) : clean;
        }

        public static string envDir(string name)
        {
            var value = Environment.GetEnvironmentVariable(name);
            if (string.IsNullOrWhiteSpace(value)) return null;
            try { return Path.GetFullPath(value.Trim()).TrimEnd('\\'); }
            catch (Exception) { return null; }
        }
    }

    public static class Names
    {
        public const string coreExe = "lance-core.exe";
        public const string uiExe = "Lance.exe";
        public const string uninstallerExe = "Desinstalar Lance.exe";
        public const string shortcutFile = "Lance.lnk";
        public const string downloadUrl = "https://dotnet.microsoft.com/download/dotnet/10.0";
        public static readonly string[] portableUninstall = { "Desinstalar.cmd", "desinstalar.ps1" };
        public static readonly string[] knownItems = { coreExe, uiExe, "ffmpeg", "vosk", "models", "licenses", "LEIA-ME.txt", "Desinstalar.cmd", "desinstalar.ps1", uninstallerExe };
        public const string logHint = "%TEMP%\\Lance-Setup.log";

        public static string registryName => TestMode.active ? "LanceTest-" + TestMode.tag : "Lance";
        public static string displayName => TestMode.active ? "Lance (teste " + TestMode.tag + ")" : "Lance";
        public static string pipeName => TestMode.active ? "lance-test-" + TestMode.tag : "lance-core";
        public static string mutexName => TestMode.active ? @"Local\LanceSetup-" + TestMode.tag : @"Local\LanceSetup";
        public static string startMenuDir => TestMode.active ? Path.Combine(TestMode.home, "Atalhos", "Menu Iniciar") : Environment.GetFolderPath(Environment.SpecialFolder.Programs);
        public static string desktopDir => TestMode.active ? Path.Combine(TestMode.home, "Atalhos", "Área de Trabalho") : Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory);
        public static string defaultInstallDir => TestMode.active ? Path.Combine(TestMode.home, "Programas", "Lance") : Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Programs", "Lance");
    }

    public static class Log
    {
        static readonly object gate = new object();
        static readonly UTF8Encoding utf8 = new UTF8Encoding(false);
        public static string path => Path.Combine(Path.GetTempPath(), "Lance-Setup.log");

        public static void start(string[] args)
        {
            try
            {
                var info = new FileInfo(path);
                if (info.Exists && info.Length > 2 * 1024 * 1024) info.Delete();
            }
            catch (Exception)
            {
            }
            write("");
            write("==== Lance-Setup " + SetupInfo.version + " (" + string.Join(" ", args) + ")" + (TestMode.active ? " teste=" + TestMode.tag : ""));
        }

        public static void write(string text)
        {
            lock (gate)
            {
                try { File.AppendAllText(path, DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss.fff", CultureInfo.InvariantCulture) + "  " + text + "\r\n", utf8); }
                catch (Exception)
                {
                }
            }
        }

        public static void error(string what, Exception ex) => write("ERRO " + what + ": " + ex);
    }

    public static class SetupInfo
    {
        public static readonly CultureInfo ptBr = new CultureInfo("pt-BR");
        public static string selfPath => typeof(SetupInfo).Assembly.Location;
        public static bool isUninstaller => string.Equals(Path.GetFileName(selfPath), Names.uninstallerExe, StringComparison.OrdinalIgnoreCase);
        public static string version
        {
            get
            {
                var v = typeof(SetupInfo).Assembly.GetName().Version;
                return v == null ? "0.0.0" : v.Major + "." + v.Minor + "." + v.Build;
            }
        }

        public static string size(long bytes)
        {
            if (bytes >= 1L << 30) return (bytes / (double)(1L << 30)).ToString(bytes >= 10L << 30 ? "0" : "0.0", ptBr) + " GB";
            if (bytes >= 1L << 20) return Math.Ceiling(bytes / (double)(1L << 20)).ToString("0", ptBr) + " MB";
            return Math.Max(1, (long)Math.Ceiling(bytes / 1024.0)).ToString(ptBr) + " KB";
        }
    }

    public static class Dirs
    {
        public static string full(string path) => Path.GetFullPath(path.Trim().Trim('"')).TrimEnd('\\');

        public static bool isInside(string path, string dir)
        {
            if (string.IsNullOrEmpty(path) || string.IsNullOrEmpty(dir)) return false;
            try { return Path.GetFullPath(path).StartsWith(full(dir) + "\\", StringComparison.OrdinalIgnoreCase); }
            catch (Exception) { return false; }
        }

        public static bool same(string a, string b)
        {
            try { return string.Equals(full(a), full(b), StringComparison.OrdinalIgnoreCase); }
            catch (Exception) { return false; }
        }

        public static IEnumerable<string> protectedDirs(string extra)
        {
            var list = new List<string> { Environment.GetEnvironmentVariable("USERPROFILE"), Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), Environment.GetFolderPath(Environment.SpecialFolder.Windows), Environment.GetFolderPath(Environment.SpecialFolder.MyVideos), Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments), Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), Environment.GetFolderPath(Environment.SpecialFolder.ProgramFilesX86), Environment.GetFolderPath(Environment.SpecialFolder.Programs), Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Programs"), Path.GetTempPath(), extra };
            if (TestMode.active) list.Add(TestMode.home);
            foreach (var d in list)
            {
                if (string.IsNullOrWhiteSpace(d)) continue;
                string f;
                try { f = full(d); }
                catch (Exception) { continue; }
                yield return f;
            }
        }

        public static bool isSafe(string path, string extra = null)
        {
            if (string.IsNullOrWhiteSpace(path)) return false;
            string f;
            try { f = full(path); }
            catch (Exception) { return false; }
            if (f.Length <= 3) return false;
            return !protectedDirs(extra).Any(p => string.Equals(p, f, StringComparison.OrdinalIgnoreCase));
        }

        public static bool looksLikeLance(string dir)
        {
            if (!Directory.Exists(dir)) return false;
            return File.Exists(Path.Combine(dir, Names.coreExe)) || File.Exists(Path.Combine(dir, Names.uiExe)) || File.Exists(Path.Combine(dir, Names.uninstallerExe));
        }

        public static bool isEmpty(string dir) => !Directory.Exists(dir) || !Directory.EnumerateFileSystemEntries(dir).Any();

        public static long sizeOf(string dir)
        {
            long total = 0;
            try
            {
                foreach (var f in new DirectoryInfo(dir).EnumerateFiles("*", SearchOption.AllDirectories)) total += f.Length;
            }
            catch (Exception)
            {
            }
            return total;
        }

        public static void deleteEntry(string path)
        {
            if (Directory.Exists(path))
            {
                foreach (var f in new DirectoryInfo(path).EnumerateFiles("*", SearchOption.AllDirectories)) f.Attributes = FileAttributes.Normal;
                Directory.Delete(path, true);
            }
            else if (File.Exists(path))
            {
                File.SetAttributes(path, FileAttributes.Normal);
                File.Delete(path);
            }
        }

        public static bool tryDelete(string path)
        {
            for (var i = 0; i < 4; i++)
            {
                try
                {
                    deleteEntry(path);
                    return true;
                }
                catch (Exception ex)
                {
                    if (i == 3) Log.write("não consegui apagar " + path + ": " + ex.Message);
                    else System.Threading.Thread.Sleep(250 * (i + 1));
                }
            }
            return false;
        }

        public static void move(string from, string to)
        {
            if (Directory.Exists(from)) Directory.Move(from, to);
            else File.Move(from, to);
        }

        public static bool exists(string path) => File.Exists(path) || Directory.Exists(path);
    }
}
