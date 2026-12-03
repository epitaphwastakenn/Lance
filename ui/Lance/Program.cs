using System.Globalization;
using System.IO;
using System.Runtime.InteropServices;
using Lance.Core;
using Lance.Models;
using Lance.Services;

namespace Lance;

public static class Program
{
    public static string uiMutexName => @"Local\LanceUi" + suffixFor(Ipc.pipeName);
    public static string showEventName => @"Local\LanceUiShow" + suffixFor(Ipc.pipeName);
    public static string exitEventName => @"Local\LanceUiExit" + suffixFor(Ipc.pipeName);

    public static string suffixFor(string? pipe)
    {
        var name = Ipc.resolvePipeName(pipe);
        return string.Equals(name, Ipc.defaultPipeName, StringComparison.OrdinalIgnoreCase) ? "" : "-" + CoreLocator.pipeTag(name);
    }

    [STAThread]
    public static int Main(string[] args)
    {
        if (args.Length > 0 && args[0] == "--export")
        {
            attachConsole();
            Loc.apply(UiSettings.current.language);
            return ExportCli.run(args.Skip(1).ToArray());
        }
        string? renderDir = null;
        string? renderClip = null;
        string? clipsDir = null;
        string? realDir = null;
        string? voiceSamples = null;
        string? selfTestDir = null;
        string? shellShotsDir = null;
        string? monitor = null;
        string? lang = null;
        double autoExit = 0;
        var mock = false;
        var noActivate = false;
        var updatesOnly = false;
        for (var i = 0; i < args.Length; i++)
        {
            switch (args[i])
            {
#if lanceDev
                case "--mock":
                    mock = true;
                    break;
                case "--render-screens" when i + 1 < args.Length:
                    renderDir = args[++i];
                    break;
                case "--render-updates" when i + 1 < args.Length:
                    renderDir = args[++i];
                    updatesOnly = true;
                    break;
                case "--render-real" when i + 1 < args.Length:
                    realDir = args[++i];
                    break;
                case "--self-test" when i + 1 < args.Length:
                    selfTestDir = args[++i];
                    break;
                case "--voice-samples" when i + 1 < args.Length:
                    voiceSamples = args[++i];
                    break;
                case "--clip" when i + 1 < args.Length:
                    renderClip = args[++i];
                    break;
                case "--clips" when i + 1 < args.Length:
                    clipsDir = args[++i];
                    break;
                case "--shell-shots" when i + 1 < args.Length:
                    shellShotsDir = args[++i];
                    break;
                case "--monitor" when i + 1 < args.Length:
                    monitor = args[++i];
                    break;
                case "--lang" when i + 1 < args.Length:
                    lang = args[++i];
                    break;
#endif
                case "--no-activate":
                    noActivate = true;
                    break;
                case "--exit-after" when i + 1 < args.Length:
                    double.TryParse(args[++i], NumberStyles.Float, CultureInfo.InvariantCulture, out autoExit);
                    break;
                case "--log" when i + 1 < args.Length:
                    Log.extraFile = args[++i];
                    break;
            }
        }
        if (renderDir is not null)
        {
            attachConsole();
            Log.echo = true;
            mock = true;
            if (string.IsNullOrEmpty(Environment.GetEnvironmentVariable("LANCE_DATA"))) Environment.SetEnvironmentVariable("LANCE_DATA", Path.Combine(Path.GetDirectoryName(Path.GetFullPath(renderDir)) ?? renderDir, "data"));
        }
#if lanceDev
        if (shellShotsDir is not null)
        {
            attachConsole();
            Log.echo = true;
            if (string.IsNullOrEmpty(Environment.GetEnvironmentVariable("LANCE_DATA")))
            {
                Console.Error.WriteLine("--shell-shots needs a test LANCE_DATA.");
                return 2;
            }
            if (!ShellShots.onPrivateDesktop) return ShellShots.relaunch(args);
            mock = true;
            renderDir = null;
        }
#endif
        if (realDir is not null)
        {
            attachConsole();
            Log.echo = true;
            mock = false;
            if (Ipc.pipeName == Ipc.defaultPipeName || string.IsNullOrEmpty(Environment.GetEnvironmentVariable("LANCE_HOME")))
            {
                Console.Error.WriteLine("--render-real only runs against a test core: set LANCE_PIPE and LANCE_HOME.");
                return 2;
            }
            if (string.IsNullOrEmpty(Environment.GetEnvironmentVariable("LANCE_DATA"))) Environment.SetEnvironmentVariable("LANCE_DATA", Path.Combine(Path.GetDirectoryName(Path.GetFullPath(realDir)) ?? realDir, "data"));
        }
        if (selfTestDir is not null)
        {
            attachConsole();
            Log.echo = true;
            if (string.IsNullOrEmpty(Environment.GetEnvironmentVariable("LANCE_DATA")) || string.IsNullOrEmpty(Environment.GetEnvironmentVariable("LANCE_HOME")))
            {
                Console.Error.WriteLine("--self-test needs a test LANCE_DATA and LANCE_HOME.");
                return 2;
            }
        }
        Mutex? mutex = null;
        EventWaitHandle? showEvent = null;
        EventWaitHandle? exitEvent = null;
        if (renderDir is null && realDir is null && selfTestDir is null && shellShotsDir is null)
        {
            mutex = new Mutex(true, uiMutexName, out var created);
            if (!created)
            {
                try
                {
                    allowSetForegroundWindow(-1);
                    using var ev = EventWaitHandle.OpenExisting(showEventName);
                    ev.Set();
                }
                catch (Exception)
                {
                }
                return 0;
            }
            showEvent = new EventWaitHandle(false, EventResetMode.AutoReset, showEventName);
            exitEvent = new EventWaitHandle(false, EventResetMode.AutoReset, exitEventName);
            exitEvent.Reset();
        }
        Log.write($"Lance iniciado (mock={mock}, render={renderDir is not null}, autoteste={realDir is not null}, pipe={Ipc.pipeName})");
        var app = new App { options = new StartOptions { mock = mock, renderDir = renderDir, renderClip = renderClip, clipsDir = clipsDir, autoExitSeconds = autoExit, realDir = realDir, voiceSamples = voiceSamples, selfTestDir = selfTestDir, shellShotsDir = shellShotsDir, monitor = monitor, noActivate = noActivate, lang = lang, updatesOnly = updatesOnly } };
        app.InitializeComponent();
        if (showEvent is not null)
        {
            ThreadPool.RegisterWaitForSingleObject(showEvent, (_, _) => app.Dispatcher.BeginInvoke(app.activateMain), null, Timeout.Infinite, false);
        }
        if (exitEvent is not null)
        {
            ThreadPool.RegisterWaitForSingleObject(exitEvent, (_, _) => app.Dispatcher.BeginInvoke(app.exitForUpdate), null, Timeout.Infinite, true);
        }
        var code = app.Run();
        GC.KeepAlive(mutex);
        showEvent?.Dispose();
        exitEvent?.Dispose();
        return code;
    }

    static void attachConsole()
    {
        try
        {
            if (!Console.IsOutputRedirected) attachConsoleNative(-1);
            Console.OutputEncoding = System.Text.Encoding.UTF8;
        }
        catch (Exception)
        {
        }
    }

    [DllImport("kernel32.dll", EntryPoint = "AttachConsole")]
    static extern bool attachConsoleNative(int processId);

    [DllImport("user32.dll", EntryPoint = "AllowSetForegroundWindow")]
    static extern bool allowSetForegroundWindow(int processId);
}

public static class ExportCli
{
    public static int run(string[] args)
    {
        var overwrite = args.Contains("--overwrite");
        args = args.Where(a => a != "--overwrite").ToArray();
        if (args.Length < 3)
        {
            Console.Error.WriteLine("usage: Lance.exe --export <clip> <share|hq|discord|original> <output> [--overwrite]");
            return 2;
        }
        var input = Path.GetFullPath(args[0]);
        var preset = Exporter.parse(args[1]);
        var output = Path.GetFullPath(args[2]);
        if (Exporter.samePath(input, output))
        {
            Console.Error.WriteLine("the output can't be the clip itself: " + output);
            return 2;
        }
        if (File.Exists(output) && !overwrite)
        {
            Console.Error.WriteLine("output already exists: " + output + " (use --overwrite to replace it)");
            return 2;
        }
        if (preset is null)
        {
            Console.Error.WriteLine("unknown preset: " + args[1]);
            return 2;
        }
        if (!File.Exists(input))
        {
            Console.Error.WriteLine("clip not found: " + input);
            return 2;
        }
        Log.echo = false;
        try
        {
            var media = MediaProbe.probe(input).GetAwaiter().GetResult();
            var meta = Sidecar.read(input);
            var request = Exporter.fromClip(input, media, meta, preset.Value, output);
            Console.WriteLine($"exporting {Path.GetFileName(input)} -> {output}");
            Console.WriteLine($"preset {preset} range {Ffmpeg.num(request.inSeconds)}..{Ffmpeg.num(request.outSeconds)} s, tracks: " + string.Join(", ", request.tracks.Select(t => $"{t.index}:{t.volumeDb:0.0}dB{(t.muted ? " muted" : "")}")));
            var last = -1;
            var progress = new SyncProgress(p =>
            {
                var pct = (int)(p * 100);
                if (pct / 10 == last / 10) return;
                last = pct;
                Console.WriteLine($"progress {pct}%");
            });
            var result = Exporter.run(request, progress, CancellationToken.None).GetAwaiter().GetResult();
            if (!result.ok)
            {
                Console.Error.WriteLine("failed: " + result.error);
                return 1;
            }
            Console.WriteLine($"ok {result.output} {result.size} bytes in {result.seconds:0.0} s (gpu={result.usedGpuDecode})");
            Console.WriteLine("ffmpeg " + result.commandLine);
            return 0;
        }
        catch (Exception ex)
        {
            Console.Error.WriteLine("error: " + ex.Message);
            return 1;
        }
    }

    sealed class SyncProgress(Action<double> report) : IProgress<double>
    {
        public void Report(double value) => report(value);
    }
}
