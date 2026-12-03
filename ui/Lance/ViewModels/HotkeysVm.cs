using System.Collections.ObjectModel;
using System.Windows.Input;
using Lance.Core;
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
        selectedAction = owner.actions.First(a => a.kind == kindOf(binding.action));
        lengths = clipLengths.Select(s => new ActionOption { kind = s.ToString(), label = Format.spanLong(s) }).ToList();
        var secs = (binding.action as ClipAction)?.seconds ?? 120;
        if (!clipLengths.Contains(secs)) lengths.Add(new ActionOption { kind = secs.ToString(), label = Format.spanLong(secs) });
        selectedLength = lengths.First(l => l.kind == secs.ToString());
    }

    public ICommand removeCommand { get; }
    public List<ActionOption> actions => owner.actions;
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
    public CoreError? coreWarning { get; set; }
    public bool hasLocalError { get; set; }
}

public sealed class HotkeysVm : Observable
{
    readonly SettingsViewModel owner;
    readonly Config c;

    public List<ActionOption> actions { get; } =
    [
        new() { kind = "clip", label = Loc.t("hotkeys.action.clip") },
        new() { kind = "toggleRecording", label = Loc.t("hotkeys.action.record") },
        new() { kind = "toggleVoice", label = Loc.t("hotkeys.action.voice") },
        new() { kind = "toggleBuffer", label = Loc.t("hotkeys.action.buffer") }
    ];

    static readonly Dictionary<string, string> reserved = new(StringComparer.OrdinalIgnoreCase)
    {
        ["Alt+Tab"] = "hotkeys.reserved.altTab",
        ["Alt+F4"] = "hotkeys.reserved.altF4",
        ["Ctrl+Alt+Delete"] = "hotkeys.reserved.ctrlAltDelete",
        ["Win+L"] = "hotkeys.reserved.winL",
        ["Win+G"] = "hotkeys.reserved.winG",
        ["Alt+Win+R"] = "hotkeys.reserved.altWinR",
        ["Alt+Win+G"] = "hotkeys.reserved.altWinG",
        ["Alt+Win+PrintScreen"] = "hotkeys.reserved.altWinPrintScreen",
        ["Ctrl+Shift+Escape"] = "hotkeys.reserved.ctrlShiftEscape",
        ["Win+D"] = "hotkeys.reserved.winD"
    };

    static readonly Dictionary<string, string> soft = new(StringComparer.OrdinalIgnoreCase)
    {
        ["Alt+F10"] = "hotkeys.soft.altF10",
        ["Alt+F9"] = "hotkeys.soft.altF9",
        ["Alt+Z"] = "hotkeys.soft.altZ",
        ["Alt+F1"] = "hotkeys.soft.altF1",
        ["Alt+R"] = "hotkeys.soft.altR"
    };

    static readonly HashSet<string> hotkeyCodes = ["hotkey.inUse", "hotkey.registerFailed", "hotkey.duplicate"];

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
                warning = Loc.t("hotkeys.empty");
                error = true;
            }
            else if (bindings.Any(o => o != b && normalize(o.keys).Equals(k, StringComparison.OrdinalIgnoreCase)))
            {
                warning = Loc.t("hotkeys.duplicate");
                error = true;
            }
            else if (reserved.TryGetValue(k, out var r))
            {
                warning = Loc.t(r);
                error = true;
            }
            else if (!k.Contains('+') && !(k.StartsWith('F') && k.Length > 1 && char.IsDigit(k[1])) && k != "PrintScreen" && k != "Pause")
            {
                warning = Loc.t("hotkeys.needsModifier");
                error = true;
            }
            else if (soft.TryGetValue(k, out var s))
            {
                warning = Loc.t(s);
            }
            b.hasLocalError = error;
            if (!error && b.coreWarning is { } e)
            {
                warning = Loc.core(e.code, e.args, e.message);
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

    public void onCoreError(CoreError e)
    {
        if (e.code is null || !hotkeyCodes.Contains(e.code) || e.args.Count == 0) return;
        var target = normalize(e.args[0]);
        var matched = false;
        foreach (var b in bindings)
        {
            var k = normalize(b.keys);
            if (k.Length == 0 || !k.Equals(target, StringComparison.OrdinalIgnoreCase)) continue;
            b.coreWarning = e;
            matched = true;
        }
        if (matched) validate();
    }

    public void carryFrom(HotkeysVm? previous)
    {
        if (previous is null) return;
        foreach (var b in bindings)
        {
            var old = previous.bindings.FirstOrDefault(o => o.binding.id == b.binding.id);
            if (old?.coreWarning is not null && normalize(old.keys).Equals(normalize(b.keys), StringComparison.OrdinalIgnoreCase)) b.coreWarning = old.coreWarning;
        }
        validate();
    }

    void add()
    {
        var b = new HotkeyBinding { id = "hotkey" + Guid.NewGuid().ToString("N")[..6], keys = "", action = new ClipAction { seconds = 60 } };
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
