using System.Globalization;
using System.IO;
using System.Text;
using System.Text.RegularExpressions;

namespace Lance.Services;

public static class AppInfo
{
    public static string version { get; } = typeof(AppInfo).Assembly.GetName().Version?.ToString(3) ?? "0.0.0";
}

public sealed class ChangelogEntry
{
    public string version { get; init; } = "";
    public Version? number { get; init; }
    public DateOnly? date { get; init; }
    public Dictionary<string, List<string>> notes { get; } = new(StringComparer.OrdinalIgnoreCase);

    public List<string> notesFor(string language)
    {
        if (notes.TryGetValue(language, out var exact) && exact.Count > 0) return exact;
        var primary = language.Split('-')[0];
        var near = notes.FirstOrDefault(n => n.Value.Count > 0 && n.Key.Split('-')[0].Equals(primary, StringComparison.OrdinalIgnoreCase)).Value;
        if (near is not null) return near;
        return notes.TryGetValue("en", out var en) ? en : new List<string>();
    }
}

public static class Changelog
{
    public const string resourceName = "Lance.CHANGELOG.md";
    static readonly Regex header = new(@"^##\s+\[(?<v>[^\]]+)\](?:\s+-\s+(?<d>\d{4}-\d{2}-\d{2}))?\s*$", RegexOptions.CultureInvariant);
    static readonly Regex languageHeader = new(@"^###\s+(?<lang>[a-z]{2}(?:-[A-Za-z]{2,4})?)\s*$", RegexOptions.CultureInvariant);
    static readonly Regex bullet = new(@"^\s*[-*]\s+(?<t>.+)$", RegexOptions.CultureInvariant);
    static readonly Regex bold = new(@"\*\*(.+?)\*\*", RegexOptions.CultureInvariant);
    static readonly Regex code = new(@"`(.+?)`", RegexOptions.CultureInvariant);
    static readonly Regex link = new(@"\[(.+?)\]\((.+?)\)", RegexOptions.CultureInvariant);

    public static IReadOnlyList<ChangelogEntry> embedded { get; } = load();

    static IReadOnlyList<ChangelogEntry> load()
    {
        try
        {
            using var stream = typeof(Changelog).Assembly.GetManifestResourceStream(resourceName);
            if (stream is null)
            {
                Log.write("changelog: ausente");
                return [];
            }
            using var reader = new StreamReader(stream, Encoding.UTF8);
            return parse(reader.ReadToEnd());
        }
        catch (Exception ex)
        {
            Log.write("changelog: " + ex.Message);
            return [];
        }
    }

    public static List<ChangelogEntry> parse(string text) => parse(text, false);

    static List<ChangelogEntry> parse(string text, bool headerless)
    {
        var list = new List<ChangelogEntry>();
        ChangelogEntry? current = headerless ? new ChangelogEntry() : null;
        if (current is not null) list.Add(current);
        var lang = "en";
        List<string>? last = null;
        foreach (var raw in text.Replace("\r\n", "\n").Split('\n'))
        {
            var line = raw.TrimEnd();
            var h = header.Match(line);
            if (h.Success || line.StartsWith("##", StringComparison.Ordinal) && !line.StartsWith("###", StringComparison.Ordinal))
            {
                lang = "en";
                last = null;
                current = null;
                var number = h.Success ? parseVersion(h.Groups["v"].Value) : null;
                if (number is null) continue;
                DateOnly? date = h.Groups["d"].Success && DateOnly.TryParseExact(h.Groups["d"].Value, "yyyy-MM-dd", CultureInfo.InvariantCulture, DateTimeStyles.None, out var d) ? d : null;
                current = new ChangelogEntry { version = h.Groups["v"].Value.Trim(), number = number, date = date };
                list.Add(current);
                continue;
            }
            if (current is null || line.Length == 0) continue;
            var l = languageHeader.Match(line);
            if (l.Success)
            {
                lang = l.Groups["lang"].Value;
                last = null;
                continue;
            }
            var b = bullet.Match(line);
            if (b.Success)
            {
                if (!current.notes.TryGetValue(lang, out var bucket)) current.notes[lang] = bucket = new List<string>();
                bucket.Add(clean(b.Groups["t"].Value));
                last = bucket;
                continue;
            }
            if (char.IsWhiteSpace(line[0]) && last is { Count: > 0 })
            {
                last[^1] = last[^1] + " " + clean(line.Trim());
                continue;
            }
            last = null;
        }
        return list.OrderByDescending(e => e.number).ToList();
    }

    public static ChangelogEntry section(string? text, string? version)
    {
        var body = text ?? "";
        var entries = parse(body);
        var wanted = parseVersion(version);
        return entries.FirstOrDefault(e => wanted is not null && e.number == wanted) ?? entries.FirstOrDefault() ?? parse(body, true)[0];
    }

    static string clean(string s) => link.Replace(code.Replace(bold.Replace(s, "$1"), "$1"), "$1").Trim();

    public static Version? parseVersion(string? text)
    {
        if (string.IsNullOrWhiteSpace(text)) return null;
        var s = text.Trim();
        if (s.StartsWith('v') || s.StartsWith('V')) s = s[1..];
        var cut = s.IndexOfAny(['-', '+']);
        if (cut >= 0) s = s[..cut];
        if (!Version.TryParse(s, out var v)) return null;
        return new Version(v.Major, v.Minor, Math.Max(0, v.Build));
    }

    public static int compare(string? a, string? b)
    {
        var x = parseVersion(a);
        var y = parseVersion(b);
        if (x is null) return y is null ? 0 : -1;
        if (y is null) return 1;
        return x.CompareTo(y);
    }
}

public static class WhatsNew
{
    public static bool shouldAutoShow(string? lastSeen, string current, bool upgradedInstall, IReadOnlyList<ChangelogEntry> entries)
    {
        var now = Changelog.parseVersion(current);
        if (now is null) return false;
        Version? seen = null;
        if (string.IsNullOrWhiteSpace(lastSeen))
        {
            if (!upgradedInstall) return false;
        }
        else
        {
            seen = Changelog.parseVersion(lastSeen);
            if (seen is null || now <= seen) return false;
        }
        return entries.Any(e => e.number is { } n && (seen is null || n > seen) && n <= now);
    }

    public static void markSeen()
    {
        UiSettings.current.lastSeenVersion = AppInfo.version;
        UiSettings.current.save();
    }
}
