using System.IO;
using System.Text.RegularExpressions;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Documents;
using System.Windows.Media;
using Lance.Core;
using Lance.Models;
using Lance.Services;
using Lance.ViewModels;
using static Lance.RenderScreens;

namespace Lance;

public static partial class SelfTests
{
    static readonly Regex holePattern = new(@"\{(\d+)[^}]*\}");
    static readonly Regex keyShape = new(@"^[a-z][A-Za-z0-9]*(\.[A-Za-z0-9]+)+\.?$");
    static readonly Regex keyLiteral = new("\"([a-z][A-Za-z0-9]*(?:\\.[A-Za-z0-9]+)+\\.?)\"");
    static readonly Regex locCall = new("Loc\\.(t|f|plural)\\(\"([^\"]+)\"");
    static readonly Regex dynamicResource = new(@"DynamicResource\s+([\w.]+)");
    static readonly Regex xamlAttribute = new("\\b(Text|Content|ToolTip|Title|Header|PlaceholderText|header|description|OnContent|OffContent)=\"([^\"]*)\"");
    static readonly Regex xamlInner = new(@"<(?:\w+:)?(TextBlock|Run|Button|Label|Hyperlink|ComboBoxItem|MenuItem|CheckBox|RadioButton)\b[^>]*?(?<!/)>([^<]*)<");
    static readonly Regex portugueseWords = new(@"[ãõçáéíóúâêôàÃÕÇÁÉÍÓÚÂÊÔÀ]|\b(não|você|clipe|clipes|gravação|gravações|gravar|gravando|configurações|salvar|abrir|pasta|atalho|atalhos|voz|idioma|faixa|faixas|sair|fechar)\b", RegexOptions.IgnoreCase);
    static readonly Regex englishWords = new(@"\b(the|and|recording|recordings|settings|save|open|folder|shortcut|shortcuts|voice|language|clips|track|tracks|close|quit|default)\b", RegexOptions.IgnoreCase);
    static readonly Regex quotedOrPath = new("“[^”]*”|\"[^\"]*\"|[A-Za-z]:\\\\\\S*");
    static readonly string[] xamlAllowed = ["Lance", "FFmpeg", "Lance Core", "HEVC", "H.264", "AV1", "Discord", "—", "+", "I", "O", "•"];
    static readonly string[] devOnly = ["SelfTests.cs", "SelfTestsI18n.cs", "RenderScreens.cs", "RenderReal.cs", "ShellShots.cs"];
    static readonly string[] properNouns = ["Português (Brasil)", "English", "Lance Core", "Windows Graphics Capture", "Desktop Duplication", "Counter-Strike 2"];

    static HashSet<string> holes(string text) => holePattern.Matches(text).Select(m => m.Groups[1].Value).ToHashSet();

    static Task stringParity()
    {
        var en = Loc.flatten(Loc.load(Loc.english));
        var pt = Loc.flatten(Loc.load(Loc.portuguese));
        var onlyEn = en.Keys.Except(pt.Keys).ToList();
        var onlyPt = pt.Keys.Except(en.Keys).ToList();
        check("idioma: en e pt-BR têm as mesmas chaves", onlyEn.Count == 0 && onlyPt.Count == 0 && en.Count > 400, $"{en.Count} chaves; só en [{string.Join(", ", onlyEn)}]; só pt [{string.Join(", ", onlyPt)}]");
        var empty = en.Concat(pt).Where(p => string.IsNullOrWhiteSpace(p.Value)).Select(p => p.Key).Distinct().ToList();
        check("idioma: nenhum texto vazio", empty.Count == 0, string.Join(", ", empty));
        var mismatched = en.Keys.Intersect(pt.Keys).Where(k => !holes(en[k]).SetEquals(holes(pt[k]))).ToList();
        var broken = new List<string>();
        var filler = Enumerable.Repeat<object?>("x", 10).ToArray();
        foreach (var (key, value) in en.Select(p => ("en:" + p.Key, p.Value)).Concat(pt.Select(p => ("pt:" + p.Key, p.Value))))
        {
            try { string.Format(Loc.culture, value, filler); }
            catch (FormatException) { broken.Add(key); }
        }
        check("idioma: mesmos marcadores {n} nos dois idiomas e formatos válidos", mismatched.Count == 0 && broken.Count == 0, $"diferentes [{string.Join(", ", mismatched)}]; inválidos [{string.Join(", ", broken)}]");
        var plurals = en.Keys.Where(k => k.EndsWith(".one") || k.EndsWith(".other")).Select(k => k[..k.LastIndexOf('.')]).Distinct().ToList();
        var halves = plurals.Where(p => !en.ContainsKey(p + ".one") || !en.ContainsKey(p + ".other")).ToList();
        var months = en["format.monthsShort"].Split(',').Length == 12 && pt["format.monthsShort"].Split(',').Length == 12;
        check("idioma: plurais com .one e .other e 12 meses", plurals.Count > 0 && halves.Count == 0 && months, $"{plurals.Count} plurais; incompletos [{string.Join(", ", halves)}]");
        return Task.CompletedTask;
    }

    static Task keyUsage()
    {
        var root = DevPaths.list("LanceDevRepoRoot").FirstOrDefault();
        var src = root is null ? null : Path.Combine(root, "ui", "Lance");
        if (src is null || !Directory.Exists(src))
        {
            check("idioma: código-fonte encontrado para conferir as chaves", false, src);
            return Task.CompletedTask;
        }
        var keys = Loc.flatten(Loc.load(Loc.english));
        var prefixes = keys.Keys.Select(k => k.Split('.')[0]).ToHashSet();
        var sep = Path.DirectorySeparatorChar;
        var files = Directory.EnumerateFiles(src, "*.*", SearchOption.AllDirectories).Where(f => f.EndsWith(".cs") || f.EndsWith(".xaml")).Where(f => !f.Contains($"{sep}bin{sep}") && !f.Contains($"{sep}obj{sep}") && !f.Contains($"{sep}Strings{sep}") && !devOnly.Contains(Path.GetFileName(f))).ToList();
        var missing = new SortedSet<string>();
        var literals = new SortedSet<string>();
        var used = new HashSet<string>();
        bool exists(string k) => keys.ContainsKey(k) || keys.ContainsKey(k + ".one") && keys.ContainsKey(k + ".other");
        foreach (var file in files)
        {
            var text = File.ReadAllText(file);
            var name = Path.GetRelativePath(src, file);
            foreach (Match m in dynamicResource.Matches(text))
            {
                var k = m.Groups[1].Value;
                if (!keyShape.IsMatch(k)) continue;
                used.Add(k);
                if (!keys.ContainsKey(k)) missing.Add($"{name}: {k}");
            }
            foreach (Match m in locCall.Matches(text))
            {
                var k = m.Groups[2].Value;
                used.Add(k);
                if (!exists(k)) missing.Add($"{name}: {k}");
            }
            foreach (Match m in keyLiteral.Matches(text))
            {
                var k = m.Groups[1].Value;
                if (!prefixes.Contains(k.Split('.')[0])) continue;
                used.Add(k);
                if (k.EndsWith('.') || exists(k) || k.StartsWith("voice.reason.") || keys.Keys.Any(x => x.StartsWith(k + "."))) continue;
                missing.Add($"{name}: {k}");
            }
            if (!file.EndsWith(".xaml")) continue;
            foreach (Match m in xamlAttribute.Matches(text))
            {
                var v = m.Groups[2].Value;
                if (v.StartsWith('{') || !v.Any(char.IsLetter) || xamlAllowed.Contains(v.Trim())) continue;
                literals.Add($"{name}: {m.Groups[1].Value}=\"{v}\"");
            }
            foreach (Match m in xamlInner.Matches(text))
            {
                var v = m.Groups[2].Value.Trim();
                if (!v.Any(char.IsLetter) || xamlAllowed.Contains(v)) continue;
                literals.Add($"{name}: <{m.Groups[1].Value}>{(v.Length > 40 ? v[..40] + "…" : v)}");
            }
        }
        check("idioma: toda chave usada no código existe", missing.Count == 0 && files.Count > 30, $"{files.Count} arquivos; faltando [{string.Join("; ", missing)}]");
        check("idioma: nenhum texto fixo nos XAML", literals.Count == 0, string.Join("; ", literals));
        bool covered(string k) => used.Contains(k) || used.Any(u => u.EndsWith('.') ? k.StartsWith(u) : k.StartsWith(u + "."));
        var unused = keys.Keys.Where(k => !k.StartsWith("core.") && !covered(k)).OrderBy(k => k).ToList();
        check("idioma: nenhuma chave sobrando no dicionário", unused.Count == 0, string.Join(", ", unused));
        return Task.CompletedTask;
    }

    static async Task useLanguage(ShellViewModel shell, string language)
    {
        shell.setLanguage(language);
        await until(() => !shell.settings.hasPendingSave, 10);
        await settle(400);
    }

    static async Task formats(ShellViewModel shell)
    {
        var today = DateTime.Today;
        var month = today.Month >= 7 ? 2 : 10;
        var sameYear = new DateTime(today.Year, month, 5, 9, 30, 0);
        var otherYear = new DateTime(2024, 3, 7, 18, 2, 0);
        var cases = new (string lang, string[] expected)[]
        {
            (Loc.english, ["1 second", "30 seconds", "1 minute", "1 minute and 30 s", "2 minutes", "Today, 14:05", "Yesterday, 09:00", (month == 2 ? "Feb" : "Oct") + " 5, 09:30", "Mar 7, 2024, 18:02", "1.5 KB", "5.0 GB", "0.0 dB", Format.minus + "3.2 dB", "0:01.50", "50%", "1 audio track", "2 audio tracks"]),
            (Loc.portuguese, ["1 segundo", "30 segundos", "1 minuto", "1 minuto e 30 s", "2 minutos", "Hoje, 14:05", "Ontem, 09:00", "5 de " + (month == 2 ? "fev." : "out.") + ", 09:30", "7 de mar. de 2024, 18:02", "1,5 KB", "5,0 GB", "0,0 dB", Format.minus + "3,2 dB", "0:01,50", "50%", "1 faixa de áudio", "2 faixas de áudio"])
        };
        try
        {
            foreach (var (lang, expected) in cases)
            {
                await useLanguage(shell, lang);
                string[] got = [Format.spanLong(1), Format.spanLong(30), Format.spanLong(60), Format.spanLong(90), Format.spanLong(120), Format.friendlyDate(today.AddHours(14).AddMinutes(5)), Format.friendlyDate(today.AddDays(-1).AddHours(9)), Format.friendlyDate(sameYear), Format.friendlyDate(otherYear), Format.size(1536), Format.size(5L * 1024 * 1024 * 1024), Format.db(0), Format.db(-3.24), Format.precise(1.5), Format.percent("50"), Loc.plural("plural.audioTrack", 1), Loc.plural("plural.audioTrack", 2)];
                var wrong = got.Zip(expected).Where(p => p.First != p.Second).Select(p => $"'{p.First}' em vez de '{p.Second}'").ToList();
                check($"idioma: números, datas e durações em {lang}", Loc.language == lang && wrong.Count == 0, wrong.Count == 0 ? string.Join(" | ", got) : string.Join("; ", wrong));
            }
        }
        finally
        {
            await useLanguage(shell, Loc.english);
        }
    }

    static Task legacyFolders(string work)
    {
        var root = Directory.CreateDirectory(Path.Combine(work, "legacy")).FullName;
        var fresh = Paths.legacy(root, "Gravacoes", "Recordings");
        Directory.CreateDirectory(Path.Combine(root, "Gravacoes"));
        var old = Paths.legacy(root, "Gravacoes", "Recordings");
        File.WriteAllText(Path.Combine(root, "Exportados"), "file");
        var notFolder = Paths.legacy(root, "Exportados", "Exports");
        var config = new Config();
        config.output.clipsDirectory = root;
        var exports = Paths.exportsDirectory(config);
        check("idioma: pasta antiga Gravacoes continua em uso; sem ela, Recordings e Exports", fresh == Path.Combine(root, "Recordings") && old == Path.Combine(root, "Gravacoes") && notFolder == Path.Combine(root, "Exports") && exports == notFolder, $"{Path.GetFileName(fresh)}, {Path.GetFileName(old)}, {Path.GetFileName(notFolder)}, {Path.GetFileName(exports)}");
        var recordings = Path.Combine(root, "Recordings");
        var under = Paths.isUnder(Path.Combine(recordings, "a.mkv"), recordings) && Paths.isUnder(Path.Combine(root, "RECORDINGS", "x", "a.mkv"), recordings + Path.DirectorySeparatorChar);
        var outside = !Paths.isUnder(Path.Combine(root, "Recordings2", "a.mkv"), recordings) && !Paths.isUnder(Path.Combine(root, "a.mkv"), recordings) && !Paths.isUnder("", recordings);
        check("idioma: gravação é reconhecida pela pasta inteira, não pelo nome", under && outside);
        return Task.CompletedTask;
    }

    static void collect(DependencyObject node, string where, List<(string where, string text)> list)
    {
        void add(string? text)
        {
            if (!string.IsNullOrWhiteSpace(text)) list.Add((where, text));
        }
        if (node is TextBlock tb)
        {
            add(tb.Text);
            foreach (var run in tb.Inlines.OfType<Run>()) add(run.Text);
        }
        if (node is FrameworkElement fe)
        {
            if (fe.ToolTip is string tip) add(tip);
            if (fe.GetType().GetProperty("PlaceholderText")?.GetValue(fe) is string placeholder) add(placeholder);
        }
        if (node is ContentControl { Content: string content }) add(content);
        if (node is HeaderedContentControl { Header: string header }) add(header);
        if (node is Window w) add(w.Title);
        var n = VisualTreeHelper.GetChildrenCount(node);
        for (var i = 0; i < n; i++) collect(VisualTreeHelper.GetChild(node, i), where, list);
    }

    static async Task snap(ShellViewModel shell, MainWindow window, string where, List<(string where, string text)> list)
    {
        foreach (var t in shell.toasts.ToList()) t.dismiss?.Execute(null);
        await settle(250);
        window.rootElement.UpdateLayout();
        collect(window, where, list);
    }

    static async Task<List<(string where, string text)>> screens(ShellViewModel shell, MainWindow window, string? clip)
    {
        var list = new List<(string where, string text)>();
        var s = shell.settings;
        shell.navigate(shell.home);
        await settle(500);
        await snap(shell, window, "Início", list);
        shell.navigate(shell.clips);
        await settle(500);
        await snap(shell, window, "Clipes", list);
        shell.navigate(shell.editor);
        await settle(400);
        await snap(shell, window, "Editor", list);
        shell.navigate(s);
        await until(() => s.hasConfig, 5);
        foreach (var section in s.sections.ToList())
        {
            section.isChecked = true;
            await settle(500);
            if (s.voice is { } v)
            {
                v.testing = false;
                v.heard.Clear();
            }
            await snap(shell, window, "Configurações/" + section.value, list);
        }
        _ = shell.showDialog(new RenameDialogVm("Lance_2026-12-01_10-00-00"));
        await settle(300);
        await snap(shell, window, "Renomear", list);
        shell.dialog?.close(false);
        if (clip is not null && File.Exists(clip))
        {
            var media = await MediaProbe.probe(clip);
            _ = shell.showDialog(new ExportDialogVm(Exporter.fromClip(clip, media, null, ExportPreset.Original, "")));
            await settle(500);
            await snap(shell, window, "Exportar", list);
            shell.dialog?.close(false);
        }
        s.section = SettingsSection.Voice;
        await settle(300);
        if (s.voice?.words.FirstOrDefault() is { } word)
        {
            _ = s.voice.calibrate(word);
            await settle(400);
            await snap(shell, window, "Calibrar", list);
            shell.dialog?.close(false);
            await settle(200);
        }
        _ = shell.showDialog(new AppPickerVm(shell.core));
        await settle(700);
        await snap(shell, window, "Adicionar app", list);
        shell.dialog?.close(false);
        await settle(200);
        shell.openWhatsNew();
        await settle(500);
        await snap(shell, window, "Novidades", list);
        shell.dialog?.close(false);
        await settle(200);
        foreach (var recording in new[] { false, true })
        {
            _ = shell.showClosePrompt(new CloseDialogVm(recording));
            await settle(300);
            await snap(shell, window, recording ? "Fechar gravando" : "Fechar", list);
            shell.closePrompt?.close(false);
            await settle(200);
        }
        shell.navigate(shell.home);
        await settle(200);
        return list;
    }

    static List<string> dataNames(ShellViewModel shell, MockCore mock)
    {
        var c = mock.currentConfig;
        var names = new List<string> { c.output.clipsDirectory, c.output.recordingsDirectory, Paths.exportsDirectory(c), UiSettings.current.exportDirectory, "Recordings", "Exports", "Gravacoes", "Exportados" };
        names.AddRange(c.audio.tracks.Select(t => t.name));
        names.AddRange(c.voice.wakeWords.SelectMany(w => w.aliases.Concat(w.aliasesEn).Append(w.word)));
        names.AddRange(shell.clips.items.Select(i => i.title));
        names.AddRange(properNouns);
        var profile = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
        names.AddRange(names.Where(n => n.StartsWith(profile, StringComparison.OrdinalIgnoreCase)).Select(n => n.Replace(profile, "%USERPROFILE%")).ToList());
        return names.Where(n => n.Length > 0).OrderByDescending(n => n.Length).ToList();
    }

    static List<string> leaks(List<(string where, string text)> texts, Regex detector, List<string> names)
    {
        var bad = new List<string>();
        foreach (var (where, text) in texts)
        {
            var clean = text;
            foreach (var n in names) clean = clean.Replace(n, " ", StringComparison.OrdinalIgnoreCase);
            clean = quotedOrPath.Replace(clean, " ");
            if (detector.IsMatch(clean)) bad.Add($"{where}: “{text}”");
        }
        return bad.Distinct().ToList();
    }

    static async Task liveSwitch(ShellViewModel shell, MainWindow window, string? clip)
    {
        var s = shell.settings;
        var mock = (MockCore)shell.core;
        if (!window.IsVisible) window.Show();
        await settle(300);
        try
        {
            var en = await screens(shell, window, clip);
            var enLeaks = leaks(en, portugueseWords, dataNames(shell, mock));
            check("idioma: em inglês nenhuma tela ou diálogo mostra português", Loc.language == Loc.english && en.Count > 200 && enLeaks.Count == 0, $"{en.Count} textos; " + string.Join("; ", enLeaks.Take(25)));

            shell.navigate(s);
            s.section = SettingsSection.General;
            await settle(300);
            var prompt = new CloseDialogVm(false);
            _ = shell.showClosePrompt(prompt);
            await settle(300);
            s.prefs.selectedLanguage = s.prefs.languages.First(l => l.tag == Loc.portuguese);
            await until(() => !s.hasPendingSave, 10);
            await settle(500);
            var open = new List<(string where, string text)>();
            await snap(shell, window, "Fechar aberto durante a troca", open);
            shell.closePrompt?.close(false);
            await settle(200);
            var openLeaks = leaks(open, englishWords, dataNames(shell, mock));
            var nav = string.Join(", ", shell.navItems.Select(n => n.title));
            var stored = uiJson("language");
            var c = mock.currentConfig;
            check("idioma: seletor troca na hora e grava no core e no ui.json", Loc.language == Loc.portuguese && nav == "Início, Clipes, Editor, Configurações" && s.sections[0].label == "Vídeo" && Format.precise(1.5).Contains(',') && c.general.language == Loc.portuguese && UiSettings.current.language == Loc.portuguese && stored == Loc.portuguese && window.Language.IetfLanguageTag.Equals("pt-BR", StringComparison.OrdinalIgnoreCase) && openLeaks.Count == 0, $"menu [{nav}], seção {s.sections[0].label}, core {c.general.language}, ui.json {stored}, janela {window.Language.IetfLanguageTag}; {string.Join("; ", openLeaks)}");

            var pt = await screens(shell, window, clip);
            var ptLeaks = leaks(pt, englishWords, dataNames(shell, mock));
            check("idioma: em português nenhuma tela ou diálogo mostra inglês", Loc.language == Loc.portuguese && pt.Count > 200 && ptLeaks.Count == 0, $"{pt.Count} textos; " + string.Join("; ", ptLeaks.Take(25)));

            await useLanguage(shell, Loc.english);
            var back = await screens(shell, window, clip);
            var backLeaks = leaks(back, portugueseWords, dataNames(shell, mock));
            check("idioma: volta ao inglês sem sobras do português", Loc.language == Loc.english && mock.currentConfig.general.language == Loc.english && backLeaks.Count == 0, $"{back.Count} textos; " + string.Join("; ", backLeaks.Take(25)));
        }
        finally
        {
            if (Loc.language != Loc.english) await useLanguage(shell, Loc.english);
        }
    }

    static async Task voiceLanguage(ShellViewModel shell)
    {
        var s = shell.settings;
        var mock = (MockCore)shell.core;
        shell.navigate(s);
        s.section = SettingsSection.Voice;
        await settle(300);
        var v = s.voice!;
        var wake = VoiceLanguage.wakeOf(mock.currentConfig);
        try
        {
            var follows = v.selectedLanguage.tag == "" && v.language == Loc.english && v.examples[0] == Loc.f("voice.examples.en.lastTwo", wake) && v.languageOptions[0].name == Loc.f("voice.language.followApp", "English");
            v.selectedLanguage = v.languageOptions.First(o => o.tag == Loc.portuguese);
            await until(() => !s.hasPendingSave, 10);
            await settle(400);
            v = s.voice!;
            var c = mock.currentConfig;
            var examples = v.examples[0] == Loc.f("voice.examples.pt.lastTwo", wake) && v.examples.All(e => !englishWords.IsMatch(e.Replace(Loc.f("voice.examples.saves", Format.spanLong(c.voice.defaultClipSeconds)), "")));
            var aliases = v.words.FirstOrDefault()?.aliases is { } a && a.SequenceEqual(c.voice.wakeWords[0].aliases);
            var hint = shell.home.voiceHint.Contains(Loc.f("voice.examples.pt.lastTwo", wake)) && shell.home.voiceHint.StartsWith(Loc.t("home.voice.hint")[..3]);
            check("idioma: voz em português com o app em inglês", follows && examples && aliases && hint && c.voice.language == Loc.portuguese && c.general.language == Loc.english && Loc.language == Loc.english, $"exemplo '{v.examples[0]}', dica '{shell.home.voiceHint}', voz {c.voice.language}, app {c.general.language}");
        }
        finally
        {
            v = s.voice!;
            v.selectedLanguage = v.languageOptions[0];
            await until(() => !s.hasPendingSave, 10);
            await settle(300);
        }
        check("idioma: voz volta a seguir o app", mock.currentConfig.voice.language == "" && VoiceLanguage.effective(mock.currentConfig) == Loc.english, $"'{mock.currentConfig.voice.language}'");
    }

    static async Task revertAfterSave(ShellViewModel shell)
    {
        var s = shell.settings;
        var mock = (MockCore)shell.core;
        var before = s.general!.playSounds;
        s.general.playSounds = !before;
        s.saveNow();
        await until(() => !s.hasPendingSave, 10);
        await settle(200);
        s.general!.playSounds = before;
        s.saveNow();
        await until(() => !s.hasPendingSave, 10);
        await settle(300);
        check("desfazer uma opção logo depois de salvar não volta atrás com o eco do próprio salvamento", mock.currentConfig.general.playSounds == before && s.general!.playSounds == before, $"core {mock.currentConfig.general.playSounds}, tela {s.general!.playSounds}, esperado {before}");
    }

    static async Task coreErrors(ShellViewModel shell)
    {
        var s = shell.settings;
        var mock = (MockCore)shell.core;
        foreach (var t in shell.toasts.ToList()) t.dismiss?.Execute(null);
        mock.raiseError(new CoreError("Capture stopped for a test", "test.unknownCode", []));
        await until(() => shell.toasts.Any(t => t.message == "Capture stopped for a test"), 3);
        check("idioma: erro do core sem chave mostra a mensagem do core", shell.toasts.Any(t => t.isError && t.message == "Capture stopped for a test"));

        shell.navigate(s);
        s.section = SettingsSection.Hotkeys;
        await settle(300);
        var combo = "Ctrl+Alt+F13";
        var target = HotkeysVm.normalize(combo);
        HotkeyVm? find() => s.hotkeys?.bindings.FirstOrDefault(b => HotkeysVm.normalize(b.keys).Equals(target, StringComparison.OrdinalIgnoreCase));
        var first = s.hotkeys!.bindings[0];
        var before = first.keys;
        try
        {
            first.keys = combo;
            await until(() => !s.hasPendingSave, 10);
            await settle(400);
            mock.raiseError(new CoreError("O atalho Ctrl+Alt+F13 já está em uso por outro programa", "hotkey.inUse", [combo]));
            await settle(400);
            var expectedEn = Loc.f("core.hotkey.inUse", combo);
            var b = find();
            var marked = b?.coreWarning?.code == "hotkey.inUse" && b.warningIsError && b.warning == expectedEn;
            var toast = shell.toasts.Any(t => t.message == expectedEn);
            await useLanguage(shell, Loc.portuguese);
            var expectedPt = Loc.f("core.hotkey.inUse", combo);
            var b2 = find();
            var follows = b2?.coreWarning?.code == "hotkey.inUse" && b2.warning == expectedPt && expectedPt != expectedEn;
            check("idioma: hotkey.inUse marca o atalho pelo código e segue o idioma do app", marked && toast && follows, $"en '{b?.warning}', pt '{b2?.warning}'");
        }
        finally
        {
            await useLanguage(shell, Loc.english);
            if (find() is { } b) b.keys = before;
            await until(() => !s.hasPendingSave, 10);
            await settle(300);
        }

        s.section = SettingsSection.Voice;
        await settle(200);
        var v = s.voice!;
        v.testing = true;
        try
        {
            mock.raiseHeard(new VoiceHeard { text = "jarvis clip that zq", confidence = 0.9f, accepted = false, command = "clip:60", reason = "modo de teste", reasonCode = "testMode" });
            mock.raiseHeard(new VoiceHeard { text = "jarvis clip that zr", confidence = 0.9f, accepted = false, command = "clipDefault", reason = "test mode", reasonCode = "voice.reason.testMode" });
            mock.raiseHeard(new VoiceHeard { text = "clip that zs", confidence = 0.9f, accepted = false, reason = "no wake word", reasonCode = "voice.reason.noWake" });
            await settle(400);
            var rows = v.heard.Where(h => h.text.StartsWith("jarvis clip that z")).ToList();
            var ignored = v.heard.FirstOrDefault(h => h.text == "clip that zs");
            check("idioma: modo de teste conta como entendido pelo código", rows.Count == 2 && rows.All(r => r.accepted && !r.detail.Contains("modo de teste")) && ignored is { accepted: false }, string.Join(" | ", v.heard.Select(h => $"{h.text}: {h.detail} ({h.accepted})")));
        }
        finally
        {
            v.testing = false;
        }
    }
}
