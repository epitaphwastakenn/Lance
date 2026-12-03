using System.Diagnostics;
using System.Globalization;
using System.Windows.Input;
using Lance.Models;
using Lance.Services;

namespace Lance.ViewModels;

public sealed class UpdateVm : Observable, IUpdateSource
{
    public const string releaseHost = "https://github.com/";
    readonly ShellViewModel shell;
    string? laterVersion;
    bool manualCheck;

    public UpdateVm(ShellViewModel shell)
    {
        this.shell = shell;
        installCommand = new AsyncCommand(install, () => canInstallNow);
        checkCommand = new AsyncCommand(check, () => canCheck);
        laterCommand = new Command(later, () => hasUpdate);
        skipCommand = new Command(skip, () => showSkip);
        openPageCommand = new Command(openPage, () => hasPage);
        notesCommand = new Command(shell.openWhatsNew, () => available is not null);
    }

    public static Action<string>? urlOpener;

    public UpdateInfo? info { get; private set; }
    public bool installRequested { get; private set; }
    public event Action? availableChanged;
    public ICommand installCommand { get; }
    public ICommand checkCommand { get; }
    public ICommand laterCommand { get; }
    public ICommand skipCommand { get; }
    public ICommand openPageCommand { get; }
    public ICommand notesCommand { get; }

    public UpdateState state => info?.state ?? UpdateState.Idle;
    public string latest => info?.latest ?? "";
    public bool isDev => info?.mode == "dev";
    public bool isBlocked => !string.IsNullOrEmpty(info?.blockedBy);
    public bool hasUpdate => info is not null && latest.Length > 0 && !isDev && state is UpdateState.Available or UpdateState.Downloading or UpdateState.Ready or UpdateState.Failed or UpdateState.Installing;
    public bool isChecking => manualCheck || state == UpdateState.Checking;
    public bool canInstallNow => shell.isConnected && !installRequested && hasUpdate && !isBlocked && (info!.canInstall || state == UpdateState.Downloading);
    public bool canCheck => shell.isConnected && info is not null && !manualCheck && state is not (UpdateState.Disabled or UpdateState.Checking or UpdateState.Downloading or UpdateState.Installing);
    public bool showInstall => hasUpdate && state != UpdateState.Installing;
    public bool showSkip => hasUpdate && !installRequested && state != UpdateState.Installing;
    public bool hasPage => info is not null && latest.Length > 0 && info.pageUrl.StartsWith(releaseHost, StringComparison.OrdinalIgnoreCase);
    public bool showNotes => available is not null;
    public bool showProgress => state == UpdateState.Downloading;
    public bool hasFooter => showProgress || showSkip || hasPage || showNotes;
    public double progress => info is { total: > 0 } i ? Math.Clamp((double)i.downloaded / i.total, 0, 1) : 0;
    public string percentText => Format.percent(Math.Floor(progress * 100).ToString("0", Loc.culture));
    public string installText => state == UpdateState.Failed ? Loc.t("common.retry") : Loc.t("updates.now");
    public string currentVersion => info is { current.Length: > 0 } i ? i.current : AppInfo.version;

    public AvailableUpdate? available => hasUpdate && state != UpdateState.Installing ? new AvailableUpdate { version = latest, date = publishedDate(info!.publishedAt), notes = info.notes } : null;

    public bool showBanner => shell.isConnected && hasUpdate && (state == UpdateState.Installing || installRequested || laterVersion != latest);
    public bool showBannerButtons => showBanner && !installRequested && state is UpdateState.Available or UpdateState.Ready or UpdateState.Failed;
    public string bannerVersion => latest.Length > 0 ? "v" + latest : "";

    public string bannerTitle => state switch
    {
        UpdateState.Installing => Loc.t("updates.banner.installing"),
        UpdateState.Downloading => Loc.t("updates.banner.downloading"),
        UpdateState.Ready => Loc.t("updates.banner.ready"),
        UpdateState.Failed => Loc.t("updates.banner.failed"),
        _ => Loc.t("updates.banner.available")
    };

    public string bannerText
    {
        get
        {
            if (state == UpdateState.Installing) return Loc.t("updates.banner.installingDesc");
            if (isBlocked) return blockedText;
            return state switch
            {
                UpdateState.Downloading => info is { total: > 0 } i ? Loc.f("updates.banner.progress", percentText, Format.size(i.total)) : Loc.t("updates.banner.starting"),
                UpdateState.Ready => Loc.t("updates.banner.readyDesc"),
                UpdateState.Failed => errorText,
                _ => Loc.t("updates.banner.availableDesc")
            };
        }
    }

    public string statusText
    {
        get
        {
            if (!shell.isConnected) return Loc.t("updates.status.offline");
            if (info is null) return Loc.t("updates.status.unknown");
            if (isDev) return Loc.t("updates.status.dev");
            if (latest.Length == 0 && (state == UpdateState.Failed || info.errorCode is "network" or "rateLimited")) return Loc.t("updates.status.checkFailed");
            return state switch
            {
                UpdateState.Disabled => Loc.t("updates.status.disabled"),
                UpdateState.Checking => Loc.t("updates.status.checking"),
                UpdateState.Available => Loc.f("updates.status.available", latest),
                UpdateState.Downloading => Loc.f("updates.status.downloading", latest, percentText),
                UpdateState.Ready => Loc.f("updates.status.ready", latest),
                UpdateState.Installing => Loc.f("updates.status.installing", latest),
                UpdateState.Failed => Loc.f("updates.status.failed", latest),
                _ => manualCheck ? Loc.t("updates.status.checking") : Loc.t("updates.status.upToDate")
            };
        }
    }

    public string detailText
    {
        get
        {
            var parts = new List<string>();
            if (info is not null && (state == UpdateState.Failed || info.errorCode.Length > 0 && state is UpdateState.Idle or UpdateState.Available)) parts.Add(errorText);
            if (isBlocked && hasUpdate) parts.Add(blockedText);
            parts.Add(Loc.f("updates.current", currentVersion));
            if (info is { justUpdatedFrom.Length: > 0 } j) parts.Add(Loc.f("updates.updatedFrom", j.justUpdatedFrom));
            if (lastCheckTime is { } t) parts.Add(Loc.f("updates.lastCheck", Format.friendlyDate(t)));
            return string.Join(" · ", parts);
        }
    }

    public string errorText
    {
        get
        {
            var key = "updates.error." + (info?.errorCode ?? "");
            return info?.errorCode is { Length: > 0 } && Loc.has(key) ? Loc.t(key) : Loc.t("updates.error.unknown");
        }
    }

    public string blockedText
    {
        get
        {
            var key = "updates.blocked." + (info?.blockedBy ?? "");
            return info?.blockedBy is { Length: > 0 } && Loc.has(key) ? Loc.t(key) : Loc.t("updates.blocked.unknown");
        }
    }

    DateTime? lastCheckTime => info is { lastCheck.Length: > 0 } i && DateTime.TryParse(i.lastCheck, CultureInfo.InvariantCulture, DateTimeStyles.AssumeLocal, out var t) ? t : null;

    static DateOnly? publishedDate(string text) => DateTimeOffset.TryParse(text, CultureInfo.InvariantCulture, DateTimeStyles.AssumeUniversal, out var d) ? DateOnly.FromDateTime(d.LocalDateTime) : null;

    public void apply(UpdateInfo? value, bool fromEvent)
    {
        var before = info?.state;
        info = value;
        if (value is null || value.state is UpdateState.Failed or UpdateState.Idle or UpdateState.Disabled) installRequested = false;
        refresh();
        if (fromEvent && value?.state == UpdateState.Installing && before != UpdateState.Installing) shell.closeForUpdate();
    }

    public void refresh()
    {
        raiseAll();
        availableChanged?.Invoke();
        CommandManager.InvalidateRequerySuggested();
    }

    public void relocalize() => raiseAll();

    public async Task load()
    {
        try
        {
            apply(await shell.core.getUpdate(), false);
        }
        catch (Exception ex)
        {
            Log.write("atualização: getUpdate indisponível: " + ex.Message);
        }
    }

    public async Task install()
    {
        if (installRequested) return;
        installRequested = true;
        laterVersion = null;
        refresh();
        try
        {
            var result = await shell.core.installUpdate();
            Log.write($"atualização: instalação pedida (estado {result?.state})");
        }
        catch (Exception ex)
        {
            installRequested = false;
            refresh();
            Toasts.error(Loc.error(ex));
        }
    }

    public void onShuttingDown()
    {
        if (installRequested) shell.closeForUpdate();
    }

    async Task check()
    {
        manualCheck = true;
        refresh();
        try
        {
            var result = await shell.core.checkUpdates();
            if (result is not null) info = result;
        }
        catch (Exception ex)
        {
            Toasts.error(Loc.error(ex));
        }
        finally
        {
            manualCheck = false;
            refresh();
        }
    }

    void later()
    {
        laterVersion = latest;
        refresh();
    }

    void skip()
    {
        var version = latest;
        if (version.Length == 0 || !shell.settings.skipVersion(version)) return;
        laterVersion = version;
        refresh();
    }

    void openPage()
    {
        var url = info?.pageUrl ?? "";
        if (!url.StartsWith(releaseHost, StringComparison.OrdinalIgnoreCase)) return;
        if (urlOpener is not null)
        {
            urlOpener(url);
            return;
        }
        try
        {
            Process.Start(new ProcessStartInfo(url) { UseShellExecute = true });
        }
        catch (Exception ex)
        {
            Toasts.error(Loc.f("updates.pageFailed", ex.Message));
        }
    }
}
