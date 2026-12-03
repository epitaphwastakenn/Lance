using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.Encodings.Web;
using System.Text.Json;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using Lance.Services;
using Lance.ViewModels;
using static Lance.RenderScreens;

namespace Lance;

public static class ShellShots
{
    const string desktopName = "LanceShellShots";

    [StructLayout(LayoutKind.Sequential)]
    struct Rect32
    {
        public int left;
        public int top;
        public int right;
        public int bottom;
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct MonitorInfoEx
    {
        public int size;
        public Rect32 monitor;
        public Rect32 work;
        public uint flags;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)]
        public string device;
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct StartupInfo
    {
        public int size;
        public string? reserved;
        public string? desktop;
        public string? title;
        public int x;
        public int y;
        public int width;
        public int height;
        public int columns;
        public int rows;
        public int fill;
        public int flags;
        public short show;
        public short reserved2;
        public IntPtr reserved3;
        public IntPtr input;
        public IntPtr output;
        public IntPtr error;
    }

    [StructLayout(LayoutKind.Sequential)]
    struct ProcessInformation
    {
        public IntPtr process;
        public IntPtr thread;
        public int processId;
        public int threadId;
    }

    delegate bool monitorCallback(IntPtr monitor, IntPtr hdc, ref Rect32 rect, IntPtr data);

    [DllImport("user32.dll", EntryPoint = "EnumDisplayMonitors")]
    static extern bool enumDisplayMonitors(IntPtr hdc, IntPtr clip, monitorCallback callback, IntPtr data);

    [DllImport("user32.dll", CharSet = CharSet.Unicode, EntryPoint = "GetMonitorInfoW")]
    static extern bool getMonitorInfo(IntPtr monitor, ref MonitorInfoEx info);

    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true, EntryPoint = "CreateDesktopW")]
    static extern IntPtr createDesktop(string name, IntPtr device, IntPtr mode, int flags, uint access, IntPtr attributes);

    [DllImport("user32.dll", EntryPoint = "CloseDesktop")]
    static extern bool closeDesktop(IntPtr desktop);

    [DllImport("user32.dll", EntryPoint = "GetThreadDesktop")]
    static extern IntPtr getThreadDesktop(uint threadId);

    [DllImport("kernel32.dll", EntryPoint = "GetCurrentThreadId")]
    static extern uint getCurrentThreadId();

    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true, EntryPoint = "GetUserObjectInformationW")]
    static extern bool getUserObjectInformation(IntPtr handle, int index, char[] buffer, int length, out int needed);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true, EntryPoint = "CreateProcessW")]
    static extern bool createProcess(string? application, StringBuilder commandLine, IntPtr processAttributes, IntPtr threadAttributes, bool inherit, uint flags, IntPtr environment, string? directory, ref StartupInfo startup, out ProcessInformation info);

    [DllImport("kernel32.dll", EntryPoint = "WaitForSingleObject")]
    static extern uint waitForSingleObject(IntPtr handle, uint milliseconds);

    [DllImport("kernel32.dll", EntryPoint = "GetExitCodeProcess")]
    static extern bool getExitCodeProcess(IntPtr process, out uint code);

    [DllImport("kernel32.dll", EntryPoint = "TerminateProcess")]
    static extern bool terminateProcess(IntPtr process, uint code);

    [DllImport("kernel32.dll", EntryPoint = "CloseHandle")]
    static extern bool closeHandle(IntPtr handle);

    [DllImport("user32.dll", EntryPoint = "SetWindowPos")]
    static extern bool setWindowPos(IntPtr hwnd, IntPtr after, int x, int y, int cx, int cy, uint flags);

    [DllImport("user32.dll", EntryPoint = "GetWindowRect")]
    static extern bool getWindowRect(IntPtr hwnd, out Rect32 rect);

    static string currentDesktop()
    {
        var buffer = new char[256];
        return getUserObjectInformation(getThreadDesktop(getCurrentThreadId()), 2, buffer, buffer.Length * 2, out _) ? new string(buffer).TrimEnd('\0') : "";
    }

    public static bool onPrivateDesktop => string.Equals(currentDesktop(), desktopName, StringComparison.OrdinalIgnoreCase);

    public static int relaunch(string[] args)
    {
        var desktop = createDesktop(desktopName, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero);
        if (desktop == IntPtr.Zero)
        {
            Console.Error.WriteLine("--shell-shots: não consegui criar a área de trabalho oculta (erro " + Marshal.GetLastWin32Error() + ")");
            return 2;
        }
        try
        {
            var exe = Environment.ProcessPath!;
            var line = new StringBuilder("\"" + exe + "\"");
            foreach (var a in args) line.Append(' ').Append('"').Append(a.Replace("\"", "\\\"")).Append('"');
            var startup = new StartupInfo { size = Marshal.SizeOf<StartupInfo>(), desktop = @"WinSta0\" + desktopName };
            if (!createProcess(exe, line, IntPtr.Zero, IntPtr.Zero, false, 0, IntPtr.Zero, AppContext.BaseDirectory, ref startup, out var info))
            {
                Console.Error.WriteLine("--shell-shots: falha ao iniciar na área de trabalho oculta (erro " + Marshal.GetLastWin32Error() + ")");
                return 2;
            }
            try
            {
                if (waitForSingleObject(info.process, 180000) != 0)
                {
                    terminateProcess(info.process, 3);
                    Console.Error.WriteLine("--shell-shots: tempo esgotado");
                    return 3;
                }
                getExitCodeProcess(info.process, out var code);
                Console.WriteLine("--shell-shots: terminou com código " + code);
                return (int)code;
            }
            finally
            {
                closeHandle(info.thread);
                closeHandle(info.process);
            }
        }
        finally
        {
            closeDesktop(desktop);
        }
    }

    sealed class MonitorFound
    {
        public string device = "";
        public bool primary;
        public Rect32 monitor;
        public Rect32 work;
    }

    static MonitorFound? findMonitor(string? name)
    {
        MonitorFound? found = null;
        monitorCallback callback = (IntPtr m, IntPtr hdc, ref Rect32 rect, IntPtr data) =>
        {
            var info = new MonitorInfoEx { size = Marshal.SizeOf<MonitorInfoEx>() };
            if (getMonitorInfo(m, ref info) && string.Equals(info.device, name, StringComparison.OrdinalIgnoreCase)) found = new MonitorFound { device = info.device, primary = (info.flags & 1) != 0, monitor = info.monitor, work = info.work };
            return true;
        };
        enumDisplayMonitors(IntPtr.Zero, IntPtr.Zero, callback, IntPtr.Zero);
        GC.KeepAlive(callback);
        return found;
    }

    public static async Task run(App app, ShellViewModel shell, MainWindow window, string dir, string? monitorName)
    {
        var code = 1;
        var results = new List<object>();
        try
        {
            Directory.CreateDirectory(dir);
            if (!onPrivateDesktop)
            {
                Log.write("shell-shots: recusado fora da área de trabalho oculta");
                code = 2;
                return;
            }
            var mon = findMonitor(monitorName);
            if (mon is null || mon.primary)
            {
                Log.write($"shell-shots: monitor {monitorName} recusado ({(mon is null ? "não encontrado" : "é o principal")})");
                code = 2;
                return;
            }
            shell.start();
            await until(() => shell.config is not null && shell.status is not null, 10);
            var hwnd = new WindowInteropHelper(window).EnsureHandle();
            setWindowPos(hwnd, IntPtr.Zero, mon.work.left + 40, mon.work.top + 40, 0, 0, 0x0001 | 0x0004 | 0x0010);
            window.Width = 1280;
            window.Height = 760;
            window.Show();
            await settle(1500);
            var scale = VisualTreeHelper.GetDpi(window).DpiScaleX;
            Log.write($"shell-shots: {mon.device} em escala {scale:0.##}, área {mon.work.left},{mon.work.top}..{mon.work.right},{mon.work.bottom}");
            foreach (var (kind, name) in new[] { (BackdropKind.None, "solido"), (BackdropKind.Mica, "mica"), (BackdropKind.Acrylic, "acrilico") })
            {
                window.applyBackdrop(kind);
                await settle(900);
                await renderWindow(window, dir, $"40-janela-{name}", null);
            }
            window.applyBackdrop(BackdropKind.Mica);
            window.WindowState = WindowState.Maximized;
            await settle(1500);
            window.UpdateLayout();
            getWindowRect(hwnd, out var wr);
            var bar = window.titleBar;
            var parts = new[] { "PART_MinimizeButton", "PART_MaximizeButton", "PART_CloseButton" }.Select(n => bar.Template?.FindName(n, bar) as FrameworkElement).ToList();
            var ok = parts.All(p => p is not null);
            foreach (var p in parts.OfType<FrameworkElement>())
            {
                var tl = p.PointToScreen(new Point(0, 0));
                var br = p.PointToScreen(new Point(p.ActualWidth, p.ActualHeight));
                var inside = tl.Y >= mon.work.top - 0.5 && br.X <= mon.work.right + 0.5 && Math.Abs(tl.Y - mon.work.top) <= 1;
                ok &= inside && Math.Abs(br.Y - tl.Y - 48 * scale) <= 1;
                results.Add(new { button = p.Name, left = tl.X, top = tl.Y, right = br.X, bottom = br.Y, inside });
            }
            var close = parts.LastOrDefault();
            if (close is not null) ok &= Math.Abs(close.PointToScreen(new Point(close.ActualWidth, 0)).X - mon.work.right) <= 1;
            results.Add(new { maximized = window.WindowState == WindowState.Maximized, window = new { wr.left, wr.top, wr.right, wr.bottom }, work = new { mon.work.left, mon.work.top, mon.work.right, mon.work.bottom }, scale, ok });
            var visible = new Int32Rect(Math.Max(0, mon.work.left - wr.left), Math.Max(0, mon.work.top - wr.top), mon.work.right - mon.work.left, mon.work.bottom - mon.work.top);
            await renderWindow(window, dir, "42-maximizada", visible);
            await renderWindow(window, dir, "42-maximizada-barra", new Int32Rect(visible.X + visible.Width - (int)Math.Round(320 * scale), visible.Y, (int)Math.Round(320 * scale), (int)Math.Round(72 * scale)));
            code = ok ? 0 : 1;
        }
        catch (Exception ex)
        {
            Log.write("shell-shots falhou: " + ex);
            code = 1;
        }
        finally
        {
            try
            {
                var options = new JsonSerializerOptions { WriteIndented = true, Encoder = JavaScriptEncoder.UnsafeRelaxedJsonEscaping };
                File.WriteAllText(Path.Combine(dir, "shellshots.json"), JsonSerializer.Serialize(new { code, results }, options));
            }
            catch (Exception ex)
            {
                Log.write("shellshots.json: " + ex.Message);
            }
            app.Shutdown(code);
        }
    }

    static async Task renderWindow(MainWindow window, string dir, string name, Int32Rect? crop)
    {
        await settle(100);
        var scale = VisualTreeHelper.GetDpi(window).DpiScaleX;
        var w = (int)Math.Round(window.ActualWidth * scale);
        var h = (int)Math.Round(window.ActualHeight * scale);
        var bmp = new RenderTargetBitmap(w, h, 96 * scale, 96 * scale, PixelFormats.Pbgra32);
        var visual = new DrawingVisual();
        using (var dc = visual.RenderOpen())
        {
            dc.DrawRectangle((Brush)window.FindResource("micaFallbackBrush"), null, new Rect(0, 0, window.ActualWidth, window.ActualHeight));
            dc.DrawRectangle(new VisualBrush(window) { Stretch = Stretch.None, AlignmentX = AlignmentX.Left, AlignmentY = AlignmentY.Top }, null, new Rect(0, 0, window.ActualWidth, window.ActualHeight));
        }
        bmp.Render(visual);
        BitmapSource source = bmp;
        if (crop is { } c)
        {
            var x = Math.Clamp(c.X, 0, w - 1);
            var y = Math.Clamp(c.Y, 0, h - 1);
            source = new CroppedBitmap(bmp, new Int32Rect(x, y, Math.Min(c.Width, w - x), Math.Min(c.Height, h - y)));
        }
        save(source, Path.Combine(dir, name + ".png"));
    }

    static void save(BitmapSource source, string file)
    {
        var encoder = new PngBitmapEncoder();
        encoder.Frames.Add(BitmapFrame.Create(source));
        using var fs = File.Create(file);
        encoder.Save(fs);
        Log.write("shell-shots: " + file);
    }
}
