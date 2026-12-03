using System.Collections.ObjectModel;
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

public sealed class NavItem(string title, SymbolRegular icon, object page) : Observable
{
    public string title { get; } = title;
    public SymbolRegular icon { get; } = icon;
    public object page { get; } = page;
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
        navItems =
        [
            new NavItem("Início", SymbolRegular.Home24, home),
            new NavItem("Clipes", SymbolRegular.VideoClipMultiple24, clips),
            new NavItem("Editor", SymbolRegular.Cut24, editor),
            new NavItem("Configurações", SymbolRegular.Settings24, settings)
        ];
        selectedNav = navItems[0];
        core.connectionChanged += onConnection;
        core.statusReceived += s => status = s;
        core.configChanged += c => applyConfig(c);
        core.clipSaved += onClipSaved;
        core.recordingSaved += onRecordingSaved;
        core.errorReceived += m => Toasts.error(m);
        Toasts.shown += showToast;
        library.changed += () => _ = clips.refresh();
        openCoreCommand = new Command(() => (core as CoreClient)?.launchNow());
    }

    public ICoreClient core { get; }
    public ClipLibrary library { get; }
    public HomeViewModel home { get; }
    public ClipsViewModel clips { get; }
    public EditorViewModel editor { get; }
    public SettingsViewModel settings { get; }
    public List<NavItem> navItems { get; }
    public ObservableCollection<ToastVm> toasts { get; } = new();
    public ICommand openCoreCommand { get; }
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
        CoreConnection.Connected => "Conectado ao Lance Core",
        CoreConnection.Mock => "Modo demonstração",
        CoreConnection.Starting => "Iniciando o Lance Core",
        CoreConnection.Unavailable => "Lance Core não encontrado",
        CoreConnection.Stopped => "Lance Core encerrado",
        _ => "Conectando ao Lance Core"
    };

    public bool isConnected => connection is CoreConnection.Connected or CoreConnection.Mock;
    public bool showOffline => !isConnected;
    public bool isUnavailable => connection is CoreConnection.Unavailable or CoreConnection.Stopped;
    public string retryText => connection == CoreConnection.Stopped ? "Iniciar" : "Tentar de novo";
    public bool isWaiting => connection is CoreConnection.Connecting or CoreConnection.Starting;

    public string connectionDetail => connection switch
    {
        CoreConnection.Starting => "O Lance Core faz a captura em segundo plano. Ele leva alguns segundos para abrir.",
        CoreConnection.Unavailable => "Não encontrei o lance-core.exe na pasta do Lance. Sem ele, dá para ver e editar clipes, mas não para criar novos.",
        CoreConnection.Stopped => "Você encerrou o Lance Core, então nada está sendo capturado. Ele só volta quando você clicar em Iniciar ou abrir o Lance de novo.",
        _ => "O Lance Core faz a captura em segundo plano. Sem ele, dá para ver e editar clipes, mas não para criar novos."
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
    }

    bool startupChecked;

    public void applyConfig(Config c)
    {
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
    }

    void onClipSaved(ClipSaved saved)
    {
        _ = clips.refresh();
        Toasts.info($"Clipe salvo: {Format.spanLong((int)Math.Round(saved.seconds))}", "Abrir", () => openClip(saved.path));
    }

    void onRecordingSaved(ClipSaved saved)
    {
        _ = clips.refresh();
        Toasts.info($"Gravação salva: {Format.clock(saved.seconds)}", "Abrir", () => openClip(saved.path));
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
            Toasts.error("Não foi possível abrir o Explorador: " + ex.Message);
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
