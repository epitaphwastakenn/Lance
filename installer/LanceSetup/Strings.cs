using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Windows;
using System.Xml;

namespace LanceSetup
{
    public static class T
    {
        public const string en = "en";
        public const string pt = "pt-BR";
        const string xamlNamespace = "http://schemas.microsoft.com/winfx/2006/xaml";
        static readonly Dictionary<string, Dictionary<string, string>> tables = new Dictionary<string, Dictionary<string, string>>();

        public static string lang { get; private set; } = en;
        public static CultureInfo culture => cultureOf(lang);
        public static CultureInfo cultureOf(string tag) => tag == pt ? SetupInfo.ptBr : SetupInfo.enUs;

        public static void apply(string tag) => lang = Lang.normalize(tag);

        public static Dictionary<string, string> table(string tag)
        {
            lock (tables)
            {
                if (!tables.TryGetValue(tag, out var map))
                {
                    map = load(tag);
                    tables[tag] = map;
                }
                return map;
            }
        }

        static Dictionary<string, string> load(string tag)
        {
            var map = new Dictionary<string, string>(StringComparer.Ordinal);
            try
            {
                using (var stream = typeof(T).Assembly.GetManifestResourceStream("LanceSetup.Strings." + tag + ".xaml"))
                {
                    if (stream == null)
                    {
                        Log.write("textos " + tag + " não encontrados no instalador");
                        return map;
                    }
                    var doc = new XmlDocument();
                    doc.Load(stream);
                    foreach (var e in doc.DocumentElement.ChildNodes.OfType<XmlElement>())
                    {
                        var key = e.GetAttribute("Key", xamlNamespace);
                        if (key.Length > 0) map[key] = e.InnerText;
                    }
                }
            }
            catch (Exception ex)
            {
                Log.error("lendo os textos " + tag, ex);
            }
            return map;
        }

        public static string tIn(string tag, string key)
        {
            if (table(tag).TryGetValue(key, out var value)) return value;
            return table(en).TryGetValue(key, out var fallback) ? fallback : key;
        }

        public static string fIn(string tag, string key, params object[] args)
        {
            var text = tIn(tag, key);
            try { return string.Format(cultureOf(tag), text, args); }
            catch (FormatException) { return text; }
        }

        public static string t(string key) => tIn(lang, key);

        public static string f(string key, params object[] args) => fIn(lang, key, args);

        public static ResourceDictionary dictionary()
        {
            var d = new ResourceDictionary();
            foreach (var pair in table(lang)) d[pair.Key] = pair.Value;
            return d;
        }
    }

    public sealed class Msg
    {
        readonly string key;
        readonly object[] args;
        readonly Msg[] parts;
        readonly string literal;

        public Msg(string key, params object[] args)
        {
            this.key = key;
            this.args = args ?? new object[0];
        }

        Msg(Msg[] parts, string literal, bool composite)
        {
            this.parts = composite ? parts : null;
            this.literal = literal;
            args = new object[0];
        }

        public static Msg join(params Msg[] parts) => new Msg(parts.Where(p => p != null).ToArray(), " ", true);

        public static Msg lines(params Msg[] parts) => new Msg(parts.Where(p => p != null).ToArray(), "\n\n", true);

        public static Msg raw(string text) => new Msg(null, text ?? "", false);

        public string text(string tag)
        {
            if (parts != null) return string.Join(literal, parts.Select(p => p.text(tag)).Where(s => s.Length > 0));
            if (key == null) return literal ?? "";
            return T.fIn(tag, key, args.Select(a => a is Msg m ? m.text(tag) : a).ToArray());
        }

        public override string ToString() => text(T.lang);
    }

    public static class Lang
    {
        public static string normalize(string tag) => tag != null && tag.Trim().StartsWith("pt", StringComparison.OrdinalIgnoreCase) ? T.pt : T.en;

        public static bool known(string tag)
        {
            var t = (tag ?? "").Trim().ToLowerInvariant();
            return t == "en" || t == "en-us" || t == "pt" || t == "pt-br";
        }

        public static string detect()
        {
            if (TestMode.valid)
            {
                var data = DataPaths.resolve();
                if (data.configVersion >= 2 && !string.IsNullOrWhiteSpace(data.language))
                {
                    Log.write("idioma da configuração do Lance: " + data.language);
                    return normalize(data.language);
                }
            }
            var ui = CultureInfo.CurrentUICulture.Name;
            Log.write("idioma do Windows: " + ui);
            return ui.StartsWith("pt", StringComparison.OrdinalIgnoreCase) ? T.pt : T.en;
        }
    }
}
