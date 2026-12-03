using System.Globalization;
using System.Text.RegularExpressions;

namespace Lance.Services;

public static partial class Friendly
{
    public static string capture(string raw)
    {
        if (string.IsNullOrWhiteSpace(raw)) return "";
        string name;
        if (raw.Contains("Graphics Capture", StringComparison.OrdinalIgnoreCase)) name = "Windows Graphics Capture";
        else if (raw.Contains("Duplication", StringComparison.OrdinalIgnoreCase)) name = "Desktop Duplication";
        else return raw;
        return raw.Contains("HDR", StringComparison.OrdinalIgnoreCase) ? Loc.f("friendly.hdr", name) : name;
    }

    public static string codec(string raw)
    {
        var upper = raw.ToUpperInvariant();
        if (upper.Contains("HEVC") || upper.Contains("H265") || upper.Contains("H.265")) return "HEVC";
        if (upper.Contains("AV1")) return "AV1";
        if (upper.Contains("H264") || upper.Contains("H.264") || upper.Contains("AVC")) return "H.264";
        return "";
    }

    public static string rate(string raw)
    {
        var vbr = vbrPattern().Match(raw);
        if (vbr.Success && int.TryParse(vbr.Groups[1].Value, NumberStyles.Integer, CultureInfo.InvariantCulture, out var kbps)) return Format.number(kbps / 1000.0, kbps % 1000 == 0 ? "0" : "0.#") + " Mbps";
        if (raw.Contains("CQP", StringComparison.Ordinal) || cqPattern().IsMatch(raw)) return Loc.t("friendly.constantQuality");
        return "";
    }

    public static string video(string encoder, double fps, int outputHeight)
    {
        if (string.IsNullOrWhiteSpace(encoder)) return "";
        var parts = new List<string>(4);
        var c = codec(encoder);
        parts.Add(c.Length > 0 ? c : encoder);
        if (fps > 0) parts.Add($"{Math.Round(fps):0} fps");
        if (outputHeight > 0) parts.Add($"{outputHeight}p");
        var r = rate(encoder);
        if (r.Length > 0) parts.Add(r);
        return string.Join(" · ", parts);
    }

    public static string details(string encoder, string captureMethod)
    {
        var lines = new List<string>(2);
        if (!string.IsNullOrWhiteSpace(encoder)) lines.Add(Loc.f("friendly.encoder", encoder));
        if (!string.IsNullOrWhiteSpace(captureMethod)) lines.Add(Loc.f("friendly.capture", captureMethod));
        return string.Join(Environment.NewLine, lines);
    }

    public static string command(string? raw)
    {
        if (string.IsNullOrWhiteSpace(raw)) return Loc.t("voice.command.generic");
        if (raw.StartsWith("clip:", StringComparison.Ordinal) && int.TryParse(raw.AsSpan(5), NumberStyles.Integer, CultureInfo.InvariantCulture, out var s)) return Loc.f("voice.command.clipLast", Format.spanLong(s));
        return raw switch
        {
            "clipDefault" => Loc.t("voice.command.clipDefault"),
            "startRecording" => Loc.t("voice.command.startRecording"),
            "stopRecording" => Loc.t("voice.command.stopRecording"),
            _ => raw
        };
    }

    [GeneratedRegex(@"VBR (\d+)/\d+ kbps")]
    private static partial Regex vbrPattern();

    [GeneratedRegex(@"\bCQ \d+")]
    private static partial Regex cqPattern();
}
