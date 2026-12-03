using System.Collections.ObjectModel;
using System.Windows.Input;
using Lance.Models;
using Lance.Services;

namespace Lance.ViewModels;

public sealed class ActionOption
{
    public string kind { get; init; } = "";
    public string label { get; init; } = "";
}

public sealed class HotkeyVm : Observable
{
    readonly HotkeysVm owner;
    public readonly HotkeyBinding binding;
    static readonly int[] clipLengths = [15, 30, 60, 120, 300, 600];

    public HotkeyVm(HotkeysVm owner, HotkeyBinding binding)
    {
        this.owner = owner;
        this.binding = binding;
        removeCommand = new Command(() => owner.remove(this));
        selectedAction = HotkeysVm.actions.First(a => a.kind == kindOf(binding.action));
        lengths = clipLengths.Select(s => new ActionOption { kind = s.ToString(), label = Format.spanLong(s) }).ToList();
        var secs = (binding.action as ClipAction)?.seconds ?? 120;
        if (!clipLengths.Contains(secs)) lengths.Add(new ActionOption { kind = secs.ToString(), label = Format.spanLong(secs) });
        selectedLength = lengths.First(l => l.kind == secs.ToString());
    }

    public ICommand removeCommand { get; }
    public List<ActionOption> lengths { get; }

    static string kindOf(HotkeyAction a) => a switch
    {
        ClipAction => "clip",
        ToggleRecordingAction => "toggleRecording",
        ToggleVoiceAction => "toggleVoice",
        _ => "toggleBuffer"
    };

    public string keys
    {
        get => binding.keys;
        set
        {
            if (binding.keys == value) return;
            binding.keys = value;
            coreWarning = null;
            raise(nameof(keys));
            owner.changed();
        }
    }

    public ActionOption selectedAction
    {
        get;
        set
        {
            if (value is null || !set(ref field, value)) return;
            raise(nameof(isClip));
            var current = kindOf(binding.action);
            if (current == value.kind) return;
            binding.action = value.kind switch
            {
                "clip" => new ClipAction { seconds = int.Parse(selectedLength?.kind ?? "120") },
                "toggleRecording" => new ToggleRecordingAction(),
                "toggleVoice" => new ToggleVoiceAction(),
                _ => new ToggleBufferAction()
            };
            owner.changed();
        }
    }

    public ActionOption? selectedLength
    {
        get;
        set
        {
            if (value is null || !set(ref field, value)) return;
            if (binding.action is ClipAction c && c.seconds.ToString() != value.kind)
            {
                c.seconds = int.Parse(value.kind);
                owner.changed();
            }
        }
    }

    public bool isClip => selectedAction.kind == "clip";
    public string? warning { get; set => set(ref field, value); }
    public bool warningIsError { get; set => set(ref field, value); }
    public string? coreWarning { get; set; }
    public bool hasLocalError { get; set; }
}

public sealed class HotkeysVm : Observable
{
    readonly SettingsViewModel owner;
    readonly Config c;

    public static readonly List<ActionOption> actions =
    [
        new() { kind = "clip", label = "Clipar os últimos" },
        new() { kind = "toggleRecording", label = "Iniciar ou parar gravação" },
        new() { kind = "toggleVoice", label = "Ligar ou desligar a voz" },
        new() { kind = "toggleBuffer", label = "Pausar ou retomar o buffer" }
    ];

    static readonly Dictionary<string, string> reserved = new(StringComparer.OrdinalIgnoreCase)
    {
        ["Alt+Tab"] = "O Windows usa esse atalho para trocar de janela.",
        ["Alt+F4"] = "O Windows usa esse atalho para fechar janelas.",
        ["Ctrl+Alt+Delete"] = "Reservado pelo Windows.",
        ["Win+L"] = "O Windows usa esse atalho para bloquear o PC.",
        ["Win+G"] = "Abre a Xbox Game Bar.",
        ["Alt+Win+R"] = "Usado pela gravação da Xbox Game Bar.",
        ["Alt+Win+G"] = "Usado pela Xbox Game Bar para salvar os últimos momentos.",
        ["Alt+Win+PrintScreen"] = "Usado pela Xbox Game Bar para capturas de tela.",
        ["Ctrl+Shift+Escape"] = "Abre o Gerenciador de Tarefas.",
        ["Win+D"] = "Mostra a área de trabalho."
    };

    static readonly Dictionary<string, string> soft = new(StringComparer.OrdinalIgnoreCase)
    {
        ["Alt+F10"] = "Também é o atalho do Replay Instantâneo da NVIDIA. Se ele estiver ligado no NVIDIA App, desative por lá.",
        ["Alt+F9"] = "Também é o atalho de gravação da NVIDIA. Se ele estiver ligado no NVIDIA App, desative por lá.",
        ["Alt+Z"] = "Abre a sobreposição do NVIDIA App.",
        ["Alt+F1"] = "Também é o atalho de captura de tela da NVIDIA.",
        ["Alt+R"] = "Mostra as estatísticas da sobreposição da NVIDIA."
    };

    public HotkeysVm(SettingsViewModel owner, Config c)
    {
        this.owner = owner;
        this.c = c;
        foreach (var b in c.hotkeys) bindings.Add(new HotkeyVm(this, b));
        addCommand = new Command(add, () => bindings.Count < 12);
        validate();
    }

    public ObservableCollection<HotkeyVm> bindings { get; } = new();
    public ICommand addCommand { get; }
    public bool hasConflicts { get; private set => set(ref field, value); }

    public static string normalize(string keys)
    {
        var parts = keys.Split('+', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries).ToList();
        var order = new[] { "Ctrl", "Shift", "Alt", "Win" };
        var mods = order.Where(m => parts.Contains(m, StringComparer.OrdinalIgnoreCase)).ToList();
        var rest = parts.Where(p => !order.Contains(p, StringComparer.OrdinalIgnoreCase)).ToList();
        return string.Join("+", mods.Concat(rest));
    }

    public void changed()
    {
        validate();
        owner.changed();
    }

    void validate()
    {
        var any = false;
        foreach (var b in bindings)
        {
            var k = normalize(b.keys);
            string? warning = null;
            var error = false;
            if (k.Length == 0)
            {
                warning = "Clique no campo e pressione as teclas.";
                error = true;
            }
            else if (bindings.Any(o => o != b && normalize(o.keys).Equals(k, StringComparison.OrdinalIgnoreCase)))
            {
                warning = "Esse atalho já está em uso por outra ação do Lance.";
                error = true;
            }
            else if (reserved.TryGetValue(k, out var r))
            {
                warning = r;
                error = true;
            }
            else if (!k.Contains('+') && !(k.StartsWith('F') && k.Length > 1 && char.IsDigit(k[1])) && k != "PrintScreen" && k != "Pause")
            {
                warning = "Use pelo menos um modificador (Ctrl, Alt ou Shift) para não disparar sem querer.";
                error = true;
            }
            else if (soft.TryGetValue(k, out var s))
            {
                warning = s;
            }
            b.hasLocalError = error;
            if (!error && b.coreWarning is not null)
            {
                warning = b.coreWarning;
                error = true;
            }
            b.warning = warning;
            b.warningIsError = error;
            any |= error;
        }
        hasConflicts = any;
    }

    public bool sendable(HotkeyBinding binding) => bindings.FirstOrDefault(b => ReferenceEquals(b.binding, binding)) is not { hasLocalError: true };

    public bool hasUnsaved => bindings.Any(b => b.hasLocalError);

    public void onCoreError(string message)
    {
        var matched = false;
        foreach (var b in bindings)
        {
            var k = normalize(b.keys);
            if (k.Length == 0 || !message.Contains("atalho " + k + " ", StringComparison.OrdinalIgnoreCase)) continue;
            b.coreWarning = message;
            matched = true;
        }
        if (matched) validate();
    }

    void add()
    {
        var b = new HotkeyBinding { id = "atalho" + Guid.NewGuid().ToString("N")[..6], keys = "", action = new ClipAction { seconds = 60 } };
        c.hotkeys.Add(b);
        bindings.Add(new HotkeyVm(this, b));
        changed();
    }

    public void remove(HotkeyVm vm)
    {
        c.hotkeys.Remove(vm.binding);
        bindings.Remove(vm);
        changed();
    }
}
