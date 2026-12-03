using System;
using System.Linq;
using System.Threading;
using System.Windows;

namespace LanceSetup
{
    public sealed class Options
    {
        public bool silent;
        public bool uninstall;
        public bool verifyOnly;
        public string dir;
        public bool desktop = true;
        public bool autostart = true;
        public bool launch = true;
        public bool deleteConfig;
        public bool deleteClips;
        public string error;

        public static Options parse(string[] args)
        {
            var o = new Options();
            for (var i = 0; i < args.Length; i++)
            {
                var arg = args[i].Trim();
                if (arg.StartsWith("-")) arg = "/" + arg.Substring(1);
                if (arg.StartsWith("/D=", StringComparison.OrdinalIgnoreCase))
                {
                    var rest = args.Skip(i + 1).TakeWhile(a => !a.StartsWith("/") && !a.StartsWith("-")).ToList();
                    i += rest.Count;
                    o.dir = string.Join(" ", new[] { arg.Substring(3) }.Concat(rest)).Trim().Trim('"');
                    continue;
                }
                switch (arg.ToUpperInvariant())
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
                    case "": break;
                    default: o.error = "Opção desconhecida: " + args[i]; break;
                }
            }
            return o;
        }
    }

    public static class Program
    {
        [STAThread]
        public static int Main(string[] args)
        {
            var o = Options.parse(args);
            Log.start(args);
            var code = guarded(o);
            Log.write("saída " + code);
            return code;
        }

        static int guarded(Options o)
        {
            if (!TestMode.valid)
            {
                Log.write("LANCE_SETUP_TEST definido sem LANCE_HOME e LANCE_DATA; nada foi feito");
                return ExitCodes.testEnv;
            }
            if (o.error != null)
            {
                Log.write(o.error);
                if (!o.silent) Gui.run(o, null, o.error + "\n\nOpções: /S, /D=<pasta>, /NODESKTOP, /NOAUTOSTART, /NOLAUNCH, /uninstall [/S] [/KEEPCONFIG | /DELETECONFIG] [/DELETECLIPS].");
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
                    if (!o.silent) Gui.run(o, null, "O instalador do Lance já está aberto em outra janela.");
                    return ExitCodes.alreadyRunning;
                }
                try { return run(o); }
                catch (Exception ex)
                {
                    Log.error("falha inesperada", ex);
                    if (!o.silent) Gui.run(o, null, "Erro inesperado: " + ex.Message);
                    return ExitCodes.failed;
                }
                finally
                {
                    mutex.ReleaseMutex();
                }
            }
        }

        static int run(Options o)
        {
            Payload payload = null;
            try
            {
                if (!o.uninstall && !o.verifyOnly && SetupInfo.isUninstaller)
                {
                    Log.write("rodando como " + Names.uninstallerExe + ": modo desinstalação");
                    o.uninstall = true;
                }
                if (!o.uninstall)
                {
                    payload = Payload.open(SetupInfo.selfPath);
                    if (payload == null) throw new SetupError("O instalador está incompleto ou corrompido. Baixe o Lance-Setup.exe de novo.");
                }
                if (o.verifyOnly)
                {
                    payload.verify(f => { });
                    Log.write("pacote ok: versão " + payload.version + ", " + payload.fileCount + " arquivos, " + payload.unpackedSize + " bytes");
                    return ExitCodes.ok;
                }
                if (!o.silent) return Gui.run(o, payload, null);
                return o.uninstall ? silentUninstall(o) : silentInstall(o, payload);
            }
            catch (SetupError ex)
            {
                Log.write("ERRO " + ex.Message);
                if (!o.silent) Gui.run(o, null, ex.Message);
                return ex.code;
            }
            finally
            {
                payload?.Dispose();
            }
        }

        static int silentInstall(Options o, Payload payload)
        {
            var dir = o.dir ?? Registration.registeredLocation() ?? Names.defaultInstallDir;
            var plan = new InstallPlan { dir = dir, desktop = o.desktop, autostart = o.autostart };
            var result = new Installer(payload, plan, null).run();
            if (o.launch) Launcher.start(result.dir, DotnetRuntime.desktop10Installed());
            return ExitCodes.ok;
        }

        static int silentUninstall(Options o)
        {
            var dir = Uninstaller.locate(o.dir);
            if (dir == null) throw new SetupError("Não encontrei uma instalação do Lance.", ExitCodes.badTarget);
            var result = Uninstaller.run(new UninstallPlan { dir = dir, deleteConfig = o.deleteConfig, deleteClips = o.deleteClips }, null);
            if (result.selfDeleteExe != null) SelfDelete.schedule(result.selfDeleteExe, result.selfDeleteDir);
            return result.complete ? ExitCodes.ok : ExitCodes.partial;
        }
    }

    public static class Gui
    {
        static bool used;

        public static int run(Options o, Payload payload, string fatal)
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
            var result = window.uninstallResult;
            if (result != null && result.selfDeleteExe != null) SelfDelete.schedule(result.selfDeleteExe, result.selfDeleteDir);
            return fatal != null ? ExitCodes.failed : window.exitCode;
        }
    }
}
