using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Threading;

namespace LanceSetup
{
    public delegate void Report(double fraction, string status, string detail);

    public sealed class InstallPlan
    {
        public string dir;
        public bool startMenu = true;
        public bool desktop = true;
        public bool autostart = true;
        public bool portable;

        public static InstallPlan current(string dir, bool portableFlag)
        {
            var portable = Dirs.hasUninstaller(dir) ? false : Dirs.hasPortableUninstall(dir) || portableFlag;
            if (portable != portableFlag) Log.write("modo " + (portable ? "portátil" : "instalado") + " detectado em " + dir + ", diferente do pedido");
            if (portable) return new InstallPlan { dir = dir, portable = true, startMenu = false, desktop = false, autostart = false };
            return new InstallPlan { dir = dir, startMenu = ShellLinks.pointsInto(ShellLinks.startMenuLink, dir), desktop = ShellLinks.pointsInto(ShellLinks.desktopLink, dir), autostart = Registration.runsFrom(dir) };
        }
    }

    public sealed class InstallResult
    {
        public string dir;
        public string version;
        public bool upgraded;
        public long bytes;
    }

    public sealed class Installer
    {
        readonly Payload payload;
        readonly InstallPlan plan;
        readonly Report report;

        public Installer(Payload payload, InstallPlan plan, Report report)
        {
            this.payload = payload;
            this.plan = plan;
            this.report = report ?? ((f, s, d) => { });
        }

        public static Msg validate(string raw, long needed)
        {
            if (string.IsNullOrWhiteSpace(raw)) return new Msg("setup.dir.empty");
            var text = raw.Trim().Trim('"');
            if (text.StartsWith("\\\\")) return new Msg("setup.dir.network");
            if (text.IndexOfAny(Path.GetInvalidPathChars()) >= 0 || text.IndexOfAny(new[] { '*', '?', '"', '<', '>', '|' }) >= 0 || !Path.IsPathRooted(text) || text.Length < 3 || text[1] != ':') return new Msg("setup.dir.invalid");
            string dir;
            try { dir = Dirs.full(text); }
            catch (Exception) { return new Msg("setup.dir.invalid"); }
            if (TestMode.active && !Dirs.isInside(dir, TestMode.home)) return new Msg("setup.error.testHome");
            if (!Dirs.isSafe(dir)) return new Msg("setup.dir.protected", Path.Combine(dir, "Lance"));
            foreach (var root in new[] { Environment.GetFolderPath(Environment.SpecialFolder.Windows), Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), Environment.GetFolderPath(Environment.SpecialFolder.ProgramFilesX86), Environment.GetEnvironmentVariable("ProgramW6432") })
            {
                if (!string.IsNullOrEmpty(root) && (Dirs.same(dir, root) || Dirs.isInside(dir, root))) return new Msg("setup.dir.admin");
            }
            if (File.Exists(dir)) return new Msg("setup.dir.isFile");
            if (Directory.Exists(dir) && !Dirs.isEmpty(dir) && !Dirs.looksLikeLance(dir) && !canMerge(dir)) return new Msg("setup.dir.notEmpty");
            if (Dirs.isInside(SetupInfo.selfPath, dir)) return new Msg("setup.dir.selfInside");
            try
            {
                var drive = new DriveInfo(Path.GetPathRoot(dir));
                if (!drive.IsReady) return new Msg("setup.dir.driveMissing", drive.Name);
                if (needed > 0 && drive.AvailableFreeSpace < needed + (64L << 20)) return new Msg("setup.dir.space", drive.Name.TrimEnd('\\'), SetupInfo.size(needed), SetupInfo.size(drive.AvailableFreeSpace));
            }
            catch (Exception ex)
            {
                Log.write("não consegui ver o espaço livre de " + dir + ": " + ex.Message);
            }
            return null;
        }

        static bool canMerge(string dir)
        {
            if (!Dirs.same(dir, Names.defaultInstallDir) && !Dirs.same(dir, Registration.registeredLocation() ?? "") && !string.Equals(Path.GetFileName(dir), "Lance", StringComparison.OrdinalIgnoreCase)) return false;
            try
            {
                if (Directory.EnumerateFileSystemEntries(dir).Select(Path.GetFileName).Any(n => Names.knownItems.Contains(n, StringComparer.OrdinalIgnoreCase))) return false;
                return !Directory.EnumerateFiles(dir, "*.exe", SearchOption.AllDirectories).Any();
            }
            catch (Exception)
            {
                return false;
            }
        }

        public InstallResult run()
        {
            var problem = validate(plan.dir, payload.unpackedSize);
            if (problem != null) throw new SetupError(problem, ExitCodes.badTarget);
            var dir = Dirs.full(plan.dir.Trim().Trim('"'));
            var parent = Path.GetDirectoryName(dir);
            var name = Path.GetFileName(dir);
            var hadOld = Directory.Exists(dir) && !Dirs.isEmpty(dir);
            var oldItems = !plan.portable && Dirs.same(Registration.registeredLocation() ?? "", dir) ? Registration.registeredItems() : null;
            Log.write("instalando " + payload.version + " em " + dir + (hadOld ? " (atualização)" : "") + (plan.portable ? "; portátil" : "; menu iniciar=" + plan.startMenu + ", área de trabalho=" + plan.desktop + ", iniciar com o Windows=" + plan.autostart));

            report(0, T.t("setup.status.verifying"), null);
            payload.verify(f => report(f * 0.1, T.t("setup.status.verifying"), null));

            if (LanceProcesses.anyRunning(dir))
            {
                report(0.1, T.t("setup.status.closing"), null);
                if (!LanceProcesses.closeAll(dir, s => report(0.1, s, null))) throw new SetupError(new Msg("setup.error.closeFailed", dir), ExitCodes.busy);
            }

            Directory.CreateDirectory(parent);
            cleanLeftovers(parent, name);
            var staging = Path.Combine(parent, name + ".instalando-" + token());
            var backup = Path.Combine(parent, name + ".anterior-" + token());
            var movedOld = false;
            var swapped = false;
            var carried = new List<string>();
            var stage = "arquivos";
            var before = plan.portable ? null : Snapshot.take();
            try
            {
                Directory.CreateDirectory(staging);
                hide(staging);
                var items = payload.extract(staging, (f, file) => report(0.1 + f * 0.75, T.t("setup.status.copying"), file));
                failPoint("extrair");
                var scripts = Names.portableUninstall.Concat(Names.legacyPortableUninstall).ToList();
                var payloadHasScripts = scripts.Any(s => File.Exists(Path.Combine(staging, s)));
                if (!plan.portable)
                {
                    payload.writeUninstaller(Path.Combine(staging, Names.uninstallerExe));
                    if (!items.Contains(Names.uninstallerExe, StringComparer.OrdinalIgnoreCase)) items.Add(Names.uninstallerExe);
                    foreach (var script in scripts)
                    {
                        var p = Path.Combine(staging, script);
                        if (File.Exists(p)) File.Delete(p);
                        items.RemoveAll(i => string.Equals(i, script, StringComparison.OrdinalIgnoreCase));
                    }
                }

                report(0.86, T.t("setup.status.swapping"), null);
                if (Directory.Exists(dir))
                {
                    if (LanceProcesses.anyRunning(dir))
                    {
                        Log.write("o Lance abriu de novo durante a instalação; fechando antes da troca");
                        if (!LanceProcesses.closeAll(dir, st => report(0.86, st, null))) throw new SetupError(new Msg("setup.error.closeFailed", dir), ExitCodes.busy);
                    }
                    retry(() => Directory.Move(dir, backup), "mover a versão anterior");
                    movedOld = true;
                    hide(backup);
                }
                retry(() => Directory.Move(staging, dir), "colocar a versão nova");
                swapped = true;
                unhide(dir);
                failPoint("trocar");

                if (plan.portable)
                {
                    if (movedOld && !payloadHasScripts) keepPortableScripts(backup, dir);
                }
                else
                {
                    stage = "atalhos";
                    report(0.9, T.t("setup.status.shortcuts"), null);
                    if (plan.startMenu) ShellLinks.create(ShellLinks.startMenuLink, dir);
                    if (plan.desktop) ShellLinks.create(ShellLinks.desktopLink, dir);
                    else ShellLinks.removeIfOurs(ShellLinks.desktopLink, dir);
                    stage = "inicialização";
                    if (plan.autostart) Registration.setRun(dir);
                    else Registration.removeRunIfOurs(dir);
                }
                failPoint("atalhos");

                stage = "registro";
                var bytes = Dirs.sizeOf(dir);
                if (!plan.portable)
                {
                    report(0.95, T.t("setup.status.registering"), null);
                    Registration.writeUninstall(dir, payload.version, bytes, items);
                }
                failPoint("registro");

                stage = "arquivos";
                if (movedOld) carryOver(backup, dir, items, oldItems, carried);
                failPoint("manter");

                report(0.98, T.t("setup.status.cleaning"), null);
                if (movedOld && !Dirs.tryDelete(backup)) Log.write("a cópia anterior ficou em " + backup + " (sai na próxima instalação)");
                report(1, T.t("setup.status.done"), null);
                Log.write("instalação concluída: " + items.Count + " itens, " + bytes / 1024 + " KB");
                return new InstallResult { dir = dir, version = payload.version, upgraded = hadOld, bytes = bytes };
            }
            catch (Exception ex)
            {
                Log.error("instalação", ex);
                var restored = rollback(dir, backup, movedOld, swapped, carried, before);
                var message = Msg.join(ex is SetupError se ? se.msg : friendly(ex, dir, stage), restored ? new Msg("setup.error.nothingChanged") : new Msg("setup.error.seeLog", Names.logHint));
                if (ex is SetupError known) throw new SetupError(message, known.code);
                throw new SetupError(message, ex);
            }
            finally
            {
                if (Directory.Exists(staging)) Dirs.tryDelete(staging);
            }
        }

        bool rollback(string dir, string backup, bool movedOld, bool swapped, List<string> carried, Snapshot before)
        {
            Log.write("desfazendo a instalação");
            var ok = true;
            try
            {
                foreach (var entryName in carried)
                {
                    try
                    {
                        Dirs.move(Path.Combine(dir, entryName), Path.Combine(backup, entryName));
                        Log.write("devolvido para a pasta anterior: " + entryName);
                    }
                    catch (Exception ex)
                    {
                        ok = false;
                        Log.write("não consegui devolver " + entryName + ": " + ex.Message);
                    }
                }
                if (!ok) Log.write("a pasta nova fica em " + dir + " e a anterior em " + backup + ", para não perder arquivos seus");
                if (ok && swapped && !Dirs.tryDelete(dir))
                {
                    ok = false;
                    Log.write("não consegui apagar a versão nova em " + dir);
                }
                if (ok && movedOld)
                {
                    retry(() => Directory.Move(backup, dir), "devolver a versão anterior");
                    unhide(dir);
                    Log.write("versão anterior devolvida em " + dir);
                }
                if (swapped && before != null) before.restore(dir, movedOld && ok);
            }
            catch (Exception ex)
            {
                ok = false;
                Log.error("desfazendo", ex);
            }
            Log.write(ok ? "instalação desfeita" : "não consegui desfazer tudo");
            return ok;
        }

        static void carryOver(string backup, string dir, List<string> items, string[] oldItems, List<string> carried)
        {
            foreach (var entry in Directory.EnumerateFileSystemEntries(backup).ToList())
            {
                var entryName = Path.GetFileName(entry);
                if (Names.knownItems.Contains(entryName, StringComparer.OrdinalIgnoreCase) || items.Contains(entryName, StringComparer.OrdinalIgnoreCase)) continue;
                if (oldItems != null && oldItems.Contains(entryName, StringComparer.OrdinalIgnoreCase)) continue;
                var dest = Path.Combine(dir, entryName);
                if (Dirs.exists(dest)) continue;
                try
                {
                    Dirs.move(entry, dest);
                    carried.Add(entryName);
                    Log.write("mantido da pasta anterior: " + entryName);
                }
                catch (Exception ex)
                {
                    Log.write("não consegui manter " + entryName + ": " + ex.Message);
                }
            }
        }

        static void keepPortableScripts(string backup, string dir)
        {
            foreach (var script in Names.portableUninstall.Concat(Names.legacyPortableUninstall))
            {
                var from = Path.Combine(backup, script);
                var to = Path.Combine(dir, script);
                if (!File.Exists(from) || Dirs.exists(to)) continue;
                File.Copy(from, to);
                Log.write("mantido da cópia portátil anterior: " + script);
            }
        }

        static void cleanLeftovers(string parent, string name)
        {
            foreach (var pattern in new[] { name + ".instalando-*", name + ".anterior-*" })
            {
                foreach (var d in Directory.GetDirectories(parent, pattern))
                {
                    Log.write("apagando sobra de uma instalação anterior: " + d);
                    Dirs.tryDelete(d);
                }
            }
        }

        static void failPoint(string step)
        {
            if (TestMode.failAt == step) throw new SetupError(new Msg("setup.error.simulated", step));
        }

        public static Msg friendly(Exception ex, string dir, string stage)
        {
            if (stage == "registro") return new Msg("setup.fail.register");
            if (stage == "inicialização") return new Msg("setup.fail.autostart");
            if (stage == "atalhos") return new Msg("setup.fail.shortcuts");
            if (ex is UnauthorizedAccessException) return new Msg("setup.fail.access", dir);
            if (ex is IOException io)
            {
                var code = io.HResult & 0xFFFF;
                if (code == 112 || code == 39) return new Msg("setup.fail.diskFull");
                if (code == 32 || code == 33 || code == 5) return new Msg("setup.fail.inUse", dir);
            }
            if (ex is InvalidDataException) return new Msg("setup.fail.corrupt");
            return new Msg("setup.error.unexpected", ex.Message);
        }

        static void retry(Action action, string what)
        {
            for (var i = 0; ; i++)
            {
                try
                {
                    action();
                    return;
                }
                catch (Exception ex) when (i < 9 && (ex is IOException || ex is UnauthorizedAccessException))
                {
                    Log.write("tentando de novo " + what + ": " + ex.Message);
                    Thread.Sleep(300 + i * 200);
                }
            }
        }

        static string token() => Guid.NewGuid().ToString("N").Substring(0, 8);

        static void hide(string dir)
        {
            try { new DirectoryInfo(dir).Attributes |= FileAttributes.Hidden; }
            catch (Exception)
            {
            }
        }

        static void unhide(string dir)
        {
            try { new DirectoryInfo(dir).Attributes &= ~FileAttributes.Hidden; }
            catch (Exception)
            {
            }
        }
    }

    sealed class Snapshot
    {
        string run;
        bool startMenu;
        bool desktop;

        RegistryValues uninstall;

        public static Snapshot take() => new Snapshot { run = Registration.runValue(), startMenu = File.Exists(ShellLinks.startMenuLink), desktop = File.Exists(ShellLinks.desktopLink), uninstall = Registration.uninstallValues() };

        public void restore(string dir, bool oldRestored)
        {
            restoreLink(ShellLinks.startMenuLink, startMenu, dir, oldRestored);
            restoreLink(ShellLinks.desktopLink, desktop, dir, oldRestored);
            if (run == null) Registration.removeRunIfOurs(dir);
            else if (Registration.runValue() != run) Registration.setRunValue(run);
            if (!RegistryValues.same(Registration.uninstallValues(), uninstall)) Registration.restoreUninstall(uninstall);
        }

        static void restoreLink(string link, bool existed, string dir, bool oldRestored)
        {
            try
            {
                if (!existed) ShellLinks.removeIfOurs(link, dir);
                else if (!File.Exists(link) && oldRestored) ShellLinks.create(link, dir);
            }
            catch (Exception ex)
            {
                Log.write("não consegui restaurar o atalho " + link + ": " + ex.Message);
            }
        }
    }

    public sealed class UninstallPlan
    {
        public string dir;
        public bool deleteConfig;
        public bool deleteClips;
    }

    public sealed class UninstallResult
    {
        public bool complete;
        public List<string> leftovers = new List<string>();
        public List<Msg> notes = new List<Msg>();
        public string selfDeleteExe;
        public string selfDeleteDir;
    }

    public static class Uninstaller
    {
        public static string locate(string explicitDir)
        {
            if (!string.IsNullOrWhiteSpace(explicitDir)) return Dirs.full(explicitDir);
            var self = SetupInfo.selfPath;
            var selfDir = Path.GetDirectoryName(self);
            if (Names.isUninstallerName(Path.GetFileName(self)) && Dirs.looksLikeLance(selfDir)) return Dirs.full(selfDir);
            var registered = Registration.registeredLocation();
            if (!string.IsNullOrWhiteSpace(registered) && Directory.Exists(registered)) return Dirs.full(registered);
            return null;
        }

        public static UninstallResult run(UninstallPlan plan, Report report)
        {
            report = report ?? ((f, s, d) => { });
            var dir = plan.dir;
            var result = new UninstallResult();
            if (string.IsNullOrEmpty(dir) || !Dirs.isSafe(dir) || !Dirs.looksLikeLance(dir)) throw new SetupError(new Msg("setup.error.notFoundIn", (object)dir ?? new Msg("setup.error.noFolder")), ExitCodes.badTarget);
            if (TestMode.active && !Dirs.isInside(dir, TestMode.home)) throw new SetupError(new Msg("setup.error.testHome"), ExitCodes.badTarget);
            Log.write("desinstalando de " + dir + "; apagar configurações=" + plan.deleteConfig + ", apagar clipes=" + plan.deleteClips);

            if (LanceProcesses.anyRunning(dir))
            {
                report(0.05, T.t("setup.status.closing"), null);
                if (!LanceProcesses.closeAll(dir, s => report(0.05, s, null))) throw new SetupError(new Msg("setup.error.closeFailed", dir), ExitCodes.busy);
            }

            report(0.2, T.t("setup.status.removingLinks"), null);
            ShellLinks.removeIfOurs(ShellLinks.startMenuLink, dir);
            ShellLinks.removeIfOurs(ShellLinks.desktopLink, dir);
            Registration.removeRunIfOurs(dir);

            var data = DataPaths.resolve();
            var other = LanceProcesses.elsewhere(dir, TestMode.home == null, TestMode.data == null);
            if (other != null)
            {
                Log.write("outro Lance está aberto: " + other + "; dados compartilhados ficam");
                result.notes.Add(new Msg("setup.note.otherOpen", other));
            }
            else
            {
                report(0.3, T.t("setup.status.removingData"), data.local);
                if (!string.IsNullOrEmpty(data.bufferDir))
                {
                    var n = removeFiles(data.bufferDir, "lance-*.chunk");
                    if (n > 0) Log.write("apagados " + n + " blocos do buffer em " + data.bufferDir);
                    removeIfEmpty(data.bufferDir);
                }
                removeTree(data.local, dir, result);
                if (!Dirs.same(data.uiData, data.local)) removeTree(data.uiData, dir, result);
                if (plan.deleteConfig)
                {
                    report(0.4, T.t("setup.status.removingConfig"), data.roaming);
                    removeTree(data.roaming, dir, result);
                }
                else if (Directory.Exists(data.roaming)) result.notes.Add(new Msg("setup.note.configKept", data.roaming));
                if (plan.deleteClips)
                {
                    report(0.45, T.t("setup.status.removingClips"), data.clipsDir);
                    var n = 0;
                    foreach (var d in new[] { data.clipsDir }.Concat(data.recordingsDirs).Distinct(StringComparer.OrdinalIgnoreCase)) n += removeFiles(d, "Lance_*.mkv", "Lance_*.mp4", "Lance_*.lance.json");
                    foreach (var d in data.exportsDirs) n += removeFiles(d, "*.mp4", "*.mkv");
                    Log.write("apagados " + n + " arquivos de clipes, gravações e exportações");
                    foreach (var d in data.exportsDirs) removeIfEmpty(d);
                    foreach (var d in data.recordingsDirs) removeIfEmpty(d);
                    removeIfEmpty(data.clipsDir);
                }
                else if (Directory.Exists(data.clipsDir)) result.notes.Add(new Msg("setup.note.clipsKept", data.clipsDir));
            }

            report(0.6, T.t("setup.status.removingFiles"), dir);
            var self = SetupInfo.selfPath;
            var selfInside = Dirs.isInside(self, dir);
            var items = new HashSet<string>(Names.knownItems, StringComparer.OrdinalIgnoreCase);
            foreach (var i in Registration.registeredItems() ?? new string[0]) items.Add(i);
            var list = items.Where(i => i.IndexOfAny(new[] { '\\', '/', ':' }) < 0 && i != "." && i != "..").ToList();
            var k = 0;
            foreach (var item in list)
            {
                k++;
                var path = Path.Combine(dir, item);
                if (selfInside && string.Equals(Path.GetFullPath(path), Path.GetFullPath(self), StringComparison.OrdinalIgnoreCase)) continue;
                if (!Dirs.exists(path)) continue;
                report(0.6 + 0.35 * k / list.Count, T.t("setup.status.removingFiles"), item);
                if (!Dirs.tryDelete(path)) result.leftovers.Add(path);
            }

            result.complete = result.leftovers.Count == 0;
            if (result.complete)
            {
                Registration.removeUninstall(dir);
                var uninstaller = Path.Combine(dir, Names.uninstallerExe);
                if (selfInside)
                {
                    result.selfDeleteExe = self;
                    result.selfDeleteDir = dir;
                }
                else
                {
                    if (File.Exists(uninstaller) && !Dirs.tryDelete(uninstaller)) result.leftovers.Add(uninstaller);
                    removeIfEmpty(dir);
                }
                var extra = Directory.Exists(dir) ? Directory.EnumerateFileSystemEntries(dir).Where(e => !Dirs.same(e, self)).Select(Path.GetFileName).ToList() : new List<string>();
                if (extra.Count > 0)
                {
                    Log.write("arquivos que não são do Lance ficaram em " + dir + ": " + string.Join(", ", extra));
                    result.notes.Add(new Msg("setup.note.folderKept", dir));
                }
            }
            else Log.write("não consegui apagar: " + string.Join("; ", result.leftovers));
            report(1, T.t("setup.status.done"), null);
            Log.write("desinstalação " + (result.complete ? "concluída" : "incompleta"));
            return result;
        }

        static void removeTree(string path, string installDir, UninstallResult result)
        {
            if (string.IsNullOrEmpty(path) || !Directory.Exists(path)) return;
            if (!Dirs.isSafe(path, installDir))
            {
                Log.write("ignorado (pasta protegida): " + path);
                return;
            }
            if (Dirs.tryDelete(path)) Log.write("apagado: " + path);
            else result.notes.Add(new Msg("setup.note.cannotDelete", path));
        }

        static int removeFiles(string dir, params string[] patterns)
        {
            if (string.IsNullOrEmpty(dir) || !Directory.Exists(dir)) return 0;
            var count = 0;
            foreach (var file in patterns.SelectMany(p => Directory.GetFiles(dir, p)).Distinct(StringComparer.OrdinalIgnoreCase))
            {
                try
                {
                    File.SetAttributes(file, FileAttributes.Normal);
                    File.Delete(file);
                    count++;
                }
                catch (Exception ex)
                {
                    Log.write("não consegui apagar " + file + ": " + ex.Message);
                }
            }
            return count;
        }

        static void removeIfEmpty(string dir)
        {
            try
            {
                if (!string.IsNullOrEmpty(dir) && Directory.Exists(dir) && Dirs.isEmpty(dir) && Dirs.isSafe(dir))
                {
                    Directory.Delete(dir);
                    Log.write("pasta vazia removida: " + dir);
                }
            }
            catch (Exception ex)
            {
                Log.write("não consegui remover " + dir + ": " + ex.Message);
            }
        }
    }

    public static class SelfDelete
    {
        public static void schedule(string exe, string dir)
        {
            var ping = Path.Combine(Environment.SystemDirectory, "ping.exe");
            var script = "for /l %i in (1,1,60) do (\"" + ping + "\" -n 2 127.0.0.1 >nul & del /f /q \"!lanceSelfExe!\" 2>nul & if not exist \"!lanceSelfExe!\" (rd \"!lanceSelfDir!\" 2>nul & exit /b 0))";
            try
            {
                var info = new ProcessStartInfo(Path.Combine(Environment.SystemDirectory, "cmd.exe"), "/d /v:on /s /c \"" + script + "\"") { UseShellExecute = false, CreateNoWindow = true, WorkingDirectory = Environment.SystemDirectory };
                info.EnvironmentVariables["lanceSelfExe"] = exe;
                info.EnvironmentVariables["lanceSelfDir"] = dir;
                Process.Start(info)?.Dispose();
                Log.write("autoexclusão agendada: " + exe);
            }
            catch (Exception ex)
            {
                Log.error("agendando a autoexclusão", ex);
            }
        }
    }

    public static class Launcher
    {
        public static void start(string dir, bool runtime)
        {
            if (TestMode.active)
            {
                Log.write("modo de teste: o Lance não é aberto");
                return;
            }
            var exe = Path.Combine(dir, runtime ? Names.uiExe : Names.coreExe);
            try
            {
                Process.Start(new ProcessStartInfo(exe, runtime ? "" : "--background") { UseShellExecute = false, WorkingDirectory = dir })?.Dispose();
                Log.write("aberto: " + exe);
            }
            catch (Exception ex)
            {
                Log.error("abrindo o Lance", ex);
            }
        }
    }
}
