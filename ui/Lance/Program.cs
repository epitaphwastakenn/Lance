using System.Globalization;
using System.IO;
using System.Runtime.InteropServices;
using Lance.Models;
using Lance.Services;

namespace Lance;

public static class Program
{
    const string mutexName = @"Local\LanceUi";
    const string showEventName = @"Local\LanceUiShow";

    [STAThread]
    public static int Main(string[] args)
    {
        CultureInfo.DefaultThreadCurrentCulture = Format.ptBr;
        CultureInfo.DefaultThreadCurrentUICulture = Format.ptBr;
        if (args.Length > 0 && args[0] == "--export")
        {
            attachConsole();
            return ExportCli.run(args.Skip(1).ToArray());
        }
        string? renderDir = null;
        string? renderClip = null;
        string? clipsDir = null;
        string? realDir = null;
        string? voiceSamples = null;
        string? selfTestDir = null;
        double autoExit = 0;
        var mock = false;
        var noActivate = false;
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
        if (realDir is not null)
        {
            attachConsole();
            Log.echo = true;
            mock = false;
            if (Ipc.pipeName == Ipc.defaultPipeName || string.IsNullOrEmpty(Environment.GetEnvironmentVariable("LANCE_HOME")))
            {
                Console.Error.WriteLine("--render-real só roda contra um core de teste: defina LANCE_PIPE e LANCE_HOME.");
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
                Console.Error.WriteLine("--self-test precisa de LANCE_DATA e LANCE_HOME de teste.");
                return 2;
            }
        }
        Mutex? mutex = null;
        EventWaitHandle? showEvent = null;
        if (renderDir is null && realDir is null && selfTestDir is null)
        {
            mutex = new Mutex(true, mutexName, out var created);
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
        }
        Log.write($"Lance iniciado (mock={mock}, render={renderDir is not null}, autoteste={realDir is not null}, pipe={Ipc.pipeName})");
        var app = new App { options = new StartOptions { mock = mock, renderDir = renderDir, renderClip = renderClip, clipsDir = clipsDir, autoExitSeconds = autoExit, realDir = realDir, voiceSamples = voiceSamples, selfTestDir = selfTestDir, noActivate = noActivate } };
        app.InitializeComponent();
        if (showEvent is not null)
        {
            ThreadPool.RegisterWaitForSingleObject(showEvent, (_, _) => app.Dispatcher.BeginInvoke(app.activateMain), null, Timeout.Infinite, false);
        }
        var code = app.Run();
        GC.KeepAlive(mutex);
        showEvent?.Dispose();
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
            Console.Error.WriteLine("uso: Lance.exe --export <clipe> <share|hq|discord|original> <saída> [--overwrite]");
            return 2;
        }
        var input = Path.GetFullPath(args[0]);
        var preset = Exporter.parse(args[1]);
        var output = Path.GetFullPath(args[2]);
        if (Exporter.samePath(input, output))
        {
            Console.Error.WriteLine("a saída não pode ser o próprio clipe: " + output);
            return 2;
        }
        if (File.Exists(output) && !overwrite)
        {
            Console.Error.WriteLine("saída já existe: " + output + " (use --overwrite para substituir)");
            return 2;
        }
        if (preset is null)
        {
            Console.Error.WriteLine("predefinição desconhecida: " + args[1]);
            return 2;
        }
        if (!File.Exists(input))
        {
            Console.Error.WriteLine("clipe não encontrado: " + input);
            return 2;
        }
        Log.echo = false;
        try
        {
            var media = MediaProbe.probe(input).GetAwaiter().GetResult();
            var meta = Sidecar.read(input);
            var request = Exporter.fromClip(input, media, meta, preset.Value, output);
            Console.WriteLine($"exportando {Path.GetFileName(input)} -> {output}");
            Console.WriteLine($"predefinição {preset} trecho {Ffmpeg.num(request.inSeconds)}..{Ffmpeg.num(request.outSeconds)} s, faixas: " + string.Join(", ", request.tracks.Select(t => $"{t.index}:{t.volumeDb:0.0}dB{(t.muted ? " mudo" : "")}")));
            var last = -1;
            var progress = new SyncProgress(p =>
            {
                var pct = (int)(p * 100);
                if (pct / 10 == last / 10) return;
                last = pct;
                Console.WriteLine($"progresso {pct} %");
            });
            var result = Exporter.run(request, progress, CancellationToken.None).GetAwaiter().GetResult();
            if (!result.ok)
            {
                Console.Error.WriteLine("falhou: " + result.error);
                return 1;
            }
            Console.WriteLine($"ok {result.output} {result.size} bytes em {result.seconds:0.0} s (gpu={result.usedGpuDecode})");
            Console.WriteLine("ffmpeg " + result.commandLine);
            return 0;
        }
        catch (Exception ex)
        {
            Console.Error.WriteLine("erro: " + ex.Message);
            return 1;
        }
    }

    sealed class SyncProgress(Action<double> report) : IProgress<double>
    {
        public void Report(double value) => report(value);
    }
}
