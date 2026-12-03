using System.Globalization;
using System.Text.RegularExpressions;

namespace Lance.Services;

public static partial class Format
{
    public static readonly CultureInfo ptBr = CultureInfo.GetCultureInfo("pt-BR");
    static readonly string[] months = ["jan.", "fev.", "mar.", "abr.", "mai.", "jun.", "jul.", "ago.", "set.", "out.", "nov.", "dez."];
    public const string minus = "−";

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
        return clock(total / 100) + "," + (total % 100).ToString("00");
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
        if (seconds < 60) return seconds == 1 ? "1 segundo" : $"{seconds} segundos";
        var m = seconds / 60;
        var s = seconds % 60;
        var mins = m == 1 ? "1 minuto" : $"{m} minutos";
        return s == 0 ? mins : $"{mins} e {s} s";
    }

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
        return v.ToString(v >= 100 ? "0" : "0.0", ptBr) + " " + units[i];
    }

    public static string number(double v, string pattern = "0.0") => v.ToString(pattern, ptBr).Replace("-", minus);

    public static string db(double v)
    {
        if (!double.IsFinite(v) || v <= -59.95) return minus + "∞ dB";
        var text = Math.Abs(v) < 0.05 ? "0,0" : v.ToString("+0.0;-0.0", ptBr).Replace("-", minus);
        return text + " dB";
    }

    public static string friendlyDate(DateTime when)
    {
        var today = DateTime.Today;
        var time = when.ToString("HH:mm", ptBr);
        if (when.Date == today) return "Hoje, " + time;
        if (when.Date == today.AddDays(-1)) return "Ontem, " + time;
        if (when.Year == today.Year) return $"{when.Day} de {months[when.Month - 1]}, {time}";
        return $"{when.Day} de {months[when.Month - 1]} de {when.Year}, {time}";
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

    public static string hz(double value) => Math.Abs(value - Math.Round(value)) < 0.1 ? $"{Math.Round(value):0} Hz" : value.ToString("0.##", ptBr) + " Hz";

    [GeneratedRegex(@"^Lance_(\d{4}-\d{2}-\d{2})_(\d{2}-\d{2}-\d{2})$")]
    private static partial Regex clipName();
}
