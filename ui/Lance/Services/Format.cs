using System.Globalization;
using System.Text.RegularExpressions;

namespace Lance.Services;

public static partial class Format
{
    public const string minus = "−";

    static CultureInfo culture => Loc.culture;

    public static string clock(double seconds)
    {
        if (!double.IsFinite(seconds) || seconds < 0) seconds = 0;
        var t = TimeSpan.FromSeconds(Math.Floor(seconds));
        return t.TotalHours >= 1 ? $"{(int)t.TotalHours}:{t.Minutes:00}:{t.Seconds:00}" : $"{t.Minutes}:{t.Seconds:00}";
    }

    public static string precise(double seconds)
    {
        if (!double.IsFinite(seconds) || seconds < 0) seconds = 0;
        var total = (long)Math.Round(seconds * 100);
        return clock(total / 100) + culture.NumberFormat.NumberDecimalSeparator + (total % 100).ToString("00", CultureInfo.InvariantCulture);
    }

    public static string span(int seconds)
    {
        if (seconds < 60) return $"{seconds} s";
        var m = seconds / 60;
        var s = seconds % 60;
        if (m >= 60 && s == 0 && m % 60 == 0) return $"{m / 60} h";
        return s == 0 ? $"{m} min" : $"{m} min {s} s";
    }

    public static string spanLong(int seconds)
    {
        if (seconds < 60) return Loc.plural("format.seconds", seconds);
        var mins = Loc.plural("format.minutes", seconds / 60);
        return seconds % 60 == 0 ? mins : Loc.f("format.minutesAndSeconds", mins, seconds % 60);
    }

    public static string percent(string number) => Loc.f("format.percent", number);

    public static string size(long bytes)
    {
        if (bytes < 1024) return $"{bytes} B";
        double v = bytes;
        string[] units = ["KB", "MB", "GB", "TB"];
        var i = -1;
        do
        {
            v /= 1024;
            i++;
        }
        while (v >= 1024 && i < units.Length - 1);
        return v.ToString(v >= 100 ? "0" : "0.0", culture) + " " + units[i];
    }

    public static string number(double v, string pattern = "0.0") => v.ToString(pattern, culture).Replace("-", minus);

    public static string db(double v)
    {
        if (!double.IsFinite(v) || v <= -59.95) return minus + "∞ dB";
        var text = Math.Abs(v) < 0.05 ? 0.0.ToString("0.0", culture) : v.ToString("+0.0;-0.0", culture).Replace("-", minus);
        return text + " dB";
    }

    public static string friendlyDate(DateTime when)
    {
        var today = DateTime.Today;
        var time = when.ToString("HH:mm", culture);
        if (when.Date == today) return Loc.f("format.today", time);
        if (when.Date == today.AddDays(-1)) return Loc.f("format.yesterday", time);
        var months = Loc.t("format.monthsShort").Split(',');
        var month = months.Length == 12 ? months[when.Month - 1] : when.ToString("MMM", culture);
        if (when.Year == today.Year) return Loc.f("format.sameYear", when.Day, month, time);
        return Loc.f("format.otherYear", when.Day, month, time, when.Year.ToString(CultureInfo.InvariantCulture));
    }

    public static DateTime? parseClipName(string fileNameWithoutExtension)
    {
        var m = clipName().Match(fileNameWithoutExtension);
        if (!m.Success) return null;
        if (DateTime.TryParseExact(m.Groups[1].Value + " " + m.Groups[2].Value, "yyyy-MM-dd HH-mm-ss", CultureInfo.InvariantCulture, DateTimeStyles.AssumeLocal, out var d)) return d;
        return null;
    }

    public static bool isDefaultName(string fileNameWithoutExtension) => clipName().IsMatch(fileNameWithoutExtension);

    public static string sanitizeFileName(string name)
    {
        var invalid = System.IO.Path.GetInvalidFileNameChars();
        var chars = name.Trim().Select(c => invalid.Contains(c) ? '_' : c).ToArray();
        var result = new string(chars).Trim('.', ' ');
        return result.Length > 120 ? result[..120] : result;
    }

    public static string resolution(int width, int height) => $"{width} × {height}";

    public static string hz(double value) => Math.Abs(value - Math.Round(value)) < 0.1 ? $"{Math.Round(value):0} Hz" : value.ToString("0.##", culture) + " Hz";

    [GeneratedRegex(@"^Lance_(\d{4}-\d{2}-\d{2})_(\d{2}-\d{2}-\d{2})$")]
    private static partial Regex clipName();
}
