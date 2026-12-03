using Lance.Models;

namespace Lance.Services;

public static class VoiceLanguage
{
    public static string effective(Config? c) => c is null ? Loc.language : Loc.normalize(string.IsNullOrWhiteSpace(c.voice.language) ? c.general.language : c.voice.language);

    public static string prefix(string language) => Loc.normalize(language) == Loc.portuguese ? "voice.examples.pt." : "voice.examples.en.";

    public static string phrase(string language, string name, params object?[] args) => Loc.f(prefix(language) + name, args);

    public static string wakeOf(Config? c) => c?.voice.wakeWords.FirstOrDefault()?.word is { Length: > 0 } w ? w : "Jarvis";

    public static List<string> examples(Config c)
    {
        var lang = effective(c);
        var wake = wakeOf(c);
        var saves = Loc.f("voice.examples.saves", Format.spanLong(c.voice.defaultClipSeconds));
        return
        [
            phrase(lang, "lastTwo", wake),
            phrase(lang, "lastThirty", wake),
            phrase(lang, "that", wake) + " " + saves,
            phrase(lang, "extra", wake),
            phrase(lang, "startRecording", wake),
            phrase(lang, "stopRecording", wake)
        ];
    }

    public static string hint(Config c) => Loc.f("home.voice.hint", phrase(effective(c), "lastTwo", wakeOf(c)));
}
