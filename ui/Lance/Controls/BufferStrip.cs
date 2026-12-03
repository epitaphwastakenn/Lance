using System.Globalization;
using System.Windows;
using System.Windows.Media;
using Lance.Services;

namespace Lance.Controls;

public sealed class BufferStrip : FrameworkElement
{
    public static readonly DependencyProperty bufferedProperty = DependencyProperty.Register(nameof(buffered), typeof(double), typeof(BufferStrip), new FrameworkPropertyMetadata(0.0, FrameworkPropertyMetadataOptions.AffectsRender));
    public static readonly DependencyProperty targetProperty = DependencyProperty.Register(nameof(target), typeof(double), typeof(BufferStrip), new FrameworkPropertyMetadata(600.0, FrameworkPropertyMetadataOptions.AffectsRender));
    public static readonly DependencyProperty activeProperty = DependencyProperty.Register(nameof(active), typeof(bool), typeof(BufferStrip), new FrameworkPropertyMetadata(true, FrameworkPropertyMetadataOptions.AffectsRender));

    static readonly Brush track = frozen(Color.FromArgb(0x1A, 0xFF, 0xFF, 0xFF));
    static readonly Brush fill = gradient();
    static readonly Brush accent = frozen(Color.FromRgb(0xFF, 0xB2, 0x24));
    static readonly Brush marker = frozen(Color.FromArgb(0xCC, 0x1E, 0x1E, 0x20));
    static readonly Brush label = frozen(Color.FromArgb(0x8F, 0xFF, 0xFF, 0xFF));
    static readonly Brush labelStrong = frozen(Color.FromArgb(0xE6, 0xFF, 0xFF, 0xFF));
    static readonly Typeface face = new(new FontFamily("Segoe UI Variable Small, Segoe UI"), FontStyles.Normal, FontWeights.Normal, FontStretches.Normal);
    static readonly int[] marks = [30, 120, 300];
    const double barHeight = 10;

    public BufferStrip()
    {
        Loaded += (_, _) => { Loc.changed -= InvalidateVisual; Loc.changed += InvalidateVisual; };
        Unloaded += (_, _) => Loc.changed -= InvalidateVisual;
    }

    public double buffered { get => (double)GetValue(bufferedProperty); set => SetValue(bufferedProperty, value); }
    public double target { get => (double)GetValue(targetProperty); set => SetValue(targetProperty, value); }
    public bool active { get => (bool)GetValue(activeProperty); set => SetValue(activeProperty, value); }

    static Brush gradient()
    {
        var b = new LinearGradientBrush(Color.FromArgb(0x40, 0xFF, 0xB2, 0x24), Color.FromArgb(0xF0, 0xFF, 0xB2, 0x24), 0);
        b.Freeze();
        return b;
    }

    static Brush frozen(Color c)
    {
        var b = new SolidColorBrush(c);
        b.Freeze();
        return b;
    }

    protected override Size MeasureOverride(Size availableSize) => new(double.IsInfinity(availableSize.Width) ? 400 : availableSize.Width, 34);

    protected override void OnRender(DrawingContext dc)
    {
        var w = ActualWidth;
        if (w < 40 || target <= 0) return;
        var dpi = VisualTreeHelper.GetDpi(this).PixelsPerDip;
        dc.DrawRoundedRectangle(track, null, new Rect(0, 0, w, barHeight), barHeight / 2, barHeight / 2);
        var frac = Math.Clamp(buffered / target, 0, 1);
        if (active && frac > 0)
        {
            var x0 = w * (1 - frac);
            dc.DrawRoundedRectangle(fill, null, new Rect(x0, 0, w - x0, barHeight), barHeight / 2, barHeight / 2);
            dc.DrawEllipse(accent, null, new Point(w - barHeight / 2, barHeight / 2), barHeight / 2 + 2, barHeight / 2 + 2);
        }
        var start = new FormattedText(Format.minus + Format.clock(target), Loc.culture, FlowDirection.LeftToRight, face, 11, label, dpi);
        var now = new FormattedText(Loc.t("strip.now"), Loc.culture, FlowDirection.LeftToRight, face, 11, labelStrong, dpi);
        dc.DrawText(start, new Point(0, barHeight + 6));
        dc.DrawText(now, new Point(w - now.Width, barHeight + 6));
        var leftLimit = start.Width + 8;
        var rightLimit = w - now.Width - 8;
        foreach (var m in marks)
        {
            if (m >= target) continue;
            var x = Math.Round(w * (1 - m / target));
            dc.DrawRectangle(marker, null, new Rect(x - 1, 0, 2, barHeight));
            var text = new FormattedText(Format.span(m), Loc.culture, FlowDirection.LeftToRight, face, 11, label, dpi);
            var tx = x - text.Width / 2;
            if (tx < leftLimit || tx + text.Width > rightLimit) continue;
            dc.DrawText(text, new Point(tx, barHeight + 6));
            rightLimit = Math.Min(rightLimit, tx - 8);
        }
    }
}
