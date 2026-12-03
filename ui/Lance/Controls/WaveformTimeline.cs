using System.Collections;
using System.Globalization;
using System.Windows;
using System.Windows.Input;
using System.Windows.Media;
using Lance.Editor;
using Lance.Services;

namespace Lance.Controls;

public interface ITimelineTrack
{
    string name { get; }
    WaveformPeaks? peaks { get; }
    bool audible { get; }
}

public sealed class WaveformTimeline : FrameworkElement
{
    public static readonly DependencyProperty durationProperty = reg(nameof(duration), 0.0);
    public static readonly DependencyProperty positionProperty = DependencyProperty.Register(nameof(position), typeof(double), typeof(WaveformTimeline), new FrameworkPropertyMetadata(0.0, (d, _) => ((WaveformTimeline)d).movePlayhead()));
    public static readonly DependencyProperty trimInProperty = DependencyProperty.Register(nameof(trimIn), typeof(double), typeof(WaveformTimeline), new FrameworkPropertyMetadata(0.0, FrameworkPropertyMetadataOptions.BindsTwoWayByDefault, changed));
    public static readonly DependencyProperty trimOutProperty = DependencyProperty.Register(nameof(trimOut), typeof(double), typeof(WaveformTimeline), new FrameworkPropertyMetadata(0.0, FrameworkPropertyMetadataOptions.BindsTwoWayByDefault, changed));
    public static readonly DependencyProperty viewStartProperty = DependencyProperty.Register(nameof(viewStart), typeof(double), typeof(WaveformTimeline), new FrameworkPropertyMetadata(0.0, FrameworkPropertyMetadataOptions.BindsTwoWayByDefault, changed));
    public static readonly DependencyProperty viewLengthProperty = DependencyProperty.Register(nameof(viewLength), typeof(double), typeof(WaveformTimeline), new FrameworkPropertyMetadata(0.0, FrameworkPropertyMetadataOptions.BindsTwoWayByDefault, changed));
    public static readonly DependencyProperty tracksProperty = DependencyProperty.Register(nameof(tracks), typeof(IList), typeof(WaveformTimeline), new FrameworkPropertyMetadata(null, changed));
    public static readonly DependencyProperty versionProperty = reg(nameof(version), 0);
    public static readonly DependencyProperty seekCommandProperty = DependencyProperty.Register(nameof(seekCommand), typeof(ICommand), typeof(WaveformTimeline));

    static readonly Brush laneBrush = frozen(Color.FromArgb(0x0A, 0xFF, 0xFF, 0xFF));
    static readonly Brush accent = frozen(Color.FromRgb(0xFF, 0xB2, 0x24));
    static readonly Brush accentSoft = frozen(Color.FromArgb(0x30, 0xFF, 0xB2, 0x24));
    static readonly Brush dim = frozen(Color.FromArgb(0x47, 0xFF, 0xFF, 0xFF));
    static readonly Brush scrim = frozen(Color.FromArgb(0x59, 0x00, 0x00, 0x00));
    static readonly Brush tick = frozen(Color.FromArgb(0x3D, 0xFF, 0xFF, 0xFF));
    static readonly Brush label = frozen(Color.FromArgb(0x99, 0xFF, 0xFF, 0xFF));
    static readonly Brush laneLabel = frozen(Color.FromArgb(0xB3, 0xFF, 0xFF, 0xFF));
    static readonly Brush notch = frozen(Color.FromArgb(0x99, 0x1F, 0x15, 0x00));
    static readonly Brush white = frozen(Color.FromRgb(0xFF, 0xFF, 0xFF));
    static readonly Typeface face = new(new FontFamily("Segoe UI Variable Small, Segoe UI"), FontStyles.Normal, FontWeights.Normal, FontStretches.Normal);
    static readonly Typeface faceStrong = new(new FontFamily("Segoe UI Variable Small, Segoe UI"), FontStyles.Normal, FontWeights.SemiBold, FontStretches.Normal);
    static readonly double[] steps = [0.1, 0.2, 0.5, 1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800, 3600];

    const double pad = 10;
    const double rulerHeight = 26;
    const double laneGap = 4;
    const double displayRangeDb = 54;

    readonly VisualCollection children;
    readonly DrawingVisual content = new();
    readonly DrawingVisual playhead = new();
    readonly TranslateTransform playheadShift = new();
    Drag drag = Drag.None;
    bool dirty = true;

    enum Drag { None, Seek, In, Out }

    public WaveformTimeline()
    {
        children = new VisualCollection(this) { content, playhead };
        Loaded += (_, _) => { Loc.changed -= relocalize; Loc.changed += relocalize; };
        Unloaded += (_, _) => Loc.changed -= relocalize;
        playhead.Transform = playheadShift;
        Focusable = true;
        ClipToBounds = true;
    }

    void relocalize()
    {
        dirty = true;
        InvalidateVisual();
    }

    static DependencyProperty reg<T>(string name, T value) => DependencyProperty.Register(name, typeof(T), typeof(WaveformTimeline), new FrameworkPropertyMetadata(value, changed));

    static void changed(DependencyObject d, DependencyPropertyChangedEventArgs e)
    {
        var t = (WaveformTimeline)d;
        t.dirty = true;
        t.InvalidateVisual();
    }

    static Brush frozen(Color c)
    {
        var b = new SolidColorBrush(c);
        b.Freeze();
        return b;
    }

    public double duration { get => (double)GetValue(durationProperty); set => SetValue(durationProperty, value); }
    public double position { get => (double)GetValue(positionProperty); set => SetValue(positionProperty, value); }
    public double trimIn { get => (double)GetValue(trimInProperty); set => SetValue(trimInProperty, value); }
    public double trimOut { get => (double)GetValue(trimOutProperty); set => SetValue(trimOutProperty, value); }
    public double viewStart { get => (double)GetValue(viewStartProperty); set => SetValue(viewStartProperty, value); }
    public double viewLength { get => (double)GetValue(viewLengthProperty); set => SetValue(viewLengthProperty, value); }
    public IList? tracks { get => (IList?)GetValue(tracksProperty); set => SetValue(tracksProperty, value); }
    public int version { get => (int)GetValue(versionProperty); set => SetValue(versionProperty, value); }
    public ICommand? seekCommand { get => (ICommand?)GetValue(seekCommandProperty); set => SetValue(seekCommandProperty, value); }

    protected override int VisualChildrenCount => children.Count;

    protected override Visual GetVisualChild(int index) => children[index];

    double span => viewLength > 0 && viewLength < duration ? viewLength : Math.Max(duration, 0.001);
    double start => viewLength > 0 && viewLength < duration ? Math.Clamp(viewStart, 0, Math.Max(0, duration - viewLength)) : 0;
    double plotWidth => Math.Max(1, ActualWidth - pad * 2);

    double xOf(double t) => pad + (t - start) / span * plotWidth;

    double tOf(double x) => Math.Clamp(start + (x - pad) / plotWidth * span, 0, Math.Max(0, duration));

    protected override void OnRenderSizeChanged(SizeChangedInfo sizeInfo)
    {
        base.OnRenderSizeChanged(sizeInfo);
        dirty = true;
        InvalidateVisual();
    }

    protected override void OnRender(DrawingContext drawingContext)
    {
        if (dirty) renderContent();
        renderPlayhead();
        movePlayhead();
    }

    void renderContent()
    {
        dirty = false;
        var w = ActualWidth;
        var h = ActualHeight;
        using var dc = content.RenderOpen();
        dc.DrawRectangle(Brushes.Transparent, null, new Rect(0, 0, Math.Max(0, w), Math.Max(0, h)));
        if (w < 40 || h < 40 || duration <= 0) return;
        var dpi = VisualTreeHelper.GetDpi(this).PixelsPerDip;
        var xIn = xOf(trimIn);
        var xOut = xOf(trimOut > trimIn ? trimOut : duration);
        dc.DrawRoundedRectangle(accentSoft, null, new Rect(Math.Max(pad, xIn), 2, Math.Max(0, Math.Min(w - pad, xOut) - Math.Max(pad, xIn)), rulerHeight - 8), 3, 3);
        drawRuler(dc, w, dpi);
        var list = tracks;
        var n = list?.Count ?? 0;
        var lanesTop = rulerHeight + 4;
        var lanesHeight = h - lanesTop - 2;
        if (n > 0 && lanesHeight > 8)
        {
            var laneHeight = (lanesHeight - laneGap * (n - 1)) / n;
            for (var i = 0; i < n; i++)
            {
                if (list![i] is not ITimelineTrack track) continue;
                var top = lanesTop + i * (laneHeight + laneGap);
                var lane = new Rect(pad, top, plotWidth, laneHeight);
                dc.DrawRoundedRectangle(laneBrush, null, lane, 4, 4);
                drawWave(dc, track, lane, xIn, xOut);
                var text = new FormattedText(track.name, Loc.culture, FlowDirection.LeftToRight, faceStrong, 11, laneLabel, dpi);
                text.MaxTextWidth = Math.Max(10, plotWidth - 16);
                text.MaxLineCount = 1;
                text.Trimming = TextTrimming.CharacterEllipsis;
                dc.DrawText(text, new Point(pad + 8, top + 4));
            }
            if (xIn > pad) dc.DrawRectangle(scrim, null, new Rect(pad, lanesTop, Math.Min(xIn, w - pad) - pad, lanesHeight));
            if (xOut < w - pad) dc.DrawRectangle(scrim, null, new Rect(Math.Max(pad, xOut), lanesTop, w - pad - Math.Max(pad, xOut), lanesHeight));
        }
        drawHandle(dc, xIn, h, true);
        drawHandle(dc, xOut, h, false);
    }

    void drawRuler(DrawingContext dc, double w, double dpi)
    {
        var pxPerSecond = plotWidth / span;
        var step = steps[^1];
        foreach (var s in steps)
        {
            if (s * pxPerSecond >= 84)
            {
                step = s;
                break;
            }
        }
        var first = Math.Floor(start / step) * step;
        var minor = step / 4;
        for (var t = first; t <= start + span + 0.0001; t += minor)
        {
            if (t < start - 0.0001) continue;
            var x = Math.Round(xOf(t)) + 0.5;
            var major = Math.Abs(t / step - Math.Round(t / step)) < 0.001;
            dc.DrawRectangle(tick, null, new Rect(x - 0.5, major ? rulerHeight - 10 : rulerHeight - 5, 1, major ? 10 : 5));
            if (!major) continue;
            var text = new FormattedText(step < 1 ? Format.precise(t)[..^1] : Format.clock(t), Loc.culture, FlowDirection.LeftToRight, face, 11, label, dpi);
            var tx = Math.Clamp(x + 4, 0, w - text.Width);
            dc.DrawText(text, new Point(tx, 4));
        }
    }

    void drawWave(DrawingContext dc, ITimelineTrack track, Rect lane, double xIn, double xOut)
    {
        var peaks = track.peaks;
        if (peaks is null || peaks.count == 0) return;
        var columns = (int)Math.Ceiling(lane.Width);
        if (columns < 2) return;
        var mid = lane.Top + lane.Height / 2 + 6;
        var amp = (lane.Height - 18) / 2;
        var geometry = new StreamGeometry();
        using (var ctx = geometry.Open())
        {
            var secondsPerColumn = span / columns;
            var upper = new Point[columns];
            var lower = new Point[columns];
            for (var c = 0; c < columns; c++)
            {
                var t0 = start + c * secondsPerColumn;
                peaks.range(t0, t0 + secondsPerColumn, out var lo, out var hi);
                var x = lane.Left + c;
                upper[c] = new Point(x, mid - Math.Max(0.5, display(hi) * amp));
                lower[c] = new Point(x, mid + Math.Max(0.5, display(-lo) * amp));
            }
            ctx.BeginFigure(upper[0], true, true);
            ctx.PolyLineTo(upper, false, false);
            Array.Reverse(lower);
            ctx.PolyLineTo(lower, false, false);
        }
        geometry.Freeze();
        var opacity = track.audible ? 1.0 : 0.35;
        dc.PushOpacity(opacity);
        dc.PushClip(new RectangleGeometry(lane, 4, 4));
        var inside = new Rect(Math.Max(lane.Left, xIn), lane.Top, Math.Max(0, Math.Min(lane.Right, xOut) - Math.Max(lane.Left, xIn)), lane.Height);
        dc.PushClip(new CombinedGeometry(GeometryCombineMode.Exclude, new RectangleGeometry(lane), new RectangleGeometry(inside)));
        dc.DrawGeometry(dim, null, geometry);
        dc.Pop();
        dc.PushClip(new RectangleGeometry(inside));
        dc.DrawGeometry(track.audible ? accent : dim, null, geometry);
        dc.Pop();
        dc.Pop();
        dc.Pop();
    }

    static double display(double v) => v <= 0.0001 ? 0 : Math.Max(0, 1 + 20 * Math.Log10(v) / displayRangeDb);

    void drawHandle(DrawingContext dc, double x, double h, bool isIn)
    {
        if (x < pad - 1 || x > ActualWidth - pad + 1) return;
        dc.DrawRectangle(accent, null, new Rect(x - 1, rulerHeight - 12, 2, h - rulerHeight + 12));
        var grip = isIn ? new Rect(x - 1, rulerHeight - 22, 10, 18) : new Rect(x - 9, rulerHeight - 22, 10, 18);
        dc.DrawRoundedRectangle(accent, null, grip, 3, 3);
        dc.DrawRectangle(notch, null, new Rect(grip.Left + 3.5, grip.Top + 5, 1, 8));
        dc.DrawRectangle(notch, null, new Rect(grip.Left + 5.5, grip.Top + 5, 1, 8));
    }

    void renderPlayhead()
    {
        using var dc = playhead.RenderOpen();
        var h = ActualHeight;
        if (h < 10) return;
        dc.DrawRectangle(white, null, new Rect(-1, rulerHeight - 2, 2, h - rulerHeight + 2));
        var tri = new StreamGeometry();
        using (var ctx = tri.Open())
        {
            ctx.BeginFigure(new Point(-6, rulerHeight - 9), true, true);
            ctx.LineTo(new Point(6, rulerHeight - 9), false, false);
            ctx.LineTo(new Point(0, rulerHeight - 1), false, false);
        }
        tri.Freeze();
        dc.DrawGeometry(white, null, tri);
    }

    void movePlayhead()
    {
        var x = xOf(position);
        playheadShift.X = Math.Round(x);
        playhead.Opacity = x < pad - 1 || x > ActualWidth - pad + 1 || duration <= 0 ? 0 : 1;
    }

    Drag hit(Point p)
    {
        var xIn = xOf(trimIn);
        var xOut = xOf(trimOut > trimIn ? trimOut : duration);
        if (Math.Abs(p.X - xIn) <= 7 && Math.Abs(p.X - xIn) <= Math.Abs(p.X - xOut)) return Drag.In;
        if (Math.Abs(p.X - xOut) <= 7) return Drag.Out;
        return Drag.Seek;
    }

    protected override void OnMouseLeftButtonDown(MouseButtonEventArgs e)
    {
        base.OnMouseLeftButtonDown(e);
        if (duration <= 0) return;
        Focus();
        var p = e.GetPosition(this);
        drag = hit(p);
        CaptureMouse();
        apply(p);
        e.Handled = true;
    }

    protected override void OnMouseMove(MouseEventArgs e)
    {
        base.OnMouseMove(e);
        var p = e.GetPosition(this);
        if (drag != Drag.None)
        {
            apply(p);
            return;
        }
        Cursor = duration > 0 && hit(p) != Drag.Seek ? Cursors.SizeWE : Cursors.Arrow;
    }

    protected override void OnMouseLeftButtonUp(MouseButtonEventArgs e)
    {
        base.OnMouseLeftButtonUp(e);
        if (drag == Drag.None) return;
        drag = Drag.None;
        ReleaseMouseCapture();
    }

    protected override void OnLostMouseCapture(MouseEventArgs e)
    {
        base.OnLostMouseCapture(e);
        drag = Drag.None;
    }

    void apply(Point p)
    {
        var t = tOf(p.X);
        var outValue = trimOut > trimIn ? trimOut : duration;
        switch (drag)
        {
            case Drag.In:
                trimIn = Math.Clamp(t, 0, Math.Max(0, outValue - 0.2));
                break;
            case Drag.Out:
                trimOut = Math.Clamp(t, Math.Min(duration, trimIn + 0.2), duration);
                break;
            case Drag.Seek:
                if (seekCommand?.CanExecute(t) == true) seekCommand.Execute(t);
                break;
        }
    }

    protected override void OnMouseWheel(MouseWheelEventArgs e)
    {
        base.OnMouseWheel(e);
        if (duration <= 0) return;
        var p = e.GetPosition(this);
        if ((Keyboard.Modifiers & ModifierKeys.Shift) != 0)
        {
            if (viewLength <= 0 || viewLength >= duration) return;
            viewStart = Math.Clamp(start - Math.Sign(e.Delta) * span * 0.1, 0, duration - viewLength);
        }
        else
        {
            var anchor = tOf(p.X);
            var factor = e.Delta > 0 ? 0.8 : 1.25;
            var next = Math.Clamp(span * factor, Math.Min(duration, 0.5), duration);
            var rel = (anchor - start) / span;
            viewLength = next >= duration ? 0 : next;
            viewStart = next >= duration ? 0 : Math.Clamp(anchor - rel * next, 0, duration - next);
        }
        e.Handled = true;
    }
}
