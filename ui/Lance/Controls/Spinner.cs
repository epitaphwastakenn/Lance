using System.Windows;
using System.Windows.Controls;
using System.Windows.Media.Animation;
using Wpf.Ui.Controls;

namespace Lance.Controls;

public sealed class Spinner : ContentControl
{
    public Spinner()
    {
        Focusable = false;
        IsTabStop = false;
        IsVisibleChanged += (_, e) => update((bool)e.NewValue);
    }

    void update(bool visible)
    {
        if (visible)
        {
            Content ??= new ProgressRing { IsIndeterminate = true, Width = Width, Height = Height };
            return;
        }
        if (Content is not ProgressRing ring) return;
        foreach (var start in starts(ring.Template)) start.Storyboard?.Remove(ring);
        Content = null;
    }

    static IEnumerable<BeginStoryboard> starts(ControlTemplate? template)
    {
        if (template is null) yield break;
        foreach (var trigger in template.Triggers)
        {
            var actions = trigger is EventTrigger e ? e.Actions : trigger.EnterActions;
            foreach (var a in actions.OfType<BeginStoryboard>()) yield return a;
        }
    }
}
