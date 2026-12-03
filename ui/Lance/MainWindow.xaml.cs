using System.ComponentModel;
using System.Windows;
using System.Windows.Media;
using Lance.Services;
using Lance.ViewModels;
using Wpf.Ui.Controls;

namespace Lance;

public partial class MainWindow : FluentWindow
{
    readonly ShellViewModel shell;

    public MainWindow(ShellViewModel shell, bool renderMode)
    {
        this.shell = shell;
        InitializeComponent();
        DataContext = shell;
        if (renderMode)
        {
            WindowBackdropType = WindowBackdropType.None;
            root.Background = (Brush)FindResource("micaFallbackBrush");
            ShowInTaskbar = false;
            ShowActivated = false;
            WindowStartupLocation = WindowStartupLocation.Manual;
            Left = -20000;
            Top = -20000;
        }
        else
        {
            restoreBounds();
        }
    }

    public FrameworkElement rootElement => root;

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

    bool closeReady;

    protected override async void OnClosing(CancelEventArgs e)
    {
        if (!closeReady && shell.needsCloseWork)
        {
            e.Cancel = true;
            closeReady = true;
            saveBounds();
            Hide();
            await shell.prepareClose();
            Close();
            return;
        }
        closeReady = true;
        saveBounds();
        shell.editor.unload();
        base.OnClosing(e);
    }

    bool boundsSaved;

    void saveBounds()
    {
        if (boundsSaved) return;
        boundsSaved = true;
        if (Left > -10000)
        {
            var r = WindowState == WindowState.Normal ? new Rect(Left, Top, Width, Height) : RestoreBounds;
            UiSettings.current.windowBounds = [r.Left, r.Top, r.Width, r.Height];
            UiSettings.current.maximized = WindowState == WindowState.Maximized;
            UiSettings.current.save();
        }
    }
}
