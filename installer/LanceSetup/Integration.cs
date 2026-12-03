using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text.RegularExpressions;
using Microsoft.Win32;

namespace LanceSetup
{
    public static class Registration
    {
        const string uninstallRoot = @"Software\Microsoft\Windows\CurrentVersion\Uninstall\";
        const string runKey = @"Software\Microsoft\Windows\CurrentVersion\Run";

        public static string uninstallKey => uninstallRoot + Names.registryName;
        public static string runCommand(string dir) => "\"" + Path.Combine(dir, Names.coreExe) + "\" --background";

        public static string runValue()
        {
            using (var key = Registry.CurrentUser.OpenSubKey(runKey, false)) return key?.GetValue(Names.registryName) as string;
        }

        public static void setRun(string dir)
        {
            using (var key = Registry.CurrentUser.CreateSubKey(runKey, true)) key.SetValue(Names.registryName, runCommand(dir), RegistryValueKind.String);
            Log.write("inicialização com o Windows: " + Names.registryName + " = " + runCommand(dir));
        }

        public static void setRunValue(string value)
        {
            using (var key = Registry.CurrentUser.CreateSubKey(runKey, true)) key.SetValue(Names.registryName, value, RegistryValueKind.String);
            Log.write("inicialização com o Windows restaurada: " + value);
        }

        public static string runTarget(string command)
        {
            if (string.IsNullOrWhiteSpace(command)) return null;
            var m = Regex.Match(command, "^\\s*\"([^\"]+)\"|^\\s*(\\S+)");
            if (!m.Success) return null;
            return m.Groups[1].Success ? m.Groups[1].Value : m.Groups[2].Value;
        }

        public static bool runsFrom(string dir)
        {
            var target = runTarget(runValue());
            return target != null && Dirs.same(target, Path.Combine(dir, Names.coreExe));
        }

        public static bool removeRunIfOurs(string dir)
        {
            var value = runValue();
            var target = runTarget(value);
            if (target == null || !Dirs.isInside(target, dir))
            {
                if (value != null) Log.write("inicialização com o Windows aponta para outro lugar e fica: " + value);
                return false;
            }
            using (var key = Registry.CurrentUser.OpenSubKey(runKey, true)) key?.DeleteValue(Names.registryName, false);
            Log.write("inicialização com o Windows removida: " + value);
            return true;
        }

        public static string registeredLocation()
        {
            using (var key = Registry.CurrentUser.OpenSubKey(uninstallKey, false)) return key?.GetValue("InstallLocation") as string;
        }

        public static string[] registeredItems()
        {
            using (var key = Registry.CurrentUser.OpenSubKey(uninstallKey, false)) return key?.GetValue("LanceItems") as string[];
        }

        public static string registeredVersion()
        {
            using (var key = Registry.CurrentUser.OpenSubKey(uninstallKey, false)) return key?.GetValue("DisplayVersion") as string;
        }

        public static void writeUninstall(string dir, string version, long bytes, IEnumerable<string> items)
        {
            var uninstaller = Path.Combine(dir, Names.uninstallerExe);
            using (var key = Registry.CurrentUser.CreateSubKey(uninstallKey, true))
            {
                key.SetValue("DisplayName", Names.displayName, RegistryValueKind.String);
                key.SetValue("DisplayVersion", version, RegistryValueKind.String);
                key.SetValue("Publisher", "Lance", RegistryValueKind.String);
                key.SetValue("DisplayIcon", Path.Combine(dir, Names.uiExe) + ",0", RegistryValueKind.String);
                key.SetValue("InstallLocation", dir, RegistryValueKind.String);
                key.SetValue("InstallDate", DateTime.Now.ToString("yyyyMMdd"), RegistryValueKind.String);
                key.SetValue("EstimatedSize", (int)Math.Min(int.MaxValue, (bytes + 1023) / 1024), RegistryValueKind.DWord);
                key.SetValue("NoModify", 1, RegistryValueKind.DWord);
                key.SetValue("NoRepair", 1, RegistryValueKind.DWord);
                key.SetValue("UninstallString", "\"" + uninstaller + "\" /uninstall", RegistryValueKind.String);
                key.SetValue("QuietUninstallString", "\"" + uninstaller + "\" /uninstall /S", RegistryValueKind.String);
                key.SetValue("LanceItems", items.ToArray(), RegistryValueKind.MultiString);
            }
            Log.write("registrado em HKCU\\" + uninstallKey + " (versão " + version + ", " + bytes / 1024 + " KB)");
        }

        public static RegistryValues uninstallValues()
        {
            using (var key = Registry.CurrentUser.OpenSubKey(uninstallKey, false)) return key == null ? null : RegistryValues.read(key);
        }

        public static void restoreUninstall(RegistryValues values)
        {
            Registry.CurrentUser.DeleteSubKeyTree(uninstallKey, false);
            if (values == null)
            {
                Log.write("registro de desinstalação removido (desfazendo): HKCU\\" + uninstallKey);
                return;
            }
            using (var key = Registry.CurrentUser.CreateSubKey(uninstallKey, true)) values.write(key);
            Log.write("registro de desinstalação anterior restaurado: HKCU\\" + uninstallKey);
        }

        public static void removeUninstall(string dir)
        {
            var location = registeredLocation();
            if (location != null && !Dirs.same(location, dir))
            {
                Log.write("registro de desinstalação aponta para " + location + " e fica");
                return;
            }
            Registry.CurrentUser.DeleteSubKeyTree(uninstallKey, false);
            Log.write("registro de desinstalação removido: HKCU\\" + uninstallKey);
        }
    }

    public sealed class RegistryValues
    {
        readonly List<string> names = new List<string>();
        readonly List<object> values = new List<object>();
        readonly List<RegistryValueKind> kinds = new List<RegistryValueKind>();

        public static RegistryValues read(RegistryKey key)
        {
            var r = new RegistryValues();
            foreach (var name in key.GetValueNames().OrderBy(n => n, StringComparer.OrdinalIgnoreCase))
            {
                r.names.Add(name);
                r.values.Add(key.GetValue(name, null, RegistryValueOptions.DoNotExpandEnvironmentNames));
                r.kinds.Add(key.GetValueKind(name));
            }
            return r;
        }

        public void write(RegistryKey key)
        {
            for (var i = 0; i < names.Count; i++) key.SetValue(names[i], values[i], kinds[i]);
        }

        public static bool same(RegistryValues a, RegistryValues b)
        {
            if (a == null || b == null) return a == b;
            return a.names.Count == b.names.Count && Enumerable.Range(0, a.names.Count).All(i => string.Equals(a.names[i], b.names[i], StringComparison.OrdinalIgnoreCase) && a.kinds[i] == b.kinds[i] && text(a.values[i]) == text(b.values[i]));
        }

        static string text(object value)
        {
            if (value is string[] list) return string.Join("\0", list);
            if (value is byte[] bytes) return Convert.ToBase64String(bytes);
            return Convert.ToString(value, System.Globalization.CultureInfo.InvariantCulture);
        }
    }

    public static class ShellLinks
    {
        public static string startMenuLink => Path.Combine(Names.startMenuDir, Names.shortcutFile);
        public static string desktopLink => Path.Combine(Names.desktopDir, Names.shortcutFile);

        [ComImport, Guid("00021401-0000-0000-C000-000000000046")]
        class ShellLinkCom
        {
        }

        [ComImport, Guid("000214F9-0000-0000-C000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        interface IShellLinkW
        {
            void getPath(IntPtr file, int size, IntPtr data, uint flags);
            void getIDList(out IntPtr pidl);
            void setIDList(IntPtr pidl);
            void getDescription(IntPtr name, int size);
            void setDescription([MarshalAs(UnmanagedType.LPWStr)] string name);
            void getWorkingDirectory(IntPtr dir, int size);
            void setWorkingDirectory([MarshalAs(UnmanagedType.LPWStr)] string dir);
            void getArguments(IntPtr args, int size);
            void setArguments([MarshalAs(UnmanagedType.LPWStr)] string args);
            void getHotkey(out short hotkey);
            void setHotkey(short hotkey);
            void getShowCmd(out int showCmd);
            void setShowCmd(int showCmd);
            void getIconLocation(IntPtr path, int size, out int index);
            void setIconLocation([MarshalAs(UnmanagedType.LPWStr)] string path, int index);
            void setRelativePath([MarshalAs(UnmanagedType.LPWStr)] string path, uint reserved);
            void resolve(IntPtr hwnd, uint flags);
            void setPath([MarshalAs(UnmanagedType.LPWStr)] string file);
        }

        [DllImport("shell32.dll", CharSet = CharSet.Unicode, EntryPoint = "SHParseDisplayName")]
        static extern int parseDisplayName(string name, IntPtr bindContext, out IntPtr pidl, uint attributesIn, out uint attributesOut);

        [DllImport("ole32.dll", EntryPoint = "CoTaskMemFree")]
        static extern void coTaskMemFree(IntPtr memory);

        public static void create(string link, string dir)
        {
            Directory.CreateDirectory(Path.GetDirectoryName(link));
            var target = Path.Combine(dir, Names.uiExe);
            var hr = parseDisplayName(target, IntPtr.Zero, out var pidl, 0, out _);
            if (hr != 0) Marshal.ThrowExceptionForHR(hr);
            var shortcut = (IShellLinkW)new ShellLinkCom();
            try
            {
                shortcut.setIDList(pidl);
                shortcut.setWorkingDirectory(dir);
                shortcut.setDescription(T.t("setup.shortcut.description"));
                ((System.Runtime.InteropServices.ComTypes.IPersistFile)shortcut).Save(link, true);
            }
            finally
            {
                coTaskMemFree(pidl);
                Marshal.FinalReleaseComObject(shortcut);
            }
            Log.write("atalho criado: " + link);
        }

        public static string targetOf(string link)
        {
            if (!File.Exists(link)) return null;
            string result = null;
            try
            {
                withShell(shell =>
                {
                    dynamic shortcut = shell.CreateShortcut(link);
                    try { result = (string)shortcut.TargetPath; }
                    finally { Marshal.FinalReleaseComObject(shortcut); }
                });
            }
            catch (Exception ex)
            {
                Log.write("não consegui ler o atalho " + link + ": " + ex.Message);
            }
            return result;
        }

        public static bool pointsInto(string link, string dir)
        {
            if (!File.Exists(link)) return false;
            var target = targetOf(link);
            return target == null || Dirs.isInside(target, dir);
        }

        public static void removeIfOurs(string link, string dir)
        {
            if (!File.Exists(link)) return;
            var target = targetOf(link);
            if (target != null && !Dirs.isInside(target, dir))
            {
                Log.write("atalho aponta para outro lugar e fica: " + link + " -> " + target);
                return;
            }
            File.Delete(link);
            Log.write("atalho removido: " + link);
        }

        static void withShell(Action<dynamic> action)
        {
            var type = Type.GetTypeFromProgID("WScript.Shell", true);
            dynamic shell = Activator.CreateInstance(type);
            try { action(shell); }
            finally { Marshal.FinalReleaseComObject(shell); }
        }
    }

    public static class DotnetRuntime
    {
        public static bool desktop10Installed()
        {
            if (TestMode.noRuntime) return false;
            var found = folders().Any() || registry();
            Log.write(".NET Desktop Runtime 10 x64: " + (found ? "encontrado" : "não encontrado"));
            return found;
        }

        static IEnumerable<string> folders()
        {
            foreach (var root in new[] { Environment.GetEnvironmentVariable("ProgramW6432"), Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles) }.Where(r => !string.IsNullOrEmpty(r)).Distinct(StringComparer.OrdinalIgnoreCase))
            {
                var dir = Path.Combine(root, "dotnet", "shared", "Microsoft.WindowsDesktop.App");
                if (!Directory.Exists(dir)) continue;
                foreach (var d in Directory.GetDirectories(dir, "10.*"))
                {
                    if (Directory.EnumerateFiles(d, "*.dll").Any()) yield return d;
                }
            }
        }

        static bool registry()
        {
            foreach (var view in new[] { RegistryView.Registry32, RegistryView.Registry64 })
            {
                try
                {
                    using (var hklm = RegistryKey.OpenBaseKey(RegistryHive.LocalMachine, view))
                    using (var key = hklm.OpenSubKey(@"SOFTWARE\dotnet\Setup\InstalledVersions\x64\sharedfx\Microsoft.WindowsDesktop.App", false))
                    {
                        if (key != null && key.GetValueNames().Any(n => n.StartsWith("10.", StringComparison.Ordinal))) return true;
                    }
                }
                catch (Exception)
                {
                }
            }
            return false;
        }

        public static void openDownloadPage()
        {
            try { Process.Start(new ProcessStartInfo(Names.downloadUrl) { UseShellExecute = true }); }
            catch (Exception ex) { Log.error("abrindo a página do .NET", ex); }
        }
    }

    public sealed class DataPaths
    {
        public string roaming;
        public string local;
        public string uiData;
        public string videos;
        public string bufferDir;
        public string clipsDir;
        public string recordingsDir;
        public bool recordingsConfigured;
        public string language;
        public int configVersion;
        public string exportsDir => Dirs.legacy(clipsDir, "Exportados", "Exports");
        public IEnumerable<string> exportsDirs => new[] { Path.Combine(clipsDir, "Exportados"), Path.Combine(clipsDir, "Exports") };
        public IEnumerable<string> recordingsDirs => recordingsConfigured ? new[] { recordingsDir } : new[] { Path.Combine(videos, "Lance", "Gravacoes"), Path.Combine(videos, "Lance", "Recordings") };

        public static DataPaths resolve()
        {
            var home = TestMode.home;
            var d = new DataPaths
            {
                roaming = home != null ? Path.Combine(home, "Roaming") : Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "Lance"),
                local = home != null ? Path.Combine(home, "Local") : Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Lance"),
                uiData = TestMode.data ?? Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Lance"),
                videos = home != null ? Path.Combine(home, "Videos") : Environment.GetFolderPath(Environment.SpecialFolder.MyVideos)
            };
            var config = readConfig(Path.Combine(d.roaming, "config.json"));
            d.bufferDir = text(config, "buffer", "directory");
            d.clipsDir = text(config, "output", "clipsDirectory") ?? Path.Combine(d.videos, "Lance");
            d.recordingsDir = text(config, "output", "recordingsDirectory");
            d.recordingsConfigured = d.recordingsDir != null;
            if (d.recordingsDir == null) d.recordingsDir = Dirs.legacy(Path.Combine(d.videos, "Lance"), "Gravacoes", "Recordings");
            d.language = text(config, "general", "language");
            d.configVersion = config != null && config.TryGetValue("version", out var v) && v is int n ? n : 1;
            return d;
        }

        static Dictionary<string, object> readConfig(string path)
        {
            if (!File.Exists(path)) return null;
            try { return new System.Web.Script.Serialization.JavaScriptSerializer().DeserializeObject(File.ReadAllText(path)) as Dictionary<string, object>; }
            catch (Exception ex)
            {
                Log.write("não consegui ler " + path + ": " + ex.Message);
                return null;
            }
        }

        static string text(Dictionary<string, object> config, string section, string name)
        {
            if (config == null || !config.TryGetValue(section, out var s) || !(s is Dictionary<string, object> map) || !map.TryGetValue(name, out var v)) return null;
            var value = v as string;
            return string.IsNullOrWhiteSpace(value) ? null : value;
        }
    }

    public static class FolderPicker
    {
        [ComImport, Guid("DC1C5A9C-E88A-4dde-A5A1-60F82A20AEF7")]
        class FileOpenDialogCom
        {
        }

        [ComImport, Guid("42f85136-db7e-439c-85f1-e4075d135fc8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        interface IFileDialog
        {
            [PreserveSig] int show(IntPtr parent);
            void setFileTypes(uint count, IntPtr specs);
            void setFileTypeIndex(uint index);
            void getFileTypeIndex(out uint index);
            void advise(IntPtr sink, out uint cookie);
            void unadvise(uint cookie);
            void setOptions(uint options);
            void getOptions(out uint options);
            void setDefaultFolder(IShellItem item);
            void setFolder(IShellItem item);
            void getFolder(out IShellItem item);
            void getCurrentSelection(out IShellItem item);
            void setFileName([MarshalAs(UnmanagedType.LPWStr)] string name);
            void getFileName([MarshalAs(UnmanagedType.LPWStr)] out string name);
            void setTitle([MarshalAs(UnmanagedType.LPWStr)] string title);
            void setOkButtonLabel([MarshalAs(UnmanagedType.LPWStr)] string text);
            void setFileNameLabel([MarshalAs(UnmanagedType.LPWStr)] string text);
            void getResult(out IShellItem item);
        }

        [ComImport, Guid("43826D1E-E718-42EE-BC55-A1E261C37BFE"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        interface IShellItem
        {
            void bindToHandler(IntPtr bc, ref Guid bhid, ref Guid riid, out IntPtr ppv);
            void getParent(out IShellItem parent);
            void getDisplayName(uint sigdn, [MarshalAs(UnmanagedType.LPWStr)] out string name);
            void getAttributes(uint mask, out uint attributes);
            void compare(IShellItem other, uint hint, out int order);
        }

        [DllImport("shell32.dll", CharSet = CharSet.Unicode, PreserveSig = false, EntryPoint = "SHCreateItemFromParsingName")]
        static extern void createItemFromParsingName(string path, IntPtr bc, [MarshalAs(UnmanagedType.LPStruct)] Guid riid, out IShellItem item);

        public static string pick(IntPtr owner, string title, string start)
        {
            var dialog = (IFileDialog)new FileOpenDialogCom();
            try
            {
                dialog.setOptions(0x20 | 0x40 | 0x800);
                dialog.setTitle(title);
                var folder = start;
                while (!string.IsNullOrEmpty(folder) && !Directory.Exists(folder)) folder = Path.GetDirectoryName(folder);
                if (!string.IsNullOrEmpty(folder))
                {
                    try
                    {
                        createItemFromParsingName(folder, IntPtr.Zero, typeof(IShellItem).GUID, out var item);
                        dialog.setFolder(item);
                    }
                    catch (Exception)
                    {
                    }
                }
                if (dialog.show(owner) != 0) return null;
                dialog.getResult(out var result);
                result.getDisplayName(0x80058000, out var path);
                return path;
            }
            finally
            {
                Marshal.FinalReleaseComObject(dialog);
            }
        }
    }
}
