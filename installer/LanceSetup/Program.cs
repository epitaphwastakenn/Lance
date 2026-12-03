using System;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows;

namespace LanceSetup
{
    public sealed class Options
    {
        public bool silent;
        public bool uninstall;
        public bool verifyOnly;
        public bool update;
        public bool portable;
        public string dir;
        public bool desktop = true;
        public bool autostart = true;
        public bool launch = true;
        public bool deleteConfig;
        public bool deleteClips;
        public int waitPid;
        public bool relaunchCore;
        public bool relaunchUi;
        public string resultPath;
        public string lang;
        public Msg error;

        public static Options parse(string[] args)
        {
            var o = new Options();
            for (var i = 0; i < args.Length; i++)
            {
                var raw = args[i];
                var arg = raw.Trim();
                if (arg.StartsWith("-")) arg = "/" + arg.Substring(1);
                var at = arg.IndexOf('=');
                var name = (at > 0 ? arg.Substring(0, at + 1) : arg).ToUpperInvariant();
                var value = at > 0 ? arg.Substring(at + 1).Trim().Trim('"') : "";
                if (name == "/D=" || name == "/RESULT=")
                {
                    var rest = args.Skip(i + 1).TakeWhile(a => !a.StartsWith("/") && !a.StartsWith("-")).ToList();
                    i += rest.Count;
                    value = string.Join(" ", new[] { arg.Substring(at + 1) }.Concat(rest)).Trim().Trim('"');
                    if (name == "/D=") o.dir = value;
                    else if (isAbsolute(value)) o.resultPath = Path.GetFullPath(value);
                    else o.fail(new Msg("setup.error.badValue", raw));
                    continue;
                }
                switch (name)
                {
                    case "/S": o.silent = true; break;
                    case "/NODESKTOP": o.desktop = false; break;
                    case "/NOAUTOSTART": o.autostart = false; break;
                    case "/NOLAUNCH": o.launch = false; break;
                    case "/UNINSTALL": o.uninstall = true; break;
                    case "/KEEPCONFIG": o.deleteConfig = false; break;
                    case "/DELETECONFIG": o.deleteConfig = true; break;
                    case "/DELETECLIPS": o.deleteClips = true; break;
                    case "/VERIFY": o.verifyOnly = true; o.silent = true; break;
                    case "/UPDATE": o.update = true; break;
                    case "/PORTABLE": o.portable = true; break;
                    case "/WAITPID=":
                        if (int.TryParse(value, NumberStyles.None, CultureInfo.InvariantCulture, out var pid) && pid > 0) o.waitPid = pid;
                        else o.fail(new Msg("setup.error.badValue", raw));
                        break;
                    case "/RELAUNCH=":
                        if (!o.setRelaunch(value)) o.fail(new Msg("setup.error.badValue", raw));
                        break;
                    case "/LANG=":
                        if (Lang.known(value)) o.lang = Lang.normalize(value);
                        else o.fail(new Msg("setup.error.badValue", raw));
                        break;
                    case "": break;
                    default: o.fail(new Msg("setup.error.unknownOption", raw)); break;
                }
            }
            if (o.portable && !o.update) o.fail(new Msg("setup.error.portableNeedsUpdate"));
            if (o.update && o.uninstall) o.fail(new Msg("setup.error.updateUninstall"));
            if (o.update)
            {
                o.silent = true;
                o.launch = false;
            }
            return o;
        }

        void fail(Msg message)
        {
            if (error == null) error = message;
        }

        bool setRelaunch(string value)
        {
            var parts = value.ToLowerInvariant().Split(new[] { ',' }, StringSplitOptions.RemoveEmptyEntries).Select(p => p.Trim()).ToList();
            if (parts.Count == 1 && parts[0] == "none")
            {
                relaunchCore = relaunchUi = false;
                return true;
            }
            if (parts.Count == 0 || parts.Any(p => p != "core" && p != "ui")) return false;
            relaunchCore = true;
            relaunchUi = parts.Contains("ui");
            return true;
        }

        static bool isAbsolute(string path)
        {
            if (string.IsNullOrWhiteSpace(path) || path.IndexOfAny(Path.GetInvalidPathChars()) >= 0) return false;
            var drive = path.Length >= 3 && char.IsLetter(path[0]) && path[1] == ':' && (path[2] == '\\' || path[2] == '/');
            return drive || path.StartsWith("\\\\");
        }
    }

    public sealed class Outcome
    {
        public int code = ExitCodes.failed;
        public string version = "";
        public string from = "";
        public Msg message;
    }

    public static class Program
    {
        [STAThread]
        public static int Main(string[] args)
        {
            Log.start(args);
            var o = Options.parse(args);
            T.apply(o.lang ?? (o.verifyOnly ? T.en : Lang.detect()));
            var outcome = new Outcome();
            var code = guarded(o, outcome);
            Log.write("saída " + code);
            return code;
        }

        static int guarded(Options o, Outcome r)
        {
            if (!TestMode.valid)
            {
                Log.write("LANCE_SETUP_TEST definido sem LANCE_HOME e LANCE_DATA; nada foi feito");
                r.code = ExitCodes.testEnv;
                ResultFile.write(o.resultPath, r);
                return r.code;
            }
            try
            {
                r.code = start(o, r);
            }
            catch (Exception ex)
            {
                Log.error("falha inesperada", ex);
                r.code = ExitCodes.failed;
                r.message = new Msg("setup.error.unexpected", ex.Message);
            }
            finally
            {
                ResultFile.write(o.resultPath, r);
                Relauncher.run(o);
            }
            return r.code;
        }

        static int start(Options o, Outcome r)
        {
            if (o.waitPid > 0 && !LanceProcesses.waitExit(o.waitPid, TestMode.waitSeconds(660)))
            {
                r.message = new Msg("setup.error.waitTimeout");
                return ExitCodes.busy;
            }
            if (o.error != null)
            {
                Log.write(o.error.text(T.en));
                r.message = o.error;
                if (!o.silent) Gui.run(o, null, Msg.lines(o.error, new Msg("setup.error.options")));
                return ExitCodes.badArgs;
            }
            using (var mutex = new Mutex(false, Names.mutexName))
            {
                var owned = false;
                try { owned = mutex.WaitOne(0); }
                catch (AbandonedMutexException) { owned = true; }
                if (!owned)
                {
                    Log.write("outro instalador do Lance já está aberto");
                    r.message = new Msg("setup.error.alreadyOpen");
                    if (!o.silent) Gui.run(o, null, r.message);
                    return ExitCodes.alreadyRunning;
                }
                try { return run(o, r); }
                catch (Exception ex)
                {
                    Log.error("falha inesperada", ex);
                    r.message = new Msg("setup.error.unexpected", ex.Message);
                    if (!o.silent) Gui.run(o, null, r.message);
                    return ExitCodes.failed;
                }
                finally
                {
                    mutex.ReleaseMutex();
                }
            }
        }

        static int run(Options o, Outcome r)
        {
            Payload payload = null;
            try
            {
                if (!o.uninstall && !o.verifyOnly && !o.update && SetupInfo.isUninstaller)
                {
                    Log.write("rodando como " + Path.GetFileName(SetupInfo.selfPath) + ": modo desinstalação");
                    o.uninstall = true;
                }
                if (!o.uninstall)
                {
                    payload = Payload.open(SetupInfo.selfPath);
                    if (payload == null) throw new SetupError(new Msg("setup.error.incomplete"));
                    r.version = payload.version;
                }
                if (o.verifyOnly)
                {
                    payload.verify(f => { });
                    Log.write("pacote ok: versão " + payload.version + ", " + payload.fileCount + " arquivos, " + payload.unpackedSize + " bytes");
                    return ExitCodes.ok;
                }
                if (!o.silent) return Gui.run(o, payload, null, r);
                if (o.uninstall) return silentUninstall(o);
                return o.update ? silentUpdate(o, payload, r) : silentInstall(o, payload, r);
            }
            catch (SetupError ex)
            {
                Log.write("ERRO " + ex.msg.text(T.en));
                r.message = ex.msg;
                if (!o.silent) Gui.run(o, null, ex.msg);
                return ex.code;
            }
            finally
            {
                payload?.Dispose();
            }
        }

        static int silentInstall(Options o, Payload payload, Outcome r)
        {
            var dir = o.dir ?? Registration.registeredLocation() ?? Names.defaultInstallDir;
            r.from = SetupInfo.installedVersion(Dirs.tryFull(dir)) ?? "";
            var plan = new InstallPlan { dir = dir, desktop = o.desktop, autostart = o.autostart };
            var result = new Installer(payload, plan, null).run();
            if (o.launch) Launcher.start(result.dir, DotnetRuntime.desktop10Installed());
            return ExitCodes.ok;
        }

        static int silentUpdate(Options o, Payload payload, Outcome r)
        {
            var dir = Dirs.tryFull(o.dir);
            if (dir == null || !Dirs.looksLikeLance(dir)) throw new SetupError(new Msg("setup.error.updateTarget", (object)o.dir ?? new Msg("setup.error.noFolder")), ExitCodes.badTarget);
            r.from = SetupInfo.installedVersion(dir) ?? "";
            var from = SetupInfo.parse(r.from);
            var to = SetupInfo.parse(payload.version);
            Log.write("atualização de " + (r.from.Length > 0 ? r.from : "?") + " para " + payload.version + " em " + dir);
            if (from != null && to != null && from > to) throw new SetupError(new Msg("setup.error.downgrade", r.from), ExitCodes.badTarget);
            if (from != null && to != null && from == to) throw new SetupError(new Msg("setup.error.sameVersion", r.from), ExitCodes.badTarget);
            var plan = InstallPlan.current(dir, o.portable);
            new Installer(payload, plan, null).run();
            return ExitCodes.ok;
        }

        static int silentUninstall(Options o)
        {
            var dir = Uninstaller.locate(o.dir);
            if (dir == null) throw new SetupError(new Msg("setup.error.notFound"), ExitCodes.badTarget);
            var result = Uninstaller.run(new UninstallPlan { dir = dir, deleteConfig = o.deleteConfig, deleteClips = o.deleteClips }, null);
            if (result.selfDeleteExe != null) SelfDelete.schedule(result.selfDeleteExe, result.selfDeleteDir);
            return result.complete ? ExitCodes.ok : ExitCodes.partial;
        }
    }

    public static class ResultFile
    {
        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true, EntryPoint = "MoveFileExW")]
        static extern bool moveFileEx(string from, string to, uint flags);

        public static void write(string path, Outcome r)
        {
            if (string.IsNullOrEmpty(path)) return;
            try
            {
                var finished = DateTime.UtcNow.ToString("yyyy-MM-dd'T'HH:mm:ss'Z'", CultureInfo.InvariantCulture);
                var json = "{ \"code\": " + r.code.ToString(CultureInfo.InvariantCulture) + ", \"version\": " + quote(r.version) + ", \"from\": " + quote(r.from) + ", \"message\": " + quote(r.code == ExitCodes.ok ? "" : r.message?.text(T.en)) + ", \"log\": " + quote(Log.path) + ", \"finishedUtc\": " + quote(finished) + " }\n";
                var temp = path + ".tmp";
                File.WriteAllText(temp, json, new UTF8Encoding(false));
                if (!moveFileEx(temp, path, 0x1 | 0x8)) throw new IOException("MoveFileEx: erro " + Marshal.GetLastWin32Error());
                Log.write("resultado gravado em " + path + " (código " + r.code + ")");
            }
            catch (Exception ex)
            {
                Log.write("não consegui gravar o resultado em " + path + ": " + ex.Message);
            }
        }

        public static string quote(string text)
        {
            var sb = new StringBuilder("\"");
            foreach (var c in text ?? "")
            {
                switch (c)
                {
                    case '"': sb.Append("\\\""); break;
                    case '\\': sb.Append("\\\\"); break;
                    case '\n': sb.Append("\\n"); break;
                    case '\r': sb.Append("\\r"); break;
                    case '\t': sb.Append("\\t"); break;
                    default:
                        if (c < 0x20) sb.Append("\\u").Append(((int)c).ToString("x4", CultureInfo.InvariantCulture));
                        else sb.Append(c);
                        break;
                }
            }
            return sb.Append('"').ToString();
        }
    }

    public static class Relauncher
    {
        public static void run(Options o)
        {
            if (!o.relaunchCore) return;
            var dir = Dirs.tryFull(o.dir);
            if (dir == null)
            {
                Log.write("/RELAUNCH: sem /D=, nada para abrir");
                return;
            }
            var exe = Path.Combine(dir, Names.coreExe);
            var args = o.relaunchUi ? "--open-ui" : "--background";
            if (!File.Exists(exe))
            {
                Log.write("/RELAUNCH: não existe " + exe);
                return;
            }
            if (TestMode.active && (!TestMode.launch || !Dirs.isInside(exe, TestMode.home)))
            {
                Log.write("modo de teste: não relançado: " + exe + " " + args);
                return;
            }
            try
            {
                using (var p = Process.Start(new ProcessStartInfo(exe, args) { UseShellExecute = false, WorkingDirectory = dir })) Log.write("relançado: " + exe + " " + args + (p != null ? " (pid " + p.Id + ")" : ""));
            }
            catch (Exception ex)
            {
                Log.error("relançando o Lance", ex);
            }
        }
    }

    public static class Gui
    {
        static bool used;

        public static int run(Options o, Payload payload, Msg fatal, Outcome r = null)
        {
            if (used) return ExitCodes.failed;
            used = true;
            var app = new Application { ShutdownMode = ShutdownMode.OnMainWindowClose };
            app.DispatcherUnhandledException += (s, e) =>
            {
                Log.error("erro na janela", e.Exception);
                e.Handled = true;
            };
            var window = new SetupWindow(o, payload, fatal);
            app.Run(window);
            if (r != null && window.failure != null) r.message = window.failure;
            var result = window.uninstallResult;
            if (result != null && result.selfDeleteExe != null) SelfDelete.schedule(result.selfDeleteExe, result.selfDeleteDir);
            return fatal != null ? ExitCodes.failed : window.exitCode;
        }
    }
}
