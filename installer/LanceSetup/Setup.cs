using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Win32.SafeHandles;

namespace LanceSetup
{
    public sealed class SetupError : Exception
    {
        public readonly int code;
        public readonly Msg msg;
        public SetupError(Msg msg, int code = ExitCodes.failed) : base(msg.text(T.en)) { this.msg = msg; this.code = code; }
        public SetupError(Msg msg, Exception inner) : base(msg.text(T.en), inner) { this.msg = msg; code = ExitCodes.failed; }
        public override string Message => msg.ToString();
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
        public static string home => active ? envDir("LANCE_HOME") : null;
        public static string data => active ? envDir("LANCE_DATA") : null;
        public static bool valid => !active || home != null && data != null;
        public static string shotsDir => active ? envDir("LANCE_SETUP_SHOTS") : null;
        public static string monitor => active ? Environment.GetEnvironmentVariable("LANCE_SETUP_MONITOR") : null;
        public static bool shotsRender => active && Environment.GetEnvironmentVariable("LANCE_SETUP_SHOTS_RENDER") == "1";
        public static bool noRuntime => active && Environment.GetEnvironmentVariable("LANCE_SETUP_NORUNTIME") == "1";
        public static string failAt => active ? Environment.GetEnvironmentVariable("LANCE_SETUP_FAIL") ?? "" : "";
        public static bool launch => active && Environment.GetEnvironmentVariable("LANCE_SETUP_LAUNCH") == "1";

        public static string pipe()
        {
            var name = (Environment.GetEnvironmentVariable("LANCE_PIPE") ?? "").Trim();
            if (name.StartsWith(@"\\.\pipe\", StringComparison.OrdinalIgnoreCase)) name = name.Substring(9);
            var usable = name.Length > 0 && name.IndexOf('\\') < 0 && !name.Equals("lance-core", StringComparison.OrdinalIgnoreCase);
            return usable ? name : "lance-test-" + tag;
        }

        public static int waitSeconds(int normal)
        {
            if (!active) return normal;
            return int.TryParse(Environment.GetEnvironmentVariable("LANCE_SETUP_WAIT"), NumberStyles.Integer, CultureInfo.InvariantCulture, out var s) && s >= 0 ? s : normal;
        }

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
        public const string uninstallerExe = "Uninstall Lance.exe";
        public const string legacyUninstallerExe = "Desinstalar Lance.exe";
        public const string shortcutFile = "Lance.lnk";
        public const string downloadUrl = "https://dotnet.microsoft.com/download/dotnet/10.0";
        public static readonly string[] uninstallerExes = { uninstallerExe, legacyUninstallerExe };
        public static readonly string[] portableUninstall = { "Uninstall.cmd", "uninstall.ps1" };
        public static readonly string[] legacyPortableUninstall = { "Desinstalar.cmd", "desinstalar.ps1" };
        public static readonly string[] knownItems = { coreExe, uiExe, "ffmpeg", "vosk", "models", "licenses", "README.txt", "LEIA-ME.txt", "CHANGELOG.md", "Uninstall.cmd", "uninstall.ps1", "Desinstalar.cmd", "desinstalar.ps1", uninstallerExe, legacyUninstallerExe };
        public const string logHint = "%TEMP%\\Lance-Setup.log";

        public static bool isUninstallerName(string name) => uninstallerExes.Contains(name ?? "", StringComparer.OrdinalIgnoreCase);
        public static string registryName => TestMode.active ? "LanceTest-" + TestMode.tag : "Lance";
        public static string displayName => TestMode.active ? "Lance (test " + TestMode.tag + ")" : "Lance";
        public static string pipeName => TestMode.active ? TestMode.pipe() : "lance-core";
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
        public static readonly CultureInfo enUs = new CultureInfo("en-US");
        public static string selfPath => typeof(SetupInfo).Assembly.Location;
        public static bool isUninstaller => Names.isUninstallerName(Path.GetFileName(selfPath));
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
            var c = T.culture;
            if (bytes >= 1L << 30) return (bytes / (double)(1L << 30)).ToString(bytes >= 10L << 30 ? "0" : "0.0", c) + " GB";
            if (bytes >= 1L << 20) return Math.Ceiling(bytes / (double)(1L << 20)).ToString("0", c) + " MB";
            return Math.Max(1, (long)Math.Ceiling(bytes / 1024.0)).ToString(c) + " KB";
        }

        public static Version parse(string text)
        {
            if (string.IsNullOrWhiteSpace(text)) return null;
            var parts = text.Trim().TrimStart('v', 'V').Split('.', '-', '+', ' ');
            var numbers = new List<int>();
            foreach (var p in parts.Take(3))
            {
                if (!int.TryParse(p, NumberStyles.None, CultureInfo.InvariantCulture, out var n)) break;
                numbers.Add(n);
            }
            if (numbers.Count == 0) return null;
            while (numbers.Count < 3) numbers.Add(0);
            return new Version(numbers[0], numbers[1], numbers[2]);
        }

        public static string installedVersion(string dir)
        {
            if (string.IsNullOrEmpty(dir)) return null;
            var registered = Registration.registeredLocation();
            if (registered != null && Dirs.same(registered, dir))
            {
                var v = parse(Registration.registeredVersion());
                if (v != null) return v.ToString(3);
            }
            try
            {
                var exe = Path.Combine(dir, Names.uiExe);
                if (!File.Exists(exe)) exe = Path.Combine(dir, Names.coreExe);
                if (!File.Exists(exe)) return null;
                var info = System.Diagnostics.FileVersionInfo.GetVersionInfo(exe);
                var v = parse(info.FileVersion) ?? parse(info.ProductVersion);
                return v?.ToString(3);
            }
            catch (Exception ex)
            {
                Log.write("não consegui ler a versão em " + dir + ": " + ex.Message);
                return null;
            }
        }
    }

    public static class Dirs
    {
        public static string full(string path) => Path.GetFullPath(path.Trim().Trim('"')).TrimEnd('\\');

        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true, EntryPoint = "CreateFileW")]
        static extern SafeFileHandle createFile(string name, uint access, uint share, IntPtr security, uint disposition, uint flags, IntPtr template);

        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true, EntryPoint = "GetFinalPathNameByHandleW")]
        static extern uint getFinalPathNameByHandle(SafeFileHandle file, StringBuilder path, uint size, uint flags);

        public static string resolved(string path)
        {
            var f = full(path);
            try
            {
                using (var h = createFile(f, 0, 7, IntPtr.Zero, 3, 0x02000000, IntPtr.Zero))
                {
                    if (h.IsInvalid) return f;
                    var sb = new StringBuilder(32768);
                    var n = getFinalPathNameByHandle(h, sb, (uint)sb.Capacity, 0);
                    if (n == 0 || n >= sb.Capacity) return f;
                    var r = sb.ToString();
                    if (r.StartsWith(@"\\?\UNC\", StringComparison.OrdinalIgnoreCase)) r = @"\\" + r.Substring(8);
                    else if (r.StartsWith(@"\\?\", StringComparison.Ordinal)) r = r.Substring(4);
                    return r.TrimEnd('\\');
                }
            }
            catch (Exception)
            {
                return f;
            }
        }

        public static bool isInside(string path, string dir)
        {
            if (string.IsNullOrEmpty(path) || string.IsNullOrEmpty(dir)) return false;
            try { return resolved(path).StartsWith(resolved(dir) + "\\", StringComparison.OrdinalIgnoreCase); }
            catch (Exception) { return false; }
        }

        public static bool same(string a, string b)
        {
            try { return string.Equals(resolved(a), resolved(b), StringComparison.OrdinalIgnoreCase); }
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
            if (string.IsNullOrEmpty(dir) || !Directory.Exists(dir)) return false;
            return File.Exists(Path.Combine(dir, Names.coreExe)) || File.Exists(Path.Combine(dir, Names.uiExe)) || hasUninstaller(dir);
        }

        public static bool hasUninstaller(string dir) => Names.uninstallerExes.Any(n => File.Exists(Path.Combine(dir, n)));

        public static bool hasPortableUninstall(string dir) => Names.portableUninstall.Concat(Names.legacyPortableUninstall).Any(n => File.Exists(Path.Combine(dir, n)));

        public static string legacy(string root, string old, string fresh)
        {
            var o = Path.Combine(root, old);
            return Directory.Exists(o) ? o : Path.Combine(root, fresh);
        }

        public static string tryFull(string path)
        {
            try { return string.IsNullOrWhiteSpace(path) ? null : full(path); }
            catch (Exception) { return null; }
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
