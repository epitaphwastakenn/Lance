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
    public List<string> aliases => word.aliases;
    public bool needsCalibration => word.aliases.Count == 0;
    public string aliasText => word.aliases.Count == 0 ? "Ainda não calibrada. O Lance não sabe como o modelo ouve essa palavra." : "O modelo ouve como";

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

    public string sensitivityText => c.voice.sensitivity switch
    {
        < 0.45f => "Tolerante: aceita palavras ditas com menos clareza",
        < 0.7f => "Equilibrada",
        _ => "Rigorosa: só aceita quando tem certeza"
    } + $" ({Format.number(c.voice.sensitivity, "0.00")})";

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

    public List<DeviceOption> micOptions { get; private set => set(ref field, value); } = [new DeviceOption { id = null, name = "Padrão do Windows" }];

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
        var options = new List<DeviceOption> { new() { id = null, name = "Padrão do Windows" } };
        options.AddRange(devices.Where(d => d.flow == DeviceFlow.Capture).Select(d => new DeviceOption { id = d.id, name = d.name }));
        micOptions = options;
        selectedMic = options.FirstOrDefault(o => o.id == c.voice.micDeviceId) ?? options[0];
        syncing = false;
    }

    string wake => c.voice.wakeWords.FirstOrDefault()?.word ?? "Jarvis";

    public List<string> examples =>
    [
        $"{wake}, clipa os últimos 2 minutos",
        $"{wake}, salva os últimos 30 segundos",
        $"{wake}, clipa isso (salva {Format.spanLong(c.voice.defaultClipSeconds)})",
        $"{wake}, clipa até 5 minutos atrás",
        $"{wake}, começa a gravar",
        $"{wake}, para a gravação"
    ];

    public bool testing
    {
        get;
        set
        {
            if (!set(ref field, value)) return;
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
            if (on) Toasts.error(ex.Message);
        }
    }

    public void onHeard(VoiceHeard h)
    {
        if (!testing) return;
        var understood = h.accepted || h.command is not null && h.reason == "modo de teste";
        var detail = understood ? "Entendi: " + Friendly.command(h.command) : h.reason is { Length: > 0 } r ? char.ToUpper(r[0]) + r[1..] : "Ignorado";
        heard.Insert(0, new HeardVm { text = h.text.Length > 0 ? h.text : "(nada reconhecido)", detail = detail + $", confiança {Format.number(h.confidence * 100, "0")} %", accepted = understood, time = DateTime.Now.ToString("HH:mm:ss") });
        while (heard.Count > 6) heard.RemoveAt(heard.Count - 1);
    }

    async Task addWord()
    {
        var w = newWord.Trim();
        if (words.Any(x => x.text.Equals(w, StringComparison.OrdinalIgnoreCase)))
        {
            wordMessage = "Essa palavra já está na lista.";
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
        var ww = new WakeWord { word = w, aliases = aliases };
        c.voice.wakeWords.Add(ww);
        var vm = new WakeWordVm(this, ww);
        words.Add(vm);
        newWord = "";
        wordMessage = aliases.Count > 0 ? null : $"O modelo de voz não conhece “{w}”. Calibre para descobrir como ele ouve essa palavra.";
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
        var dialog = new CalibrationVm(owner.core, text);
        if (!await owner.shellVm.showDialog(dialog) || dialog.aliases.Count == 0) return;
        var target = owner.working?.voice.wakeWords.FirstOrDefault(w => w.word.Equals(text, StringComparison.OrdinalIgnoreCase));
        if (target is null) return;
        target.aliases = dialog.aliases.ToList();
        var live = owner.voice ?? this;
        live.words.FirstOrDefault(x => x.text.Equals(text, StringComparison.OrdinalIgnoreCase))?.refresh();
        live.wordMessage = null;
        owner.changed();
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

    public CalibrationVm(Core.ICoreClient core, string word)
    {
        this.core = core;
        this.word = word;
        steps = Enumerable.Range(1, sampleCount).Select(i => new CalibrationStep { number = i }).ToList();
        startCommand = new AsyncCommand(start, () => stage is CalibrationStage.Intro or CalibrationStage.Failed);
        saveCommand = new Command(() => close(true), () => stage == CalibrationStage.Done && aliases.Count > 0);
    }

    public string word { get; }
    public List<CalibrationStep> steps { get; }
    public ICommand startCommand { get; }
    public ICommand saveCommand { get; }
    public List<string> aliases { get; private set => set(ref field, value); } = new();
    public string instruction { get; private set => set(ref field, value); } = "";
    public string? error { get; private set => set(ref field, value); }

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
    public string sayText => $"Diga “{word}”";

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
        instruction = p.state == "heard" ? (p.sample < p.total ? "Ótimo. Mais uma vez, no seu tom normal." : "Analisando") : $"Fale “{word}” agora, como você falaria no meio do jogo.";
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
        instruction = $"Fale “{word}” agora, como você falaria no meio do jogo.";
        steps[0].state = "listening";
        core.calibrationProgress += onProgress;
        try
        {
            var r = await core.calibrateWakeWord(word, sampleCount);
            foreach (var s in steps) s.state = "heard";
            aliases = r.aliases.Distinct(StringComparer.OrdinalIgnoreCase).ToList();
            stage = aliases.Count > 0 ? CalibrationStage.Done : CalibrationStage.Failed;
            if (aliases.Count == 0) error = "Não consegui entender a palavra. Tente num lugar mais silencioso ou escolha outra palavra.";
        }
        catch (Exception ex)
        {
            error = ex.Message;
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
