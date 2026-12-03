using System.Collections.ObjectModel;
using System.Windows.Input;
using Lance.Models;
using Lance.Services;

namespace Lance.ViewModels;

public sealed class WakeWordVm : Observable
{
    readonly VoiceSettingsVm owner;
    public readonly WakeWord word;

    public WakeWordVm(VoiceSettingsVm owner, WakeWord word)
    {
        this.owner = owner;
        this.word = word;
        calibrateCommand = new AsyncCommand(() => owner.calibrate(this));
        removeCommand = new Command(() => owner.remove(this), () => owner.words.Count > 1);
    }

    public ICommand calibrateCommand { get; }
    public ICommand removeCommand { get; }
    public string text => word.word;
    public List<string> aliases => word.aliasesFor(owner.language);
    public bool needsCalibration => aliases.Count == 0;
    public string aliasText => Loc.t(needsCalibration ? "voice.notCalibrated" : "voice.heardAs");

    public void refresh()
    {
        raise(nameof(aliases));
        raise(nameof(aliasText));
        raise(nameof(needsCalibration));
    }
}

public sealed class HeardVm
{
    public string text { get; init; } = "";
    public string detail { get; init; } = "";
    public bool accepted { get; init; }
    public string time { get; init; } = "";
}

public sealed class VoiceSettingsVm : Observable
{
    readonly SettingsViewModel owner;
    readonly Config c;
    bool syncing;

    public VoiceSettingsVm(SettingsViewModel owner, Config c)
    {
        this.owner = owner;
        this.c = c;
        foreach (var w in c.voice.wakeWords) words.Add(new WakeWordVm(this, w));
        var lengths = new List<int> { 30, 60, 120, 300 };
        if (c.voice.defaultClipSeconds > 0 && !lengths.Contains(c.voice.defaultClipSeconds)) lengths.Add(c.voice.defaultClipSeconds);
        lengths.Sort();
        defaultLength = new ChoiceGroup(lengths.Select(x => (Format.span(x), (object)x, (string?)null)), c.voice.defaultClipSeconds, x => { c.voice.defaultClipSeconds = (int)x; raise(nameof(examples)); owner.changed(); });
        languageOptions = [new LanguageOption("", Loc.f("voice.language.followApp", Loc.nameOf(c.general.language))), .. Loc.languages.Select(l => new LanguageOption(l.tag, l.name))];
        addWordCommand = new AsyncCommand(addWord, () => newWord.Trim().Length > 1);
        clearHeardCommand = new Command(() => heard.Clear());
    }

    public ObservableCollection<WakeWordVm> words { get; } = new();
    public ObservableCollection<HeardVm> heard { get; } = new();
    public ChoiceGroup defaultLength { get; }
    public ICommand addWordCommand { get; }
    public ICommand clearHeardCommand { get; }
    public string newWord { get; set => set(ref field, value); } = "";
    public string? wordMessage { get; set => set(ref field, value); }
    public List<LanguageOption> languageOptions { get; }
    public string language => VoiceLanguage.effective(c);
    public string defaultLengthText => Loc.f("voice.defaultLength.desc", VoiceLanguage.phrase(language, "short"));

    public LanguageOption selectedLanguage
    {
        get
        {
            var tag = string.IsNullOrWhiteSpace(c.voice.language) ? "" : Loc.normalize(c.voice.language);
            return languageOptions.First(o => o.tag == tag);
        }
        set
        {
            if (value is null || value.tag == selectedLanguage.tag) return;
            c.voice.language = value.tag;
            raise(nameof(selectedLanguage));
            raise(nameof(language));
            raise(nameof(examples));
            raise(nameof(defaultLengthText));
            foreach (var w in words) w.refresh();
            owner.changed();
        }
    }

    public void carryFrom(VoiceSettingsVm? previous)
    {
        if (previous is null) return;
        testOn = previous.testOn;
        lastTest = previous.lastTest;
        raise(nameof(testing));
    }

    public bool enabled
    {
        get => c.voice.enabled;
        set
        {
            if (c.voice.enabled == value) return;
            c.voice.enabled = value;
            raise(nameof(enabled));
            owner.changed();
        }
    }

    public double sensitivity
    {
        get => Math.Round(c.voice.sensitivity, 2);
        set
        {
            var v = (float)Math.Round(Math.Clamp(value, 0.3, 0.95), 2);
            if (Math.Abs(v - c.voice.sensitivity) < 0.001) return;
            c.voice.sensitivity = v;
            raise(nameof(sensitivity));
            raise(nameof(sensitivityText));
            owner.changed();
        }
    }

    public string sensitivityText => Loc.t(c.voice.sensitivity switch
    {
        < 0.45f => "voice.sensitivity.lenient",
        < 0.7f => "voice.sensitivity.balanced",
        _ => "voice.sensitivity.strict"
    }) + $" ({Format.number(c.voice.sensitivity, "0.00")})";

    public bool confirmationSound
    {
        get => c.voice.confirmationSound;
        set
        {
            if (c.voice.confirmationSound == value) return;
            c.voice.confirmationSound = value;
            raise(nameof(confirmationSound));
            owner.changed();
        }
    }

    public List<DeviceOption> micOptions { get; private set => set(ref field, value); } = [new DeviceOption { id = null, name = Loc.t("common.windowsDefault") }];

    public DeviceOption? selectedMic
    {
        get;
        set
        {
            if (value is null || !set(ref field, value) || syncing) return;
            c.voice.micDeviceId = value.id;
            owner.changed();
        }
    }

    public void setDevices(List<AudioDeviceInfo> devices)
    {
        syncing = true;
        var options = new List<DeviceOption> { new() { id = null, name = Loc.t("common.windowsDefault") } };
        options.AddRange(devices.Where(d => d.flow == DeviceFlow.Capture).Select(d => new DeviceOption { id = d.id, name = d.name }));
        micOptions = options;
        selectedMic = options.FirstOrDefault(o => o.id == c.voice.micDeviceId) ?? options[0];
        syncing = false;
    }

    public List<string> examples => VoiceLanguage.examples(c);

    bool testOn;

    public bool testing
    {
        get => testOn;
        set
        {
            if (testOn == value) return;
            testOn = value;
            raise(nameof(testing));
            lastTest = setTest(value);
        }
    }

    Task lastTest = Task.CompletedTask;

    public Task stopTest()
    {
        if (!testing) return Task.CompletedTask;
        testing = false;
        return lastTest;
    }

    async Task setTest(bool on)
    {
        try
        {
            await owner.core.voiceTest(on);
        }
        catch (Exception ex)
        {
            if (on) Toasts.error(Loc.error(ex));
        }
    }

    public void onHeard(VoiceHeard h)
    {
        if (!testing) return;
        var understood = h.accepted || h.command is not null && h.reasonCode is "voice.reason.testMode" or "testMode";
        var detail = understood ? Loc.f("voice.understood", Friendly.command(h.command)) : h.reason is { Length: > 0 } r ? char.ToUpper(r[0]) + r[1..] : Loc.t("voice.ignored");
        var confidence = Format.percent(Format.number(h.confidence * 100, "0"));
        heard.Insert(0, new HeardVm { text = h.text.Length > 0 ? h.text : Loc.t("voice.nothing"), detail = Loc.f("voice.confidence", detail, confidence), accepted = understood, time = DateTime.Now.ToString("HH:mm:ss") });
        while (heard.Count > 6) heard.RemoveAt(heard.Count - 1);
    }

    async Task addWord()
    {
        var w = newWord.Trim();
        if (words.Any(x => x.text.Equals(w, StringComparison.OrdinalIgnoreCase)))
        {
            wordMessage = Loc.t("voice.wordExists");
            return;
        }
        var aliases = new List<string>();
        try
        {
            var check = await owner.core.checkWords([w.ToLowerInvariant()]);
            if (check.known.Count > 0) aliases.Add(w.ToLowerInvariant());
        }
        catch (Exception)
        {
        }
        var ww = new WakeWord { word = w };
        setAliases(ww, language, aliases);
        c.voice.wakeWords.Add(ww);
        var vm = new WakeWordVm(this, ww);
        words.Add(vm);
        newWord = "";
        wordMessage = aliases.Count > 0 ? null : Loc.f("voice.unknownWord", w);
        owner.changed();
        if (aliases.Count == 0) await calibrate(vm);
    }

    public void remove(WakeWordVm vm)
    {
        if (words.Count <= 1) return;
        c.voice.wakeWords.Remove(vm.word);
        words.Remove(vm);
        owner.changed();
    }

    public async Task calibrate(WakeWordVm vm)
    {
        testing = false;
        var text = vm.text;
        var dialog = new CalibrationVm(owner.core, text, language);
        if (!await owner.shellVm.showDialog(dialog) || dialog.aliases.Count == 0) return;
        var target = owner.working?.voice.wakeWords.FirstOrDefault(w => w.word.Equals(text, StringComparison.OrdinalIgnoreCase));
        if (target is null) return;
        setAliases(target, dialog.resultLanguage, dialog.aliases.ToList());
        var live = owner.voice ?? this;
        live.words.FirstOrDefault(x => x.text.Equals(text, StringComparison.OrdinalIgnoreCase))?.refresh();
        live.wordMessage = null;
        owner.changed();
    }

    static void setAliases(WakeWord w, string language, List<string> aliases)
    {
        if (Loc.normalize(language) == Loc.english) w.aliasesEn = aliases;
        else w.aliases = aliases;
    }
}

public sealed class CalibrationStep : Observable
{
    public int number { get; init; }
    public string label => $"{number}";
    public string state { get; set { set(ref field, value); raise(nameof(isDone)); raise(nameof(isActive)); } } = "waiting";
    public string heard { get; set => set(ref field, value); } = "";
    public bool isDone => state == "heard";
    public bool isActive => state == "listening";
}

public enum CalibrationStage { Intro, Listening, Done, Failed }

public sealed class CalibrationVm : DialogVm
{
    readonly Core.ICoreClient core;
    public const int sampleCount = 3;

    public CalibrationVm(Core.ICoreClient core, string word, string language)
    {
        this.core = core;
        this.word = word;
        this.language = Loc.normalize(language);
        resultLanguage = this.language;
        steps = Enumerable.Range(1, sampleCount).Select(i => new CalibrationStep { number = i }).ToList();
        startCommand = new AsyncCommand(start, () => stage is CalibrationStage.Intro or CalibrationStage.Failed);
        saveCommand = new Command(() => close(true), () => stage == CalibrationStage.Done && aliases.Count > 0);
    }

    public string word { get; }
    public string language { get; }
    public string resultLanguage { get; private set; }
    public List<CalibrationStep> steps { get; }
    public ICommand startCommand { get; }
    public ICommand saveCommand { get; }
    public List<string> aliases { get; private set => set(ref field, value); } = new();
    string instructionKey = "";
    public string instruction => instructionKey.Length == 0 ? "" : Loc.f(instructionKey, word);
    public string? error { get; private set => set(ref field, value); }

    void instruct(string key)
    {
        instructionKey = key;
        raise(nameof(instruction));
    }

    public CalibrationStage stage
    {
        get;
        private set
        {
            if (!set(ref field, value)) return;
            raise(nameof(isIntro));
            raise(nameof(isListening));
            raise(nameof(isDone));
            raise(nameof(isFailed));
            raise(nameof(stepNumber));
            CommandManager.InvalidateRequerySuggested();
        }
    }

    public bool isIntro => stage == CalibrationStage.Intro;
    public bool isListening => stage == CalibrationStage.Listening;
    public bool isDone => stage == CalibrationStage.Done;
    public bool isFailed => stage == CalibrationStage.Failed;
    public int stepNumber => stage switch { CalibrationStage.Intro => 1, CalibrationStage.Listening => 2, _ => 3 };
    public string sayText => Loc.f("calibrate.say", word);

    void onProgress(CalibrationProgress p)
    {
        foreach (var s in steps)
        {
            if (s.number < p.sample && s.state != "heard") s.state = "heard";
        }
        var step = steps.FirstOrDefault(s => s.number == p.sample);
        if (step is null) return;
        step.state = p.state == "heard" ? "heard" : "listening";
        if (p.heard.Length > 0) step.heard = p.heard;
        instruct(p.state == "heard" ? (p.sample < p.total ? "calibrate.next" : "calibrate.analyzing") : "calibrate.speakNow");
    }

    async Task start()
    {
        error = null;
        foreach (var s in steps)
        {
            s.state = "waiting";
            s.heard = "";
        }
        stage = CalibrationStage.Listening;
        instruct("calibrate.speakNow");
        steps[0].state = "listening";
        core.calibrationProgress += onProgress;
        try
        {
            var r = await core.calibrateWakeWord(word, sampleCount, language);
            foreach (var s in steps) s.state = "heard";
            if (!string.IsNullOrWhiteSpace(r.language)) resultLanguage = Loc.normalize(r.language);
            aliases = r.aliases.Distinct(StringComparer.OrdinalIgnoreCase).ToList();
            stage = aliases.Count > 0 ? CalibrationStage.Done : CalibrationStage.Failed;
            if (aliases.Count == 0) error = Loc.t("calibrate.failed");
        }
        catch (Exception ex)
        {
            error = Loc.error(ex);
            stage = CalibrationStage.Failed;
        }
        finally
        {
            core.calibrationProgress -= onProgress;
        }
    }

    public override void close(bool ok)
    {
        if (stage == CalibrationStage.Listening && !ok) return;
        base.close(ok);
    }
}
