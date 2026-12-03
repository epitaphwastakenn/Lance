using System.IO;
using System.Windows;
using System.Windows.Media;
using System.Windows.Threading;
using Lance.Core;
using Lance.Services;
using Lance.ViewModels;
using Wpf.Ui.Appearance;
using Wpf.Ui.Controls;

namespace Lance;

public sealed class StartOptions
{
    public bool mock { get; init; }
    public string? renderDir { get; init; }
    public string? renderClip { get; init; }
    public string? clipsDir { get; init; }
    public double autoExitSeconds { get; init; }
    public string? realDir { get; init; }
    public string? voiceSamples { get; init; }
    public string? selfTestDir { get; init; }
    public string? shellShotsDir { get; init; }
    public string? monitor { get; init; }
    public bool noActivate { get; init; }
    public string? lang { get; init; }
    public bool updatesOnly { get; init; }
}

public partial class App : Application
{
    public StartOptions options { get; set; } = new();
    public ShellViewModel? shell { get; private set; }
    public static readonly Color accent = Color.FromRgb(0xFF, 0xB2, 0x24);

    protected override void OnStartup(StartupEventArgs e)
    {
        base.OnStartup(e);
        DispatcherUnhandledException += onDispatcherError;
        AppDomain.CurrentDomain.UnhandledException += (_, ex) => Log.write("erro fatal: " + ex.ExceptionObject);
        TaskScheduler.UnobservedTaskException += (_, ex) =>
        {
            Log.write("tarefa: " + ex.Exception.GetBaseException().Message);
            ex.SetObserved();
        };
        Loc.apply(options.lang ?? UiSettings.current.language);
        var devMode = options.renderDir is not null || options.realDir is not null || options.selfTestDir is not null || options.shellShotsDir is not null;
        ApplicationThemeManager.Apply(ApplicationTheme.Dark, devMode ? WindowBackdropType.None : Backdrop.toWpfUi(Backdrop.effective(Backdrop.current)), false);
        ApplicationAccentColorManager.Apply(accent, ApplicationTheme.Dark, false, false);
        Resources["TextOnAccentFillColorPrimary"] = Color.FromRgb(0x1F, 0x15, 0x00);
        Resources["TextOnAccentFillColorPrimaryBrush"] = new SolidColorBrush(Color.FromRgb(0x1F, 0x15, 0x00));

        ICoreClient? core = null;
#if lanceDev
        if (options.mock || options.selfTestDir is not null || options.shellShotsDir is not null) core = new MockCore(options.clipsDir ?? Paths.ensure(Path.Combine(Paths.localData, "mock-clips")));
#endif
        core ??= new CoreClient();
#if lanceDev
        if (options.lang is not null && core is MockCore mockCore) mockCore.setLanguage(options.lang);
#endif
        shell = new ShellViewModel(core);
        var window = new MainWindow(shell, devMode);
        MainWindow = window;
#if lanceDev
        if (options.selfTestDir is not null)
        {
            _ = SelfTests.run(this, shell, window, options.selfTestDir);
            return;
        }
        if (options.shellShotsDir is not null)
        {
            _ = ShellShots.run(this, shell, window, options.shellShotsDir, options.monitor);
            return;
        }
        if (options.renderDir is not null && options.updatesOnly)
        {
            _ = RenderScreens.runUpdates(this, shell, window, options.renderDir);
            return;
        }
        if (options.renderDir is not null)
        {
            _ = RenderScreens.run(this, shell, window, options.renderDir, options.renderClip);
            return;
        }
        if (options.realDir is not null)
        {
            _ = RenderReal.run(this, shell, window, options.realDir, options.voiceSamples);
            return;
        }
#endif
        if (options.noActivate) window.ShowActivated = false;
        window.Show();
        _ = Task.Run(() =>
        {
            CoreLocator.find();
            _ = Ffmpeg.available;
            var removed = Exporter.cleanupParts([UiSettings.current.exportDirectory, Paths.exportsDirectory(null)], TimeSpan.FromMinutes(2));
            if (removed > 0) Log.write($"exportar: {removed} arquivo(s) parcial(is) apagado(s)");
        });
        shell.start();
        if (options.autoExitSeconds > 0)
        {
            var timer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(options.autoExitSeconds) };
            timer.Tick += (_, _) =>
            {
                timer.Stop();
                Log.write("saída automática após " + options.autoExitSeconds + " s");
                _ = window.requestExit();
            };
            timer.Start();
        }
    }

    void onDispatcherError(object sender, DispatcherUnhandledExceptionEventArgs e)
    {
        Log.write("erro na interface: " + e.Exception);
        if (options.renderDir is not null) return;
        e.Handled = true;
        if (options.realDir is not null || options.selfTestDir is not null) return;
        Toasts.error(Loc.f("shell.unexpected", e.Exception.GetBaseException().Message));
    }

    protected override void OnExit(ExitEventArgs e)
    {
        try { shell?.Dispose(); } catch (Exception) { }
        base.OnExit(e);
    }

    protected override void OnSessionEnding(SessionEndingCancelEventArgs e)
    {
        if (MainWindow is MainWindow w) w.quitting = true;
        base.OnSessionEnding(e);
    }

    public void activateMain()
    {
        if (MainWindow is not MainWindow w || w.quitting || w.closingForUpdate) return;
        if (w.WindowState == WindowState.Minimized) w.WindowState = WindowState.Normal;
        w.Show();
        w.Activate();
        w.Topmost = true;
        w.Topmost = false;
        w.Focus();
        w.restoreFromTray();
    }

    public void exitForUpdate()
    {
        Log.write("saída pedida por outro processo (atualização ou instalador)");
        if (MainWindow is MainWindow w) _ = w.closeForUpdate();
        else Shutdown();
    }
}
