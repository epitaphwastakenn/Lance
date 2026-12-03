using System.Windows;
using System.Windows.Input;

namespace Lance.Views;

public static class DialogFocus
{
    public static void give(DependencyObject owner, IInputElement target, Action? then = null)
    {
        var w = Window.GetWindow(owner);
        if (w is { IsActive: false })
        {
            void later(object? s, EventArgs a)
            {
                w.Activated -= later;
                apply(target, then);
            }
            w.Activated += later;
            return;
        }
        apply(target, then);
    }

    static void apply(IInputElement target, Action? then)
    {
        target.Focus();
        Keyboard.Focus(target);
        then?.Invoke();
    }
}
