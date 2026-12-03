using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.IO.Pipes;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

namespace LanceSetup
{
    public sealed class LanceProcess : IDisposable
    {
        public int pid;
        public IntPtr handle;
        public string path;
        public bool isCore;

        public void Dispose()
        {
            if (handle != IntPtr.Zero) LanceProcesses.closeHandle(handle);
            handle = IntPtr.Zero;
        }
    }

    public static class LanceProcesses
    {
        const uint queryLimitedInformation = 0x1000;
        const uint synchronize = 0x100000;
        const uint terminate = 0x0001;
        const uint waitObject0 = 0;
        const uint wmClose = 0x0010;
        const uint gwOwner = 4;

        delegate bool windowCallback(IntPtr hwnd, IntPtr param);

        [DllImport("kernel32.dll", SetLastError = true, EntryPoint = "OpenProcess")]
        static extern IntPtr openProcess(uint access, bool inherit, int pid);

        [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode, EntryPoint = "QueryFullProcessImageNameW")]
        static extern bool queryFullProcessImageName(IntPtr process, uint flags, StringBuilder name, ref uint size);

        [DllImport("kernel32.dll", EntryPoint = "CloseHandle")]
        internal static extern bool closeHandle(IntPtr handle);

        [DllImport("kernel32.dll", EntryPoint = "WaitForSingleObject")]
        static extern uint waitForSingleObject(IntPtr handle, uint milliseconds);

        [DllImport("kernel32.dll", SetLastError = true, EntryPoint = "TerminateProcess")]
        static extern bool terminateProcess(IntPtr process, uint exitCode);

        [DllImport("kernel32.dll", SetLastError = true, EntryPoint = "GetNamedPipeServerProcessId")]
        static extern bool getNamedPipeServerProcessId(SafeHandle pipe, out uint pid);

        [DllImport("user32.dll", EntryPoint = "EnumWindows")]
        static extern bool enumWindows(windowCallback callback, IntPtr param);

        [DllImport("user32.dll", EntryPoint = "GetWindowThreadProcessId")]
        static extern uint getWindowThreadProcessId(IntPtr hwnd, out int pid);

        [DllImport("user32.dll", EntryPoint = "IsWindowVisible")]
        static extern bool isWindowVisible(IntPtr hwnd);

        [DllImport("user32.dll", EntryPoint = "GetWindow")]
        static extern IntPtr getWindow(IntPtr hwnd, uint command);

        [DllImport("user32.dll", EntryPoint = "PostMessageW")]
        static extern bool postMessage(IntPtr hwnd, uint message, IntPtr wParam, IntPtr lParam);

        static string pathOf(IntPtr handle)
        {
            var sb = new StringBuilder(32768);
            var size = (uint)sb.Capacity;
            return queryFullProcessImageName(handle, 0, sb, ref size) ? sb.ToString(0, (int)size) : null;
        }

        public static string imagePath(int pid)
        {
            var h = openProcess(queryLimitedInformation, false, pid);
            if (h == IntPtr.Zero) return null;
            try { return pathOf(h); }
            finally { closeHandle(h); }
        }

        static List<int> pidsOf(string name)
        {
            var pids = new List<int>();
            foreach (var p in Process.GetProcessesByName(name))
            {
                using (p) pids.Add(p.Id);
            }
            return pids;
        }

        static bool inside(string path, string folder) => path != null && string.Equals(Path.GetDirectoryName(Path.GetFullPath(path)), folder, StringComparison.OrdinalIgnoreCase);

        public static List<LanceProcess> inFolder(string dir)
        {
            var list = new List<LanceProcess>();
            var folder = Dirs.full(dir);
            foreach (var name in new[] { "lance-core", "Lance" })
            {
                foreach (var pid in pidsOf(name))
                {
                    if (!inside(imagePath(pid), folder)) continue;
                    var h = openProcess(synchronize | queryLimitedInformation, false, pid);
                    if (h == IntPtr.Zero) continue;
                    var path = pathOf(h);
                    if (inside(path, folder)) list.Add(new LanceProcess { pid = pid, handle = h, path = path, isCore = name == "lance-core" });
                    else closeHandle(h);
                }
            }
            return list;
        }

        public static bool anyRunning(string dir)
        {
            if (string.IsNullOrEmpty(dir) || !Directory.Exists(dir)) return false;
            var list = inFolder(dir);
            foreach (var p in list) p.Dispose();
            return list.Count > 0;
        }

        public static bool closeAll(string dir, Action<string> status)
        {
            for (var round = 0; round < 3; round++)
            {
                var list = inFolder(dir);
                if (list.Count == 0) return true;
                try
                {
                    var cores = list.Where(p => p.isCore).ToList();
                    if (cores.Count > 0)
                    {
                        status("Fechando o Lance (se ele estiver salvando um clipe, espera terminar)...");
                        var asked = sendShutdown(new HashSet<int>(cores.Select(c => c.pid)));
                        Log.write("pedido de encerramento pelo pipe " + Names.pipeName + ": " + (asked ? "enviado" : "falhou"));
                        var deadline = DateTime.UtcNow.AddSeconds(asked ? 15 : 2);
                        foreach (var c in cores) waitUntil(c, deadline);
                        foreach (var c in cores.Where(c => !hasExited(c))) kill(c, dir);
                    }
                    var uis = list.Where(p => !p.isCore).ToList();
                    if (uis.Count > 0)
                    {
                        status("Fechando a janela do Lance...");
                        foreach (var u in uis.Where(u => !hasExited(u))) Log.write("fechando a janela do Lance (pid " + u.pid + "): " + (closeWindows(u.pid) ? "pedido enviado" : "sem janela visível"));
                        var deadline = DateTime.UtcNow.AddSeconds(5);
                        foreach (var u in uis) waitUntil(u, deadline);
                        foreach (var u in uis.Where(u => !hasExited(u))) kill(u, dir);
                    }
                }
                finally
                {
                    foreach (var p in list) p.Dispose();
                }
                Thread.Sleep(300);
            }
            var left = inFolder(dir);
            foreach (var p in left) p.Dispose();
            return left.Count == 0;
        }

        public static string elsewhere(string dir, bool cores, bool uis)
        {
            var names = new List<string>();
            if (cores) names.Add("lance-core");
            if (uis) names.Add("Lance");
            foreach (var name in names)
            {
                foreach (var pid in pidsOf(name))
                {
                    var path = imagePath(pid);
                    if (path == null || string.IsNullOrEmpty(dir) || !Dirs.isInside(path, dir)) return path ?? name + ".exe (pid " + pid + ")";
                }
            }
            return null;
        }

        static bool closeWindows(int pid)
        {
            var posted = 0;
            windowCallback callback = (hwnd, param) =>
            {
                getWindowThreadProcessId(hwnd, out var owner);
                if (owner == pid && isWindowVisible(hwnd) && getWindow(hwnd, gwOwner) == IntPtr.Zero && postMessage(hwnd, wmClose, IntPtr.Zero, IntPtr.Zero)) posted++;
                return true;
            };
            enumWindows(callback, IntPtr.Zero);
            GC.KeepAlive(callback);
            return posted > 0;
        }

        static bool hasExited(LanceProcess p) => waitForSingleObject(p.handle, 0) == waitObject0;

        static void waitUntil(LanceProcess p, DateTime deadline)
        {
            var ms = (uint)Math.Max(0, (deadline - DateTime.UtcNow).TotalMilliseconds);
            waitForSingleObject(p.handle, ms);
        }

        static void kill(LanceProcess p, string dir)
        {
            var h = openProcess(terminate | synchronize | queryLimitedInformation, false, p.pid);
            if (h == IntPtr.Zero)
            {
                Log.write("não consegui abrir o pid " + p.pid + " para encerrar (erro " + Marshal.GetLastWin32Error() + ")");
                return;
            }
            try
            {
                var path = pathOf(h);
                if (path == null || !Dirs.isInside(path, dir))
                {
                    Log.write("não encerrado à força (fora da pasta): pid " + p.pid + " " + path);
                    return;
                }
                if (!terminateProcess(h, 1))
                {
                    Log.write("falha ao encerrar pid " + p.pid + ": erro " + Marshal.GetLastWin32Error());
                    return;
                }
                waitForSingleObject(h, 5000);
                Log.write("encerrado à força: pid " + p.pid + " " + path);
            }
            finally
            {
                closeHandle(h);
            }
        }

        static bool sendShutdown(HashSet<int> pids)
        {
            try
            {
                using (var pipe = new NamedPipeClientStream(".", Names.pipeName, PipeDirection.InOut, PipeOptions.None))
                {
                    pipe.Connect(3000);
                    if (!getNamedPipeServerProcessId(pipe.SafePipeHandle, out var server) || !pids.Contains((int)server))
                    {
                        Log.write("o pipe " + Names.pipeName + " é de outro processo (pid " + server + "), não é do Lance desta pasta");
                        return false;
                    }
                    var bytes = Encoding.UTF8.GetBytes("{\"id\":1,\"method\":\"shutdown\"}\n");
                    pipe.Write(bytes, 0, bytes.Length);
                    pipe.Flush();
                    var reader = new StreamReader(pipe, Encoding.UTF8);
                    var line = System.Threading.Tasks.Task.Run(() => reader.ReadLine());
                    if (line.Wait(3000)) Log.write("resposta do core: " + line.Result);
                    return true;
                }
            }
            catch (Exception ex)
            {
                Log.write("pipe " + Names.pipeName + ": " + ex.Message);
                return false;
            }
        }
    }
}
