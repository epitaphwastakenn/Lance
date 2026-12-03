using System.ComponentModel;
using System.Windows;
using System.Windows.Media;
using System.Windows.Threading;
using Lance.Core;
using Lance.Services;
using Lance.ViewModels;
using Wpf.Ui.Controls;

namespace Lance;

public partial class MainWindow : FluentWindow
{
    readonly ShellViewModel shell;
    readonly bool renderMode;
    bool closeReady;
    bool closing;
    bool exiting;

    public MainWindow(ShellViewModel shell, bool renderMode)
    {
        this.shell = shell;
        this.renderMode = renderMode;
        InitializeComponent();
        Language = System.Windows.Markup.XmlLanguage.GetLanguage(Loc.culture.IetfLanguageTag);
        DataContext = shell;
        if (renderMode)
        {
            applyBackdrop(BackdropKind.None);
            ShowInTaskbar = false;
            ShowActivated = false;
            WindowStartupLocation = WindowStartupLocation.Manual;
            Left = -20000;
            Top = -20000;
        }
        else
        {
            applyBackdrop(Backdrop.current);
            Backdrop.changed += applyBackdrop;
            restoreBounds();
            ContentRendered += onContentRendered;
            shell.exitForUpdate = closeForUpdate;
        }
        shell.core.connectionChanged += onConnection;
    }

    public FrameworkElement rootElement => root;
    public BackdropKind appliedBackdrop { get; private set; }
    public bool quitting { get; set; }
    public bool closingForUpdate { get; set; }
    public bool hiddenToTray { get; private set; }
    public Action exitApp { get; set; } = () => Application.Current?.Shutdown();

    public void applyBackdrop(BackdropKind wanted)
    {
        var kind = Backdrop.effective(wanted);
        appliedBackdrop = kind;
        root.Background = kind == BackdropKind.None ? (Brush)FindResource("micaFallbackBrush") : Brushes.Transparent;
        contentPanel.Background = (Brush)FindResource(kind == BackdropKind.Acrylic ? "acrylicLayerBrush" : "layerBrush");
        WindowBackdropType = Backdrop.toWpfUi(kind);
    }

    void onContentRendered(object? sender, EventArgs e)
    {
        ContentRendered -= onContentRendered;
        var timer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(600) };
        timer.Tick += (_, _) =>
        {
            timer.Stop();
            shell.maybeShowWhatsNew();
        };
        timer.Start();
    }

    void onConnection(CoreConnection c)
    {
        if (hiddenToTray && c is CoreConnection.Stopped or CoreConnection.Unavailable) _ = exitHidden();
    }

    void restoreBounds()
    {
        var b = UiSettings.current.windowBounds;
        if (b is not { Length: 4 } || b[2] < MinWidth || b[3] < MinHeight) return;
        var visible = b[0] + 64 > SystemParameters.VirtualScreenLeft && b[1] + 32 > SystemParameters.VirtualScreenTop && b[0] < SystemParameters.VirtualScreenLeft + SystemParameters.VirtualScreenWidth - 64 && b[1] < SystemParameters.VirtualScreenTop + SystemParameters.VirtualScreenHeight - 64;
        if (!visible) return;
        WindowStartupLocation = WindowStartupLocation.Manual;
        Left = b[0];
        Top = b[1];
        Width = b[2];
        Height = b[3];
        if (UiSettings.current.maximized) WindowState = WindowState.Maximized;
    }

    protected override void OnClosing(CancelEventArgs e)
    {
        if (closeReady || quitting || closingForUpdate || renderMode)
        {
            closeReady = true;
            saveBounds();
            shell.editor.unload();
            Backdrop.changed -= applyBackdrop;
            base.OnClosing(e);
            return;
        }
        e.Cancel = true;
        if (closing || shell.closePrompt is not null) return;
        closing = true;
        Dispatcher.BeginInvoke(() => _ = closeAsync());
    }

    async Task closeAsync()
    {
        closing = true;
        try
        {
            var action = hiddenToTray ? CloseAction.ExitUi : CloseFlow.decide(UiSettings.current.closeAction, shell.connection, shell.status?.recording == true);
            if (action == CloseAction.Ask) action = await ask();
            if (action == CloseAction.Tray) await hideToTray();
            else if (action == CloseAction.Quit) await quitAll();
            else if (action == CloseAction.ExitUi) await requestExit();
        }
        catch (Exception ex)
        {
            Log.write("fechar: " + ex.Message);
        }
        finally
        {
            closing = false;
        }
    }

    async Task<CloseAction> ask()
    {
        if (WindowState == WindowState.Minimized) WindowState = WindowState.Normal;
        Activate();
        var vm = new CloseDialogVm(shell.status?.recording == true);
        return shell.resolveClose(vm, await shell.showClosePrompt(vm));
    }

    public async Task hideToTray()
    {
        saveBounds();
        hiddenToTray = true;
        Hide();
        await shell.prepareHide();
        if (hiddenToTray && shell.connection is CoreConnection.Stopped or CoreConnection.Unavailable) await exitHidden();
    }

    public void restoreFromTray()
    {
        hiddenToTray = false;
        shell.maybeShowWhatsNew();
    }

    async Task exitHidden()
    {
        if (exiting) return;
        exiting = true;
        try
        {
            await shell.prepareClose();
            closeReady = true;
            exitApp();
        }
        finally
        {
            exiting = false;
        }
    }

    public async Task requestExit()
    {
        saveBounds();
        Hide();
        if (shell.needsCloseWork) await shell.prepareClose();
        closeReady = true;
        Close();
    }

    async Task quitAll()
    {
        quitting = true;
        saveBounds();
        Hide();
        await shell.prepareClose();
        await shell.quitCore(TimeSpan.FromSeconds(15));
        closeReady = true;
        Close();
    }

    public async Task closeForUpdate()
    {
        closingForUpdate = true;
        if (exiting) return;
        exiting = true;
        try
        {
            saveBounds();
            Hide();
            await shell.prepareClose();
            closeReady = true;
            exitApp();
        }
        finally
        {
            exiting = false;
        }
    }

    void saveBounds()
    {
        if (double.IsNaN(Left) || Left <= -10000) return;
        var r = WindowState == WindowState.Normal ? new Rect(Left, Top, Width, Height) : RestoreBounds;
        if (r.IsEmpty) return;
        UiSettings.current.windowBounds = [r.Left, r.Top, r.Width, r.Height];
        UiSettings.current.maximized = WindowState == WindowState.Maximized;
        UiSettings.current.save();
    }
}
