using System.Collections;
using System.Globalization;
using System.Windows;
using System.Windows.Markup;
using Lance.Core;

namespace Lance.Services;

public static class Loc
{
    public const string english = "en";
    public const string portuguese = "pt-BR";
    public static readonly IReadOnlyList<(string tag, string name)> languages = [(english, "English"), (portuguese, "Português (Brasil)")];

    static readonly object gate = new();
    static readonly HashSet<string> missing = new(StringComparer.Ordinal);
    static ResourceDictionary? active;
    static Dictionary<string, string>? table;

    public static string language { get; private set; } = english;
    public static CultureInfo culture { get; private set; } = CultureInfo.GetCultureInfo("en-US");
    public static event Action? changed;

    public static string normalize(string? tag) => tag is not null && tag.Trim().StartsWith("pt", StringComparison.OrdinalIgnoreCase) ? portuguese : english;
    public static string nameOf(string? tag) => languages.First(l => l.tag == normalize(tag)).name;
    public static CultureInfo cultureFor(string? tag) => CultureInfo.GetCultureInfo(normalize(tag) == portuguese ? "pt-BR" : "en-US");
    public static Uri sourceFor(string tag) => new($"/Lance;component/Strings/{normalize(tag)}.xaml", UriKind.Relative);

    public static ResourceDictionary load(string tag) => (ResourceDictionary)Application.LoadComponent(sourceFor(tag));

    public static Dictionary<string, string> flatten(ResourceDictionary dict)
    {
        var map = new Dictionary<string, string>(StringComparer.Ordinal);
        foreach (DictionaryEntry e in dict)
        {
            if (e.Key is string k && e.Value is string v) map[k] = v;
        }
        return map;
    }

    public static void apply(string? tag)
    {
        var lang = normalize(tag);
        var app = Application.Current;
        if (lang == language && active is not null && (app is null || app.Resources.MergedDictionaries.Contains(active))) return;
        var dict = load(lang);
        var map = flatten(dict);
        if (app is not null)
        {
            if (active is not null) app.Resources.MergedDictionaries.Remove(active);
            app.Resources.MergedDictionaries.Insert(0, dict);
        }
        lock (gate)
        {
            active = dict;
            table = map;
        }
        language = lang;
        culture = cultureFor(lang);
        CultureInfo.DefaultThreadCurrentCulture = culture;
        CultureInfo.DefaultThreadCurrentUICulture = culture;
        Thread.CurrentThread.CurrentCulture = culture;
        Thread.CurrentThread.CurrentUICulture = culture;
        if (app is not null)
        {
            var xml = XmlLanguage.GetLanguage(culture.IetfLanguageTag);
            foreach (Window w in app.Windows) w.Language = xml;
        }
        if (app is not null && UiSettings.current.language != lang)
        {
            UiSettings.current.language = lang;
            UiSettings.current.save();
        }
        changed?.Invoke();
    }

    static Dictionary<string, string> current()
    {
        lock (gate)
        {
            if (table is not null) return table;
        }
        var map = flatten(load(language));
        lock (gate)
        {
            table ??= map;
            return table;
        }
    }

    public static bool has(string key)
    {
        try { return current().ContainsKey(key); }
        catch (Exception) { return false; }
    }

    public static string t(string key)
    {
        string? value = null;
        try { current().TryGetValue(key, out value); }
        catch (Exception ex) { Log.write("loc: " + ex.Message); }
        if (value is not null) return value;
        lock (gate)
        {
            if (missing.Add(key)) Log.write("loc: falta " + key);
        }
        return key;
    }

    public static string f(string key, params object?[] args)
    {
        var template = t(key);
        try { return string.Format(culture, template, args); }
        catch (FormatException) { return template; }
    }

    public static string plural(string key, long n) => f(key + (n == 1 ? ".one" : ".other"), n);

    public static string core(string? code, IReadOnlyList<string>? args, string message)
    {
        if (string.IsNullOrEmpty(code) || !has("core." + code)) return message;
        try { return string.Format(culture, t("core." + code), (args ?? []).Cast<object?>().ToArray()); }
        catch (FormatException) { return message; }
    }

    public static string error(Exception ex) => ex is CoreException ce ? core(ce.code, ce.args, ce.Message) : ex.Message;
}
