using System.Windows;
using System.Windows.Media;

namespace Lance.Controls;

public sealed class LevelMeter : FrameworkElement
{
    public static readonly DependencyProperty levelProperty = DependencyProperty.Register(nameof(level), typeof(double), typeof(LevelMeter), new FrameworkPropertyMetadata(-100.0, FrameworkPropertyMetadataOptions.AffectsRender));
    public static readonly DependencyProperty peakProperty = DependencyProperty.Register(nameof(peak), typeof(double), typeof(LevelMeter), new FrameworkPropertyMetadata(-100.0, FrameworkPropertyMetadataOptions.AffectsRender));

    static readonly Brush unlit = freeze(new SolidColorBrush(Color.FromArgb(0x1F, 0xFF, 0xFF, 0xFF)));
    static readonly Brush low = freeze(new SolidColorBrush(Color.FromArgb(0xD9, 0xF2, 0xF2, 0xF2)));
    static readonly Brush mid = freeze(new SolidColorBrush(Color.FromRgb(0xFF, 0xB2, 0x24)));
    static readonly Brush high = freeze(new SolidColorBrush(Color.FromRgb(0xFF, 0x5F, 0x57)));
    const double minDb = -60;
    const double segment = 3;
    const double gap = 1;

    public double level
    {
        get => (double)GetValue(levelProperty);
        set => SetValue(levelProperty, value);
    }

    public double peak
    {
        get => (double)GetValue(peakProperty);
        set => SetValue(peakProperty, value);
    }

    static Brush freeze(Brush b)
    {
        b.Freeze();
        return b;
    }

    static double fraction(double db) => Math.Clamp((db - minDb) / -minDb, 0, 1);

    static Brush zone(double db) => db > -3 ? high : db > -20 ? mid : low;

    protected override Size MeasureOverride(Size availableSize) => new(double.IsInfinity(availableSize.Width) ? 160 : availableSize.Width, double.IsInfinity(availableSize.Height) ? 6 : Math.Min(availableSize.Height, 8));

    protected override void OnRender(DrawingContext dc)
    {
        var w = ActualWidth;
        var h = ActualHeight;
        if (w < 4 || h < 1) return;
        var count = (int)((w + gap) / (segment + gap));
        var lit = fraction(level) * count;
        var peakIndex = (int)Math.Round(fraction(peak) * count) - 1;
        for (var i = 0; i < count; i++)
        {
            var x = i * (segment + gap);
            var db = minDb + (i + 0.5) / count * -minDb;
            var brush = i < lit || i == peakIndex ? zone(db) : unlit;
            dc.DrawRectangle(brush, null, new Rect(x, 0, segment, h));
        }
    }
}
