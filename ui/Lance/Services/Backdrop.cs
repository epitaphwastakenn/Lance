using System.Windows;
using Wpf.Ui.Controls;

namespace Lance.Services;

public enum BackdropKind { None, Mica, Acrylic }

public static class Backdrop
{
    public static event Action<BackdropKind>? changed;

    public static BackdropKind parse(string? value) => value?.Trim().ToLowerInvariant() switch { "none" => BackdropKind.None, "acrylic" => BackdropKind.Acrylic, _ => BackdropKind.Mica };

    public static string name(BackdropKind kind) => kind.ToString().ToLowerInvariant();

    public static WindowBackdropType toWpfUi(BackdropKind kind) => kind switch { BackdropKind.Mica => WindowBackdropType.Mica, BackdropKind.Acrylic => WindowBackdropType.Acrylic, _ => WindowBackdropType.None };

    public static bool supported(BackdropKind kind)
    {
        if (kind == BackdropKind.None) return true;
        try { return WindowBackdrop.IsSupported(toWpfUi(kind)); }
        catch (Exception) { return false; }
    }

    public static BackdropKind effective(BackdropKind kind) => SystemParameters.HighContrast || !supported(kind) ? BackdropKind.None : kind;

    public static BackdropKind current => parse(UiSettings.current.backdrop);

    public static void set(BackdropKind kind)
    {
        UiSettings.current.backdrop = name(kind);
        UiSettings.current.save();
        changed?.Invoke(kind);
    }
}
