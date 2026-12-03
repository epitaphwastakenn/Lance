using System.Windows.Input;
using Lance.Services;

namespace Lance.ViewModels;

public sealed class WhatsNewEntryVm
{
    public string versionText { get; init; } = "";
    public string? dateText { get; init; }
    public List<string> bullets { get; init; } = new();
    public bool isUpdate { get; init; }
    public bool isNew { get; init; }
    public bool isCurrent { get; init; }
    public bool isEmpty => bullets.Count == 0;
    public string? tagText => isUpdate ? Loc.t("whatsNew.availableTag") : isNew ? Loc.t("whatsNew.newTag") : null;
}

public sealed class WhatsNewVm : DialogVm
{
    public WhatsNewVm(ShellViewModel shell, AvailableUpdate? update, string? since)
    {
        var language = Loc.language;
        var current = Changelog.parseVersion(AppInfo.version);
        var from = Changelog.parseVersion(since);
        subtitle = Loc.f("whatsNew.current", AppInfo.version);
        if (update is not null)
        {
            hasUpdate = true;
            updateVersion = update.version;
            entries.Add(new WhatsNewEntryVm { versionText = Loc.f("whatsNew.version", update.version), dateText = dateText(update.date), bullets = Changelog.section(update.notes, update.version).notesFor(language).ToList(), isUpdate = true });
        }
        var shown = Changelog.parseVersion(update?.version);
        foreach (var e in Changelog.embedded)
        {
            if (shown is not null && e.number == shown) continue;
            var isNew = from is not null && current is not null && e.number is { } n && n > from && n <= current;
            entries.Add(new WhatsNewEntryVm { versionText = Loc.f("whatsNew.version", e.version), dateText = dateText(e.date), bullets = e.notesFor(language).ToList(), isCurrent = current is not null && e.number == current, isNew = isNew });
        }
        updateCommand = new AsyncCommand(async () => { close(true); if (shell.updates is not null) await shell.updates.install(); }, () => hasUpdate && shell.updates is not null);
    }

    public string subtitle { get; }
    public List<WhatsNewEntryVm> entries { get; } = new();
    public bool hasUpdate { get; }
    public string? updateVersion { get; }
    public ICommand updateCommand { get; }

    static string? dateText(DateOnly? date) => date?.ToString("d MMM yyyy", Loc.culture);
}
