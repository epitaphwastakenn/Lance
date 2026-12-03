using System.Windows;
using System.Windows.Controls;

namespace Lance.Controls;

public sealed class AspectBox : Decorator
{
    public double ratio { get; set; } = 9.0 / 16.0;

    protected override Size MeasureOverride(Size constraint)
    {
        var w = double.IsInfinity(constraint.Width) ? 320 : constraint.Width;
        var size = new Size(w, w * ratio);
        Child?.Measure(size);
        return size;
    }

    protected override Size ArrangeOverride(Size arrangeSize)
    {
        var size = new Size(arrangeSize.Width, arrangeSize.Width * ratio);
        Child?.Arrange(new Rect(size));
        return size;
    }
}
