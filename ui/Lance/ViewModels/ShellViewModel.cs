using System.Collections.ObjectModel;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Windows;
using System.Windows.Input;
using System.Windows.Threading;
using Lance.Core;
using Lance.Models;
using Lance.Services;
using Wpf.Ui.Controls;

namespace Lance.ViewModels;

public sealed class NavItem(string titleKey, SymbolRegular icon, object page) : Observable
{
    public string titleKey { get; } = titleKey;
    public string title => Loc.t(titleKey);
    public SymbolRegular icon { get; } = icon;
    public object page { get; } = page;

    public void refresh() => raise(nameof(title));
}

public sealed class ToastVm : Observable
{
    public string message { get; init; } = "";
    public bool isError { get; init; }
    public string? actionText { get; init; }
    public ICommand? action { get; set; }
    public ICommand? dismiss { get; set; }
}

public abstract class DialogVm : Observable
{
    readonly TaskCompletionSource<bool> done = new();
    public Task<bool> result => done.Task;
    public ICommand closeCommand => new Command(() => close(false));

    public virtual void relocalize() => raiseAll();

    public virtual void close(bool ok)
    {
        done.TrySetResult(ok);
        closed?.Invoke(this);
    }

    public event Action<DialogVm>? closed;
}

public sealed class ShellViewModel : Observable, IDisposable
{
    public static ShellViewModel? current { get; private set; }

    public ShellViewModel(ICoreClient core)
    {
        current = this;
        this.core = core;
        library = new ClipLibrary();
        home = new HomeViewModel(this);
        clips = new ClipsViewModel(this);
        editor = new EditorViewModel(this);
        settings = new SettingsViewModel(this);
        updater = new UpdateVm(this);
        navItems =
        [
            new NavItem("nav.home", SymbolRegular.Home24, home),
            new NavItem("nav.clips", SymbolRegular.VideoClipMultiple24, clips),
            new NavItem("nav.editor", SymbolRegular.Cut24, editor),
            new NavItem("nav.settings", SymbolRegular.Settings24, settings)
        ];
        selectedNav = navItems[0];
        core.connectionChanged += onConnection;
        core.statusReceived += s => status = s;
        core.configChanged += c => applyConfig(c);
        core.clipSaved += onClipSaved;
        core.recordingSaved += onRecordingSaved;
        core.errorReceived += e => Toasts.error(Loc.core(e.code, e.args, e.message));
        core.updateChanged += i => updater.apply(i, true);
        core.shuttingDown += updater.onShuttingDown;
        Toasts.shown += showToast;
        library.changed += () => _ = clips.refresh();
        openCoreCommand = new Command(() => (core as CoreClient)?.launchNow());
        whatsNewCommand = new Command(openWhatsNew);
        unseenNotes = WhatsNew.shouldAutoShow(UiSettings.current.lastSeenVersion, AppInfo.version, UiSettings.existedAtStart, Changelog.embedded);
        if (!unseenNotes && UiSettings.current.lastSeenVersion != AppInfo.version) WhatsNew.markSeen();
        attachUpdates(updater);
        Loc.changed += onLanguage;
    }

    string? pendingLanguage;

    void onLanguage()
    {
        var dispatcher = Application.Current?.Dispatcher;
        if (dispatcher is not null && !dispatcher.CheckAccess())
        {
            dispatcher.BeginInvoke(onLanguage);
            return;
        }
        foreach (var n in navItems) n.refresh();
        raise(nameof(connectionText));
        raise(nameof(connectionDetail));
        raise(nameof(retryText));
        raise(nameof(updateBadgeText));
        home.relocalize();
        clips.relocalize();
        editor.relocalize();
        settings.relocalize();
        updater.relocalize();
        dialog?.relocalize();
        closePrompt?.relocalize();
    }

    public void setLanguage(string tag)
    {
        var lang = Loc.normalize(tag);
        if (settings.setLanguage(lang)) pendingLanguage = null;
        else pendingLanguage = lang;
        Loc.apply(lang);
    }

    public ICoreClient core { get; }
    public ClipLibrary library { get; }
    public HomeViewModel home { get; }
    public ClipsViewModel clips { get; }
    public EditorViewModel editor { get; }
    public SettingsViewModel settings { get; }
    public UpdateVm updater { get; }
    public bool closingForUpdate { get; internal set; }
    public Func<Task>? exitForUpdate { get; set; }
    public List<NavItem> navItems { get; }
    public ObservableCollection<ToastVm> toasts { get; } = new();
    public ICommand openCoreCommand { get; }
    public ICommand whatsNewCommand { get; }
    public IUpdateSource? updates { get; private set; }
    public bool whatsNewBadge => updates?.available is not null || unseenNotes;
    public string? updateBadgeText => updater.showBanner ? null : updates?.available is { } u ? Loc.f("shell.updateBadge", u.version) : null;
    public Func<bool> windowVisible { get; set; } = () => Application.Current?.MainWindow?.IsVisible == true;
    bool unseenNotes;
    bool waitingForDialog;
    public List<MonitorInfo> monitors { get; private set; } = new();

    public NavItem? selectedNav
    {
        get;
        set
        {
            if (value is null || !set(ref field, value)) return;
            if (value.page != editor) editor.pausePlayback();
            currentPage = value.page;
            if (value.page != settings && settings.voice is not null) settings.voice.testing = false;
            if (value.page == clips) _ = clips.refresh();
            if (value.page == settings) settings.onShown();
            updateSubscription();
        }
    }

    bool levelsWanted;

    public void updateSubscription()
    {
        var wanted = currentPage == settings && settings.section == SettingsSection.Audio;
        if (wanted == levelsWanted) return;
        levelsWanted = wanted;
        _ = subscribe(wanted);
    }

    async Task subscribe(bool levels)
    {
        try { await core.subscribe(new SubscribeParams { status = true, levels = levels, voice = true }); }
        catch (Exception e) { Log.write("subscribe: " + e.Message); }
    }

    public object? currentPage { get; private set => set(ref field, value); }

    public DialogVm? dialog { get; private set => set(ref field, value); }

    public CloseDialogVm? closePrompt { get; private set => set(ref field, value); }

    public Config? config { get; private set => set(ref field, value); }

    public Status? status
    {
        get;
        set
        {
            if (value is null) return;
            var wasRecording = field?.recording ?? false;
            field = value;
            raise(nameof(status));
            home.update(value);
            if (value.recording != wasRecording) _ = clips.refresh();
        }
    }

    public CoreConnection connection { get; private set => set(ref field, value); } = CoreConnection.Connecting;

    public string connectionText => connection switch
    {
        CoreConnection.Connected => Loc.t("shell.connection.connected"),
        CoreConnection.Mock => Loc.t("shell.connection.mock"),
        CoreConnection.Starting => Loc.t("shell.connection.starting"),
        CoreConnection.Unavailable => Loc.t("shell.connection.unavailable"),
        CoreConnection.Stopped => Loc.t("shell.connection.stopped"),
        _ => Loc.t("shell.connection.connecting")
    };

    public bool isConnected => connection is CoreConnection.Connected or CoreConnection.Mock;
    public bool showOffline => !isConnected;
    public bool isUnavailable => connection is CoreConnection.Unavailable or CoreConnection.Stopped;
    public string retryText => connection == CoreConnection.Stopped ? Loc.t("shell.connection.start") : Loc.t("common.retry");
    public bool isWaiting => connection is CoreConnection.Connecting or CoreConnection.Starting;

    public string connectionDetail => connection switch
    {
        CoreConnection.Starting => Loc.t("shell.detail.starting"),
        CoreConnection.Unavailable => Loc.t("shell.detail.unavailable"),
        CoreConnection.Stopped => Loc.t("shell.detail.stopped"),
        _ => Loc.t("shell.detail.default")
    };

    public void start()
    {
        core.start();
        _ = clips.refresh();
        if (core.isMock) onConnection(CoreConnection.Mock);
    }

    void onConnection(CoreConnection c)
    {
        connection = c;
        raise(nameof(connectionText));
        raise(nameof(isConnected));
        raise(nameof(showOffline));
        raise(nameof(isUnavailable));
        raise(nameof(retryText));
        raise(nameof(isWaiting));
        raise(nameof(connectionDetail));
        CommandManager.InvalidateRequerySuggested();
        home.onConnection();
        if (isConnected) _ = refreshFromCore();
        else updater.apply(null, false);
    }

    public async Task refreshFromCore()
    {
        try
        {
            var c = await core.getConfig();
            applyConfig(c);
            status = await core.getStatus();
            monitors = await core.listMonitors();
            raise(nameof(monitors));
            home.update(status!);
        }
        catch (Exception ex)
        {
            Log.write("refresh: " + ex.Message);
        }
        await updater.load();
    }

    public void closeForUpdate()
    {
        if (closingForUpdate) return;
        closingForUpdate = true;
        Log.write("atualização: fechando a interface para o instalador");
        if (exitForUpdate is not null) _ = exitForUpdate();
    }

    bool startupChecked;

    public void applyConfig(Config c)
    {
        var pending = pendingLanguage;
        Loc.apply(pending ?? (settings.hasPendingSave && settings.working is { } w ? w.general.language : c.general.language));
        config = c;
        if (!core.isMock) Paths.remember(c);
        if (!startupChecked && !core.isMock)
        {
            startupChecked = true;
            StartupRegistry.repair(c.general.startWithWindows);
        }
        library.watch(Paths.clipsDirectory(c), Paths.recordingsDirectory(c));
        _ = clips.refresh();
        settings.onConfig(c);
        home.onConfig(c);
        if (pending is null) return;
        if (Loc.normalize(c.general.language) == pending || settings.setLanguage(pending)) pendingLanguage = null;
    }

    void onClipSaved(ClipSaved saved)
    {
        _ = clips.refresh();
        Toasts.info(Loc.f("shell.toast.clipSaved", Format.spanLong((int)Math.Round(saved.seconds))), Loc.t("common.open"), () => openClip(saved.path));
    }

    void onRecordingSaved(ClipSaved saved)
    {
        _ = clips.refresh();
        Toasts.info(Loc.f("shell.toast.recordingSaved", Format.clock(saved.seconds)), Loc.t("common.open"), () => openClip(saved.path));
    }

    public void navigate(object page)
    {
        var item = navItems.FirstOrDefault(n => n.page == page);
        if (item is not null) selectedNav = item;
    }

    public void openClip(string path)
    {
        navigate(editor);
        _ = editor.load(path);
    }

    public async Task<bool> showDialog(DialogVm vm)
    {
        dialog = vm;
        vm.closed += d =>
        {
            if (dialog == d) dialog = null;
        };
        return await vm.result;
    }

    public async Task<bool> showClosePrompt(CloseDialogVm vm)
    {
        closePrompt = vm;
        vm.closed += d =>
        {
            if (closePrompt == d) closePrompt = null;
        };
        return await vm.result;
    }

    public CloseAction resolveClose(CloseDialogVm vm, bool ok)
    {
        if (!ok || vm.choice is not (CloseAction.Tray or CloseAction.Quit)) return CloseAction.Cancel;
        if (vm.dontAsk)
        {
            UiSettings.current.closeAction = vm.choice == CloseAction.Tray ? "tray" : "quit";
            UiSettings.current.save();
            settings.prefs.refresh();
        }
        return vm.choice;
    }

    public void attachUpdates(IUpdateSource source)
    {
        if (updates is not null) updates.availableChanged -= onUpdatesChanged;
        updates = source;
        source.availableChanged += onUpdatesChanged;
        raise(nameof(updates));
        onUpdatesChanged();
    }

    void onUpdatesChanged()
    {
        var dispatcher = Application.Current?.Dispatcher;
        if (dispatcher is not null && !dispatcher.CheckAccess())
        {
            dispatcher.BeginInvoke(onUpdatesChanged);
            return;
        }
        raise(nameof(whatsNewBadge));
        raise(nameof(updateBadgeText));
    }

    public void openWhatsNew()
    {
        if (dialog is not null || closePrompt is not null) return;
        _ = showDialog(new WhatsNewVm(this, updates?.available, UiSettings.current.lastSeenVersion is { Length: > 0 } s ? s : null));
        WhatsNew.markSeen();
        unseenNotes = false;
        raise(nameof(whatsNewBadge));
    }

    public void maybeShowWhatsNew()
    {
        if (!unseenNotes || !windowVisible()) return;
        if (dialog is null && closePrompt is null)
        {
            openWhatsNew();
            return;
        }
        if (waitingForDialog) return;
        waitingForDialog = true;
        void onChange(object? sender, PropertyChangedEventArgs e)
        {
            if (e.PropertyName is not (nameof(dialog) or nameof(closePrompt)) || dialog is not null || closePrompt is not null) return;
            PropertyChanged -= onChange;
            waitingForDialog = false;
            maybeShowWhatsNew();
        }
        PropertyChanged += onChange;
    }

    void showToast(Toast t)
    {
        var dispatcher = Application.Current?.Dispatcher;
        if (dispatcher is not null && !dispatcher.CheckAccess())
        {
            dispatcher.BeginInvoke(() => showToast(t));
            return;
        }
        var vm = new ToastVm { message = t.message, isError = t.isError, actionText = t.actionText };
        var timer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(t.isError ? 7 : 5) };
        void remove()
        {
            timer.Stop();
            toasts.Remove(vm);
        }
        vm.dismiss = new Command(remove);
        if (t.action is not null) vm.action = new Command(() => { remove(); t.action(); });
        timer.Tick += (_, _) => remove();
        timer.Start();
        toasts.Add(vm);
        while (toasts.Count > 3) toasts.RemoveAt(0);
    }

    public static Action<string>? folderOpener;

    public static void showInFolder(string path)
    {
        if (folderOpener is not null)
        {
            folderOpener(path);
            return;
        }
        try
        {
            if (File.Exists(path)) Process.Start(new ProcessStartInfo("explorer.exe", $"/select,\"{path}\"") { UseShellExecute = true });
            else if (Directory.Exists(path)) Process.Start(new ProcessStartInfo("explorer.exe", $"\"{path}\"") { UseShellExecute = true });
        }
        catch (Exception ex)
        {
            Toasts.error(Loc.f("shell.explorerFailed", ex.Message));
        }
    }

    public bool needsCloseWork => settings.hasPendingSave || settings.voice?.testing == true || dialog is ExportDialogVm { isRunning: true };

    public async Task prepareClose()
    {
        if (dialog is ExportDialogVm { isRunning: true } export) export.abort();
        var flush = settings.flush();
        var voiceOff = settings.voice?.testing == true ? settings.voice.stopTest() : Task.CompletedTask;
        try { await Task.WhenAll(flush, voiceOff).WaitAsync(TimeSpan.FromSeconds(3)); }
        catch (Exception ex) { Log.write("fechar: " + ex.Message); }
    }

    public async Task prepareHide()
    {
        editor.pausePlayback();
        var flush = settings.flush();
        var voiceOff = settings.voice?.testing == true ? settings.voice.stopTest() : Task.CompletedTask;
        try { await Task.WhenAll(flush, voiceOff).WaitAsync(TimeSpan.FromSeconds(3)); }
        catch (Exception ex) { Log.write("ocultar: " + ex.Message); }
    }

    public async Task quitCore(TimeSpan wait)
    {
        if (!isConnected) return;
        if (core.isMock)
        {
            await core.shutdown();
            return;
        }
        var gone = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        void onConnection(CoreConnection c)
        {
            if (c != CoreConnection.Connected) gone.TrySetResult();
        }
        core.connectionChanged += onConnection;
        try
        {
            try { await core.shutdown(); }
            catch (CoreException ex) { Log.write("encerrar core: " + ex.Message); }
            if (core.connection == CoreConnection.Connected) await gone.Task.WaitAsync(wait);
        }
        catch (Exception ex)
        {
            Log.write("encerrar core: " + ex.Message);
        }
        finally
        {
            core.connectionChanged -= onConnection;
        }
    }

    public void Dispose()
    {
        editor.Dispose();
        library.Dispose();
        if (settings.voice?.testing == true && core.connection == CoreConnection.Connected)
        {
            try { Task.Run(() => core.voiceTest(false)).Wait(500); } catch (Exception) { }
        }
        core.Dispose();
    }
}
