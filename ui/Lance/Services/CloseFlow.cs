using Lance.Core;

namespace Lance.Services;

public enum CloseAction { Ask, Tray, Quit, ExitUi, Cancel }

public static class CloseFlow
{
    public static string normalize(string? value) => value is "tray" or "quit" ? value : "ask";

    public static CloseAction decide(string? setting, CoreConnection connection, bool recording)
    {
        if (connection is not (CoreConnection.Connected or CoreConnection.Mock)) return CloseAction.ExitUi;
        return normalize(setting) switch { "tray" => CloseAction.Tray, "quit" => recording ? CloseAction.Ask : CloseAction.Quit, _ => CloseAction.Ask };
    }
}
