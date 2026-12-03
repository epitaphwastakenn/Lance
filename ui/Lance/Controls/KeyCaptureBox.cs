using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using Lance.Services;

namespace Lance.Controls;

public sealed class KeyCaptureBox : Border
{
    public static readonly DependencyProperty keysProperty = DependencyProperty.Register(nameof(keys), typeof(string), typeof(KeyCaptureBox), new FrameworkPropertyMetadata("", FrameworkPropertyMetadataOptions.BindsTwoWayByDefault, (d, _) => ((KeyCaptureBox)d).rebuild()));

    readonly StackPanel row = new() { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
    bool capturing;
    string live = "";

    public KeyCaptureBox()
    {
        Focusable = true;
        FocusVisualStyle = null;
        Cursor = Cursors.Hand;
        MinWidth = 168;
        Height = 34;
        Padding = new Thickness(8, 0, 8, 0);
        CornerRadius = new CornerRadius(4);
        BorderThickness = new Thickness(1);
        Child = row;
        SetResourceReference(ToolTipProperty, "keys.tooltip");
        Loaded += (_, _) => { Loc.changed -= rebuild; Loc.changed += rebuild; };
        Unloaded += (_, _) => Loc.changed -= rebuild;
        paint();
        rebuild();
    }

    public string keys
    {
        get => (string)GetValue(keysProperty);
        set => SetValue(keysProperty, value);
    }

    static Brush res(string key, Brush fallback) => Application.Current?.TryFindResource(key) as Brush ?? fallback;

    void paint()
    {
        Background = capturing ? res("accentSoftBrush", Brushes.Transparent) : res("cardInsetBrush", Brushes.Transparent);
        BorderBrush = capturing ? res("accentBrush", Brushes.Orange) : IsMouseOver ? res("keycapStrokeBrush", Brushes.Gray) : res("cardStrokeBrush", Brushes.Gray);
    }

    protected override void OnMouseEnter(MouseEventArgs e)
    {
        base.OnMouseEnter(e);
        paint();
    }

    protected override void OnMouseLeave(MouseEventArgs e)
    {
        base.OnMouseLeave(e);
        paint();
    }

    protected override void OnMouseLeftButtonDown(MouseButtonEventArgs e)
    {
        base.OnMouseLeftButtonDown(e);
        Focus();
        e.Handled = true;
    }

    protected override void OnGotKeyboardFocus(KeyboardFocusChangedEventArgs e)
    {
        base.OnGotKeyboardFocus(e);
        capturing = true;
        live = "";
        paint();
        rebuild();
    }

    protected override void OnLostKeyboardFocus(KeyboardFocusChangedEventArgs e)
    {
        base.OnLostKeyboardFocus(e);
        capturing = false;
        live = "";
        paint();
        rebuild();
    }

    protected override void OnPreviewKeyDown(KeyEventArgs e)
    {
        base.OnPreviewKeyDown(e);
        if (!capturing) return;
        e.Handled = true;
        var key = e.Key == Key.System ? e.SystemKey : e.Key;
        if (key == Key.Escape && Keyboard.Modifiers == ModifierKeys.None)
        {
            finish();
            return;
        }
        var mods = modifierText(Keyboard.Modifiers);
        if (isModifier(key))
        {
            live = mods;
            rebuild();
            return;
        }
        var text = combo(key, Keyboard.Modifiers);
        if (text is null) return;
        keys = text;
        finish();
    }

    public static string? combo(Key key, ModifierKeys modifiers)
    {
        var name = keyName(key);
        if (name is null) return null;
        var mods = modifierText(modifiers);
        return mods.Length == 0 ? name : mods + "+" + name;
    }

    protected override void OnPreviewKeyUp(KeyEventArgs e)
    {
        base.OnPreviewKeyUp(e);
        if (!capturing) return;
        e.Handled = true;
        live = modifierText(Keyboard.Modifiers);
        rebuild();
    }

    void finish()
    {
        capturing = false;
        live = "";
        var scope = FocusManager.GetFocusScope(this);
        FocusManager.SetFocusedElement(scope, null);
        Keyboard.ClearFocus();
        paint();
        rebuild();
    }

    static bool isModifier(Key k) => k is Key.LeftCtrl or Key.RightCtrl or Key.LeftAlt or Key.RightAlt or Key.LeftShift or Key.RightShift or Key.LWin or Key.RWin;

    static string modifierText(ModifierKeys m)
    {
        var parts = new List<string>(4);
        if ((m & ModifierKeys.Control) != 0) parts.Add("Ctrl");
        if ((m & ModifierKeys.Shift) != 0) parts.Add("Shift");
        if ((m & ModifierKeys.Alt) != 0) parts.Add("Alt");
        if ((m & ModifierKeys.Windows) != 0 || Keyboard.IsKeyDown(Key.LWin) || Keyboard.IsKeyDown(Key.RWin)) parts.Add("Win");
        return string.Join("+", parts);
    }

    public static string? keyName(Key k)
    {
        if (k >= Key.F1 && k <= Key.F24) return "F" + (k - Key.F1 + 1);
        if (k >= Key.A && k <= Key.Z) return ((char)('A' + (k - Key.A))).ToString();
        if (k >= Key.D0 && k <= Key.D9) return ((char)('0' + (k - Key.D0))).ToString();
        if (k >= Key.NumPad0 && k <= Key.NumPad9) return "Numpad" + (k - Key.NumPad0);
        return k switch
        {
            Key.Insert => "Insert",
            Key.Delete => "Delete",
            Key.Home => "Home",
            Key.End => "End",
            Key.PageUp => "PageUp",
            Key.PageDown => "PageDown",
            Key.Up => "Up",
            Key.Down => "Down",
            Key.Left => "Left",
            Key.Right => "Right",
            Key.Space => "Space",
            Key.Tab => "Tab",
            Key.Enter => "Enter",
            Key.Back => "Backspace",
            Key.PrintScreen => "PrintScreen",
            Key.Pause => "Pause",
            Key.Scroll => "ScrollLock",
            Key.Multiply => "NumpadMultiply",
            Key.Add => "NumpadAdd",
            Key.Subtract => "NumpadSubtract",
            Key.Divide => "NumpadDivide",
            Key.Decimal => "NumpadDecimal",
            Key.OemMinus => "-",
            Key.OemPlus => "=",
            Key.OemComma => ",",
            Key.OemPeriod => ".",
            _ => null
        };
    }

    public static string display(string part) => part switch
    {
        "PageUp" => "Page Up",
        "PageDown" => "Page Down",
        "PrintScreen" => "Print Screen",
        "ScrollLock" => "Scroll Lock",
        "Up" => "↑",
        "Down" => "↓",
        "Left" => "←",
        "Right" => "→",
        "Space" => Loc.t("keys.space"),
        "Delete" => "Del",
        "Insert" => "Ins",
        "Minus" => "-",
        "Plus" => "=",
        "Comma" => ",",
        "Period" => ".",
        "NumpadMultiply" or "NumMultiply" => "Num *",
        "NumpadAdd" or "NumAdd" => "Num +",
        "NumpadSubtract" or "NumSubtract" => "Num -",
        "NumpadDivide" or "NumDivide" => "Num /",
        "NumpadDecimal" or "NumDecimal" => "Num " + Loc.culture.NumberFormat.NumberDecimalSeparator,
        "Escape" => "Esc",
        "Backspace" => "⌫",
        _ when part.StartsWith("Numpad") && part.Length == 7 => "Num " + part[6],
        _ when part.StartsWith("Num") && part.Length == 4 => "Num " + part[3],
        _ => part
    };

    void rebuild()
    {
        row.Children.Clear();
        var text = capturing ? live : keys;
        if (capturing && text.Length == 0)
        {
            row.Children.Add(new TextBlock { Text = Loc.t("keys.press"), Foreground = res("accentTextBrush", Brushes.Orange), FontSize = 13, VerticalAlignment = VerticalAlignment.Center });
            return;
        }
        if (!capturing && string.IsNullOrWhiteSpace(text))
        {
            row.Children.Add(new TextBlock { Text = Loc.t("keys.set"), Foreground = res("text3Brush", Brushes.Gray), FontSize = 13, VerticalAlignment = VerticalAlignment.Center });
            return;
        }
        var parts = text.Split('+', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries);
        for (var i = 0; i < parts.Length; i++)
        {
            if (i > 0) row.Children.Add(new TextBlock { Text = "+", Foreground = res("text3Brush", Brushes.Gray), FontSize = 12, Margin = new Thickness(5, 0, 5, 1), VerticalAlignment = VerticalAlignment.Center });
            var cap = new Border { Style = Application.Current?.TryFindResource("keycap") as Style, VerticalAlignment = VerticalAlignment.Center };
            cap.Child = new TextBlock { Text = display(parts[i]), Style = Application.Current?.TryFindResource("keycapText") as Style };
            row.Children.Add(cap);
        }
        if (capturing) row.Children.Add(new TextBlock { Text = "+ ...", Foreground = res("accentTextBrush", Brushes.Orange), FontSize = 12, Margin = new Thickness(6, 0, 0, 1), VerticalAlignment = VerticalAlignment.Center });
    }

    public static Panel chips(string keys)
    {
        var panel = new StackPanel { Orientation = Orientation.Horizontal };
        var parts = keys.Split('+', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries);
        for (var i = 0; i < parts.Length; i++)
        {
            if (i > 0) panel.Children.Add(new TextBlock { Text = "+", Foreground = res("text3Brush", Brushes.Gray), FontSize = 12, Margin = new Thickness(5, 0, 5, 1), VerticalAlignment = VerticalAlignment.Center });
            var cap = new Border { Style = Application.Current?.TryFindResource("keycap") as Style, VerticalAlignment = VerticalAlignment.Center };
            cap.Child = new TextBlock { Text = display(parts[i]), Style = Application.Current?.TryFindResource("keycapText") as Style };
            panel.Children.Add(cap);
        }
        return panel;
    }
}

public sealed class KeyChips : ContentControl
{
    public static readonly DependencyProperty keysProperty = DependencyProperty.Register(nameof(keys), typeof(string), typeof(KeyChips), new PropertyMetadata("", (d, _) => ((KeyChips)d).render()));

    public KeyChips()
    {
        Focusable = false;
        IsTabStop = false;
        Loaded += (_, _) => { Loc.changed -= render; Loc.changed += render; };
        Unloaded += (_, _) => Loc.changed -= render;
    }

    void render() => Content = KeyCaptureBox.chips(keys ?? "");

    public string keys
    {
        get => (string)GetValue(keysProperty);
        set => SetValue(keysProperty, value);
    }
}
