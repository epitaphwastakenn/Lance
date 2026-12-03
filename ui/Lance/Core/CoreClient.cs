using System.Collections.Concurrent;
using System.IO;
using System.IO.Pipes;
using System.Text;
using System.Text.Json;
using Lance.Models;
using Lance.Services;

namespace Lance.Core;

public sealed class CoreClient : ICoreClient
{
    static readonly UTF8Encoding utf8 = new(false);
    readonly SynchronizationContext? ui;
    readonly CancellationTokenSource life = new();
    readonly ConcurrentDictionary<long, TaskCompletionSource<JsonElement>> pending = new();
    readonly SemaphoreSlim writeLock = new(1, 1);
    readonly bool autoStart;
    NamedPipeClientStream? pipe;
    SubscribeParams subscription = new() { status = true, levels = false, voice = true };
    long nextId;
    DateTime lastLaunch = DateTime.MinValue;
    volatile bool stoppedByUser;

    public CoreClient(bool autoStart = true)
    {
        ui = SynchronizationContext.Current;
        this.autoStart = autoStart;
    }

    public CoreConnection connection { get; private set; } = CoreConnection.Connecting;
    public bool coreStoppedByUser => stoppedByUser;
    public int? serverProcessId { get; private set; }
    public bool isMock => false;
    public event Action<CoreConnection>? connectionChanged;
    public event Action<Status>? statusReceived;
    public event Action<Levels>? levelsReceived;
    public event Action<ClipSaved>? clipSaved;
    public event Action<ClipSaved>? recordingSaved;
    public event Action<VoiceHeard>? voiceHeard;
    public event Action<CalibrationProgress>? calibrationProgress;
    public event Action<Config>? configChanged;
    public event Action<CoreError>? errorReceived;
    public event Action<UpdateInfo>? updateChanged;
    public event Action? shuttingDown;

    public void start() => _ = Task.Run(runLoop);

    void post(Action action)
    {
        if (ui is null) action();
        else ui.Post(static s => ((Action)s!)(), action);
    }

    void setConnection(CoreConnection value)
    {
        if (connection == value) return;
        connection = value;
        post(() => connectionChanged?.Invoke(value));
    }

    async Task runLoop()
    {
        var delay = 400;
        while (!life.IsCancellationRequested)
        {
            var client = new NamedPipeClientStream(".", Ipc.pipeName, PipeDirection.InOut, PipeOptions.Asynchronous);
            try
            {
                await client.ConnectAsync(1200, life.Token);
            }
            catch (OperationCanceledException)
            {
                client.Dispose();
                return;
            }
            catch (Exception)
            {
                client.Dispose();
                handleUnreachable();
                try { await Task.Delay(delay, life.Token); } catch (OperationCanceledException) { return; }
                delay = Math.Min(delay * 2, 3000);
                continue;
            }
            delay = 400;
            stoppedByUser = false;
            serverProcessId = serverPid(client);
            pipe = client;
            setConnection(CoreConnection.Connected);
            _ = Task.Run(async () =>
            {
                try { await send<JsonElement>(Methods.subscribe, subscription, TimeSpan.FromSeconds(5)); } catch (Exception) { }
            });
            await readLoop(client);
            pipe = null;
            serverProcessId = null;
            client.Dispose();
            foreach (var kv in pending)
            {
                if (pending.TryRemove(kv.Key, out var tcs)) tcs.TrySetException(new CoreException(Loc.t("core.client.disconnected")));
            }
            if (!life.IsCancellationRequested) setConnection(stoppedByUser ? CoreConnection.Stopped : CoreConnection.Connecting);
        }
    }

    static int? serverPid(NamedPipeClientStream client)
    {
        try
        {
            return getNamedPipeServerProcessId(client.SafePipeHandle, out var pid) ? (int)pid : null;
        }
        catch (Exception)
        {
            return null;
        }
    }

    [System.Runtime.InteropServices.DllImport("kernel32.dll", EntryPoint = "GetNamedPipeServerProcessId", SetLastError = true)]
    static extern bool getNamedPipeServerProcessId(Microsoft.Win32.SafeHandles.SafePipeHandle pipe, out uint processId);

    void handleUnreachable()
    {
        if (stoppedByUser)
        {
            setConnection(CoreConnection.Stopped);
            return;
        }
        if (!autoStart)
        {
            setConnection(CoreConnection.Unavailable);
            return;
        }
        if (CoreLocator.isRunning())
        {
            if (connection != CoreConnection.Starting) setConnection(CoreConnection.Connecting);
            return;
        }
        if ((DateTime.UtcNow - lastLaunch).TotalSeconds < 12)
        {
            return;
        }
        lastLaunch = DateTime.UtcNow;
        setConnection(CoreLocator.tryLaunch() ? CoreConnection.Starting : CoreConnection.Unavailable);
    }

    public void launchNow()
    {
        stoppedByUser = false;
        lastLaunch = DateTime.MinValue;
        if (!CoreLocator.isRunning()) setConnection(CoreLocator.tryLaunch() ? CoreConnection.Starting : CoreConnection.Unavailable);
        else setConnection(CoreConnection.Connecting);
    }

    async Task readLoop(NamedPipeClientStream client)
    {
        using var reader = new StreamReader(client, utf8, false, 64 * 1024, true);
        while (!life.IsCancellationRequested)
        {
            string? line;
            try
            {
                line = await reader.ReadLineAsync(life.Token);
            }
            catch (Exception)
            {
                return;
            }
            if (line is null) return;
            if (line.Length == 0) continue;
            try
            {
                handleLine(line);
            }
            catch (Exception ex)
            {
                Log.write("core: mensagem inválida: " + ex.Message);
            }
        }
    }

    void handleLine(string line)
    {
        using var doc = JsonDocument.Parse(line);
        var root = doc.RootElement;
        if (root.TryGetProperty("event", out var ev))
        {
            var data = root.TryGetProperty("data", out var d) ? d : default;
            dispatchEvent(ev.GetString() ?? "", data);
            return;
        }
        if (!root.TryGetProperty("id", out var idElement)) return;
        var id = idElement.GetInt64();
        if (!pending.TryRemove(id, out var tcs)) return;
        var ok = root.TryGetProperty("ok", out var okElement) && okElement.ValueKind == JsonValueKind.True;
        if (ok)
        {
            tcs.TrySetResult(root.TryGetProperty("result", out var r) ? r.Clone() : default);
        }
        else
        {
            var message = root.TryGetProperty("error", out var e) && e.ValueKind == JsonValueKind.String ? e.GetString()! : Loc.t("core.client.refused");
            var code = root.TryGetProperty("errorCode", out var c) && c.ValueKind == JsonValueKind.String ? c.GetString() : null;
            var args = root.TryGetProperty("errorArgs", out var a) && a.ValueKind == JsonValueKind.Array ? a.EnumerateArray().Select(x => x.ValueKind == JsonValueKind.String ? x.GetString() ?? "" : x.ToString()).ToList() : new List<string>();
            tcs.TrySetException(new CoreException(message, code, args));
        }
    }

    void dispatchEvent(string name, JsonElement data)
    {
        switch (name)
        {
            case Events.status:
                var status = data.Deserialize<Status>(Json.options);
                if (status is not null) post(() => statusReceived?.Invoke(status));
                break;
            case Events.levels:
                var levels = data.Deserialize<Levels>(Json.options);
                if (levels is not null) post(() => levelsReceived?.Invoke(levels));
                break;
            case Events.clipSaved:
                var clip = data.Deserialize<ClipSaved>(Json.options);
                if (clip is not null) post(() => clipSaved?.Invoke(clip));
                break;
            case Events.recordingSaved:
                var rec = data.Deserialize<ClipSaved>(Json.options);
                if (rec is not null) post(() => recordingSaved?.Invoke(rec));
                break;
            case Events.voiceHeard:
                var heard = data.Deserialize<VoiceHeard>(Json.options);
                if (heard is not null) post(() => voiceHeard?.Invoke(heard));
                break;
            case Events.calibrationProgress:
                var progress = data.Deserialize<CalibrationProgress>(Json.options);
                if (progress is not null) post(() => calibrationProgress?.Invoke(progress));
                break;
            case Events.configChanged:
                var config = data.Deserialize<Config>(Json.options);
                if (config is not null) post(() => configChanged?.Invoke(config));
                break;
            case Events.error:
                var error = data.ValueKind == JsonValueKind.Object ? data.Deserialize<ErrorEvent>(Json.options) : new ErrorEvent { message = data.ToString() };
                if (error is not null && !string.IsNullOrEmpty(error.message)) post(() => errorReceived?.Invoke(new CoreError(error.message, error.code, error.args ?? new())));
                break;
            case Events.updateChanged:
                var update = data.ValueKind == JsonValueKind.Object ? data.Deserialize<UpdateInfo>(Json.options) : null;
                if (update is not null) post(() => updateChanged?.Invoke(update));
                break;
            case Events.shuttingDown:
            case Events.coreExiting:
                stoppedByUser = true;
                Log.write("core: encerramento anunciado pelo core");
                post(() => shuttingDown?.Invoke());
                break;
        }
    }

    async Task<T> send<T>(string method, object? parameters, TimeSpan timeout)
    {
        var client = pipe;
        if (client is null || !client.IsConnected) throw new CoreException(Loc.t("core.client.notConnected"));
        var id = Interlocked.Increment(ref nextId);
        var tcs = new TaskCompletionSource<JsonElement>(TaskCreationOptions.RunContinuationsAsynchronously);
        pending[id] = tcs;
        var buffer = new MemoryStream(256);
        using (var w = new Utf8JsonWriter(buffer))
        {
            w.WriteStartObject();
            w.WriteNumber("id", id);
            w.WriteString("method", method);
            if (parameters is not null)
            {
                w.WritePropertyName("params");
                JsonSerializer.Serialize(w, parameters, parameters.GetType(), Json.options);
            }
            w.WriteEndObject();
        }
        buffer.WriteByte((byte)'\n');
        await writeLock.WaitAsync();
        try
        {
            await client.WriteAsync(buffer.GetBuffer().AsMemory(0, (int)buffer.Length));
            await client.FlushAsync();
        }
        catch (Exception)
        {
            pending.TryRemove(id, out _);
            throw new CoreException(Loc.t("core.client.writeFailed"));
        }
        finally
        {
            writeLock.Release();
        }
        JsonElement result;
        try
        {
            result = await tcs.Task.WaitAsync(timeout);
        }
        catch (TimeoutException)
        {
            pending.TryRemove(id, out _);
            throw new CoreException(Loc.t("core.client.timeout"));
        }
        if (typeof(T) == typeof(JsonElement)) return (T)(object)result;
        if (result.ValueKind is JsonValueKind.Undefined or JsonValueKind.Null) return default!;
        return result.Deserialize<T>(Json.options)!;
    }

    static readonly TimeSpan normal = TimeSpan.FromSeconds(8);

    public Task<Status> getStatus() => send<Status>(Methods.getStatus, null, normal);
    public Task<Config> getConfig() => send<Config>(Methods.getConfig, null, normal);
    public Task<Config> setConfig(Config config) => send<Config>(Methods.setConfig, config, TimeSpan.FromSeconds(20));
    public Task<List<MonitorInfo>> listMonitors() => send<List<MonitorInfo>>(Methods.listMonitors, null, normal);
    public Task<List<AudioDeviceInfo>> listAudioDevices() => send<List<AudioDeviceInfo>>(Methods.listAudioDevices, null, normal);
    public Task<List<AudioAppInfo>> listAudioApps() => send<List<AudioAppInfo>>(Methods.listAudioApps, null, normal);
    public Task<ClipSaved> clip(int? seconds) => send<ClipSaved>(Methods.clip, new ClipParams { seconds = seconds }, TimeSpan.FromSeconds(90));

    public async Task<string> startRecording()
    {
        var r = await send<RecordingStarted>(Methods.startRecording, null, TimeSpan.FromSeconds(15));
        return r?.path ?? "";
    }

    public Task<ClipSaved> stopRecording() => send<ClipSaved>(Methods.stopRecording, null, TimeSpan.FromSeconds(60));
    public Task<Status> setBufferEnabled(bool enabled) => send<Status>(Methods.setBufferEnabled, new EnabledParams { enabled = enabled }, normal);
    public Task<Status> setVoiceEnabled(bool enabled) => send<Status>(Methods.setVoiceEnabled, new EnabledParams { enabled = enabled }, normal);

    public async Task subscribe(SubscribeParams value)
    {
        subscription = value;
        await send<JsonElement>(Methods.subscribe, value, normal);
    }

    public Task voiceTest(bool enabled) => send<JsonElement>(Methods.voiceTest, new EnabledParams { enabled = enabled }, normal);
    public Task<CalibrationResult> calibrateWakeWord(string word, int samples, string language) => send<CalibrationResult>(Methods.calibrateWakeWord, new CalibrateParams { word = word, samples = samples, language = language }, TimeSpan.FromSeconds(35 * Math.Max(1, samples) + 10));
    public Task<CheckWordsResult> checkWords(List<string> words) => send<CheckWordsResult>(Methods.checkWords, new CheckWordsParams { words = words }, normal);
    public Task shutdown()
    {
        stoppedByUser = true;
        return send<JsonElement>(Methods.shutdown, null, normal);
    }

    public Task<UpdateInfo> getUpdate() => send<UpdateInfo>(Methods.getUpdate, null, normal);
    public Task<UpdateInfo> checkUpdates() => send<UpdateInfo>(Methods.checkUpdates, null, TimeSpan.FromSeconds(35));
    public Task<InstallAccepted> installUpdate() => send<InstallAccepted>(Methods.installUpdate, null, TimeSpan.FromSeconds(15));

    internal void handleLineForTest(string line) => handleLine(line);
    internal void unreachableForTest() => handleUnreachable();

    public void Dispose()
    {
        life.Cancel();
        try { pipe?.Dispose(); } catch (Exception) { }
    }
}
