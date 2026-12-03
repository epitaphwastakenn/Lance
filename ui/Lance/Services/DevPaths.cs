using System.Reflection;

namespace Lance.Services;

public static class DevPaths
{
    static readonly Dictionary<string, string> values = load();

    static Dictionary<string, string> load()
    {
        var map = new Dictionary<string, string>(StringComparer.Ordinal);
        try
        {
            foreach (var a in typeof(DevPaths).Assembly.GetCustomAttributes<AssemblyMetadataAttribute>())
            {
                if (a.Key.StartsWith("LanceDev", StringComparison.Ordinal) && !string.IsNullOrWhiteSpace(a.Value)) map[a.Key] = a.Value;
            }
        }
        catch (Exception)
        {
        }
        return map;
    }

    public static bool enabled => values.Count > 0;

    public static IEnumerable<string> list(string key) => values.TryGetValue(key, out var v) ? v.Split(';', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries) : [];
}
