using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using Lance.ViewModels;

namespace Lance.Views;

public partial class EditorPage : UserControl
{
    Window? host;

    public EditorPage()
    {
        InitializeComponent();
        Loaded += (_, _) =>
        {
            host = Window.GetWindow(this);
            if (host is not null) host.PreviewKeyDown += onKey;
        };
        Unloaded += (_, _) =>
        {
            if (host is not null) host.PreviewKeyDown -= onKey;
            host = null;
        };
    }

    EditorViewModel? vm => DataContext as EditorViewModel;

    void onKey(object sender, KeyEventArgs e)
    {
        var v = vm;
        if (v is null || !v.isLoaded || v.shellVm.dialog is not null) return;
        var focused = Keyboard.FocusedElement;
        if (focused is TextBox or PasswordBox or ComboBox) return;
        var shift = (Keyboard.Modifiers & ModifierKeys.Shift) != 0;
        switch (e.Key)
        {
            case Key.Space:
                run(v.playPauseCommand, null);
                break;
            case Key.I:
                run(v.setInCommand, null);
                break;
            case Key.O:
                run(v.setOutCommand, null);
                break;
            case Key.Left when focused is not RangeBase:
                if (shift) v.seek(Math.Max(0, v.position - 1));
                else run(v.stepCommand, "-1");
                break;
            case Key.Right when focused is not RangeBase:
                if (shift) v.seek(Math.Min(v.duration, v.position + 1));
                else run(v.stepCommand, "1");
                break;
            case Key.Home:
                v.seek(v.trimIn);
                break;
            case Key.End:
                v.seek(v.trimOut > v.trimIn ? v.trimOut : v.duration);
                break;
            default:
                return;
        }
        e.Handled = true;
    }

    static void run(ICommand c, object? p)
    {
        if (c.CanExecute(p)) c.Execute(p);
    }

    void onPreviewClick(object sender, MouseButtonEventArgs e)
    {
        Focus();
        if (vm is { } v) run(v.playPauseCommand, null);
    }

    void onResetVolume(object sender, MouseButtonEventArgs e)
    {
        if (sender is FrameworkElement { DataContext: EditorTrackVm t }) t.volumeDb = 0;
        e.Handled = true;
    }
}
