using System.Collections.ObjectModel;
using System.Diagnostics;
using System.IO;
using System.Security.Cryptography;
using System.Text;
using System.Windows;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using Lance.Controls;
using Lance.Editor;
using Lance.Models;
using Lance.Services;
using Trigger = Lance.Models.Trigger;

namespace Lance.ViewModels;

public sealed class EditorTrackVm : Observable, ITimelineTrack
{
    readonly EditorViewModel editor;

    public EditorTrackVm(EditorViewModel editor, int index, string id, string name, double volumeDb, bool muted)
    {
        this.editor = editor;
        this.index = index;
        this.id = id;
        this.name = name;
        channel.gain = gainOf(volumeDb);
        channel.currentGain = channel.gain;
        channel.muted = muted;
        this.volumeDb = volumeDb;
        this.muted = muted;
    }

    public MixChannel channel { get; } = new();
    public int index { get; }
    public string id { get; }
    public string name { get; }
    public bool fallbackName { get; init; }

    public static float gainOf(double db) => (float)Math.Pow(10, db / 20);

    public WaveformPeaks? peaks { get; set => set(ref field, value); }

    public double volumeDb
    {
        get;
        set
        {
            value = Math.Round(Math.Clamp(value, -60, 12), 1);
            if (!set(ref field, value)) return;
            channel.gain = gainOf(value);
            raise(nameof(volumeText));
            raise(nameof(lufsText));
            raise(nameof(peakText));
            editor.onMixChanged();
        }
    }

    public bool muted
    {
        get;
        set
        {
            if (!set(ref field, value)) return;
            channel.muted = value;
            editor.onMixChanged();
            editor.onAudibilityChanged();
        }
    }

    public bool solo
    {
        get;
        set
        {
            if (!set(ref field, value)) return;
            channel.solo = value;
            editor.onAudibilityChanged();
        }
    }

    public bool audible => !muted && (!editor.anySolo || solo);
    public void raiseAudible() => raise(nameof(audible));

    public string volumeText => Format.db(volumeDb);
    public double level { get; set => set(ref field, value); } = -100;
    public double peakHold { get; set => set(ref field, value); } = -100;
    internal double holdUntil;

    public double measuredLufs { get; private set; } = double.NegativeInfinity;
    public double measuredPeak { get; private set; } = double.NegativeInfinity;
    public bool measuring { get; set { set(ref field, value); raise(nameof(lufsText)); raise(nameof(peakText)); } }

    public void setMeasured(LoudnessResult r)
    {
        measuredLufs = r.integrated;
        measuredPeak = r.truePeak;
        measuring = false;
        raise(nameof(lufsText));
        raise(nameof(peakText));
    }

    public string lufsText => double.IsFinite(measuredLufs) ? Format.number(measuredLufs + volumeDb) + " LUFS" : measuring ? Loc.t("editor.measuring") : Loc.t("editor.silence");
    public string peakText => double.IsFinite(measuredPeak) ? Loc.f("editor.peak", Format.number(measuredPeak + volumeDb)) : "";

    public void relocalize()
    {
        raise(nameof(lufsText));
        raise(nameof(peakText));
        raise(nameof(volumeText));
    }
}

public sealed class EditorViewModel : Observable, IDisposable
{
    readonly ShellViewModel shell;
    readonly DispatcherTimer saveTimer = new() { Interval = TimeSpan.FromMilliseconds(800) };
    readonly DispatcherTimer mixTimer = new() { Interval = TimeSpan.FromMilliseconds(700) };
    readonly DispatcherTimer trackTimer = new() { Interval = TimeSpan.FromMilliseconds(700) };
    readonly Stopwatch clock = Stopwatch.StartNew();
    List<PcmTrack> pcm = new();
    MixerProvider? mixer;
    AudioOutput? audio;
    VideoDecoder? video;
    WriteableBitmap? bitmap;
    CancellationTokenSource? loadCts;
    CancellationTokenSource? mixCts;
    CancellationTokenSource? trackCts;
    Task? peaksTask;
    int loadGeneration;
    ClipMeta? meta;
    MediaInfo? media;
    string? cacheDir;
    bool ticking;
    bool stillActive;
    double? nextStill;
    double lastUi;
    double lastMeter;
    bool dirty;
    bool suppress;

    public EditorViewModel(ShellViewModel shell)
    {
        this.shell = shell;
        saveTimer.Tick += (_, _) => { saveTimer.Stop(); save(); };
        mixTimer.Tick += (_, _) => { mixTimer.Stop(); _ = measureMix(); };
        trackTimer.Tick += (_, _) => { trackTimer.Stop(); _ = measureTracks(); };
        playPauseCommand = new Command(togglePlay, () => audioReady);
        seekCommand = new Command(p => { if (p is double t) seek(t); });
        setInCommand = new Command(() => trimIn = position, () => isLoaded);
        setOutCommand = new Command(() => trimOut = position, () => isLoaded);
        resetTrimCommand = new Command(() => { trimIn = 0; trimOut = duration; }, () => isLoaded);
        normalizeCommand = new AsyncCommand(normalize, () => audioReady && tracks.Count > 0);
        exportCommand = new AsyncCommand(openExport, () => isLoaded);
        backCommand = new Command(() => shell.navigate(shell.clips));
        zoomInCommand = new Command(() => zoom = Math.Min(64, zoom * 2), () => isLoaded);
        zoomOutCommand = new Command(() => zoom = Math.Max(1, zoom / 2), () => isLoaded);
        showInFolderCommand = new Command(() => ShellViewModel.showInFolder(path), () => isLoaded);
        stepCommand = new Command(p => step(p is string s && double.TryParse(s, System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out var v) ? v : 1));
        openClipCommand = new Command(p => { if (p is ClipItemVm c) shell.openClip(c.path); });
    }

    public ICommand playPauseCommand { get; }
    public ICommand seekCommand { get; }
    public ICommand setInCommand { get; }
    public ICommand setOutCommand { get; }
    public ICommand resetTrimCommand { get; }
    public ICommand normalizeCommand { get; }
    public ICommand exportCommand { get; }
    public ICommand backCommand { get; }
    public ICommand zoomInCommand { get; }
    public ICommand zoomOutCommand { get; }
    public ICommand showInFolderCommand { get; }
    public ICommand stepCommand { get; }
    public ICommand openClipCommand { get; }

    public ObservableCollection<EditorTrackVm> tracks { get; } = new();
    public ShellViewModel shellVm => shell;
    public string path { get; private set => set(ref field, value); } = "";
    public string title { get; private set => set(ref field, value); } = "";
    public string subtitle { get; private set => set(ref field, value); } = "";
    public bool isLoaded { get; private set { set(ref field, value); raise(nameof(isEmpty)); } }
    public bool isEmpty => !isLoaded && !isLoading;
    public bool isLoading { get; private set { set(ref field, value); raise(nameof(isEmpty)); } }
    public bool audioReady { get; private set => set(ref field, value); }
    public string? loadError { get; private set => set(ref field, value); }
    public string statusText { get; private set => set(ref field, value); } = "";
    public ImageSource? frame { get; private set => set(ref field, value); }
    public bool isPlaying { get; private set => set(ref field, value); }
    public int waveVersion { get; private set => set(ref field, value); }
    public double duration { get; private set { set(ref field, value); raise(nameof(durationText)); } }
    public string durationText => Format.precise(duration);
    public string positionText => Format.precise(position);
    public double fps => media?.fps ?? 60;
    public bool anySolo => tracks.Any(t => t.solo);
    public string mixLufsText { get; private set => set(ref field, value); } = "";
    public string mixPeakText { get; private set => set(ref field, value); } = "";
    public bool mixMeasuring { get; private set => set(ref field, value); }
    public double mixLufs { get; private set; } = double.NegativeInfinity;
    double effectiveOut => trimOut > trimIn ? trimOut : duration;

    public double position
    {
        get;
        private set
        {
            if (set(ref field, value)) raise(nameof(positionText));
        }
    }

    public double trimIn
    {
        get;
        set
        {
            value = Math.Clamp(value, 0, Math.Max(0, (trimOut > 0 ? trimOut : duration) - 0.2));
            if (!set(ref field, value)) return;
            trimChanged();
        }
    }

    public double trimOut
    {
        get;
        set
        {
            value = Math.Clamp(value, Math.Min(duration, trimIn + 0.2), duration);
            if (!set(ref field, value)) return;
            trimChanged();
        }
    }

    public string selectionText => Loc.f("editor.selection", Format.precise(trimIn), Format.precise(effectiveOut));
    public string selectionLength => Loc.f("editor.selected", Format.number(effectiveOut - trimIn, "0.0"));

    public double viewStart { get; set => set(ref field, value); }

    public double viewLength
    {
        get;
        set
        {
            if (!set(ref field, value) || suppress) return;
            suppress = true;
            zoom = value > 0 && duration > 0 ? Math.Clamp(duration / value, 1, 64) : 1;
            suppress = false;
        }
    }

    public double zoom
    {
        get;
        set
        {
            value = Math.Clamp(value, 1, 64);
            if (!set(ref field, value)) return;
            raise(nameof(zoomText));
            if (suppress) return;
            suppress = true;
            var len = value <= 1.001 ? 0 : duration / value;
            viewLength = len;
            viewStart = len <= 0 ? 0 : Math.Clamp(position - len / 2, 0, duration - len);
            suppress = false;
        }
    } = 1;

    public string zoomText => Format.number(zoom, zoom < 10 ? "0.#" : "0") + "×";

    void trimChanged()
    {
        if (suppress) return;
        raise(nameof(selectionText));
        raise(nameof(selectionLength));
        if (mixer is not null) mixer.end = (long)(effectiveOut * PcmTrack.sampleRate);
        dirty = true;
        restart(saveTimer);
        restart(trackTimer);
        restart(mixTimer);
    }

    static void restart(DispatcherTimer t)
    {
        t.Stop();
        t.Start();
    }

    public void onMixChanged()
    {
        if (suppress) return;
        dirty = true;
        restart(saveTimer);
        restart(mixTimer);
    }

    public void onAudibilityChanged()
    {
        foreach (var t in tracks) t.raiseAudible();
        waveVersion++;
    }

    public async Task load(string clipPath)
    {
        if (isLoaded && string.Equals(path, clipPath, StringComparison.OrdinalIgnoreCase)) return;
        unload();
        var gen = ++loadGeneration;
        loadCts = new CancellationTokenSource();
        var ct = loadCts.Token;
        bool stale() => gen != loadGeneration || ct.IsCancellationRequested;
        path = clipPath;
        title = titleFor(clipPath);
        isLoading = true;
        loadError = null;
        setStatus("editor.opening");
        try
        {
            var info = await MediaProbe.probe(clipPath, ct);
            if (stale()) return;
            media = info;
            meta = Sidecar.read(clipPath);
            suppress = true;
            duration = info.duration > 0 ? info.duration : meta?.durationSeconds ?? 0;
            for (var i = 0; i < info.audio.Count; i++)
            {
                var mt = meta?.tracks.FirstOrDefault(t => t.index == i);
                var id = mt?.id is { Length: > 0 } x ? x : $"a{i}";
                var name = mt?.name is { Length: > 0 } n ? n : info.audio[i].title is { Length: > 0 } tt ? tt : null;
                var mix = meta?.mix.FirstOrDefault(m => m.trackId == id);
                tracks.Add(new EditorTrackVm(this, i, id, name ?? Loc.f("tracks.numbered", i + 1), mix?.volumeDb ?? 0, mix?.muted ?? false) { fallbackName = name is null });
            }
            trimOut = duration;
            trimIn = 0;
            if (meta?.trim is { } trim && trim.outSeconds > trim.inSeconds)
            {
                trimOut = Math.Min(duration, trim.outSeconds);
                trimIn = Math.Max(0, trim.inSeconds);
            }
            suppress = false;
            raise(nameof(selectionText));
            raise(nameof(selectionLength));
            zoom = 1;
            position = trimIn;
            subtitle = subtitleFor(info);
            if (info.hasVideo)
            {
                video = new VideoDecoder(clipPath, info.width, info.height, info.fps, 960, duration);
                bitmap = new WriteableBitmap(video.width, video.height, 96, 96, PixelFormats.Bgra32, null);
                frame = bitmap;
                requestStill(position);
            }
            isLoaded = true;
            isLoading = false;
            setStatus("editor.preparingAudio");
            waveVersion++;
            cacheDir = Path.Combine(Paths.cache, cacheKey(clipPath) + "-" + gen);
            if (info.audio.Count > 0)
            {
                var decoded = await PcmTrack.decode(clipPath, info.audio.Count, cacheDir, ct);
                if (stale())
                {
                    foreach (var p in decoded) p.Dispose();
                    return;
                }
                pcm = decoded;
                var building = Task.Run(() => decoded.Select(t => WaveformPeaks.build(t, ct)).ToList(), ct);
                peaksTask = building;
                var peaks = await building;
                if (stale()) return;
                for (var i = 0; i < tracks.Count && i < peaks.Count; i++) tracks[i].peaks = peaks[i];
            }
            if (stale()) return;
            audio?.Dispose();
            mixer = new MixerProvider(pcm, tracks.Select(t => t.channel).ToList()) { end = (long)(effectiveOut * PcmTrack.sampleRate) };
            audio = new AudioOutput(mixer);
            audioReady = true;
            setStatus(audio.hasDevice || pcm.Count == 0 ? null : "editor.noOutput");
            waveVersion++;
            CommandManager.InvalidateRequerySuggested();
            _ = measureTracks();
            _ = measureMix();
        }
        catch (OperationCanceledException)
        {
        }
        catch (Exception ex)
        {
            if (gen != loadGeneration) return;
            Log.write("editor: " + ex);
            loadError = ex.Message;
            isLoading = false;
            setStatus(null);
            Toasts.error(ex.Message);
        }
    }

    static string titleFor(string clipPath)
    {
        var name = Path.GetFileNameWithoutExtension(clipPath);
        return Format.isDefaultName(name) ? Format.friendlyDate(Format.parseClipName(name) ?? File.GetCreationTime(clipPath)) : name;
    }

    static string subtitleFor(MediaInfo info)
    {
        var codec = info.videoCodec switch { "hevc" => "HEVC", "h264" => "H.264", "av1" => "AV1", var c => c.ToUpperInvariant() };
        var trackWord = Loc.plural("plural.audioTrack", info.audio.Count);
        return info.hasVideo ? $"{Format.resolution(info.width, info.height)}, {Math.Round(info.fps):0} fps, {codec}, {trackWord}" : trackWord;
    }

    string? statusKey;

    void setStatus(string? key)
    {
        statusKey = key;
        statusText = key is null ? "" : Loc.t(key);
    }

    LoudnessResult? mixResult;

    void renderMix()
    {
        if (mixMeasuring)
        {
            mixLufsText = Loc.t("editor.measuring");
            return;
        }
        if (mixResult is not { } r) return;
        mixLufsText = r.valid ? Format.number(r.integrated) + " LUFS" : Loc.t("editor.silence");
        mixPeakText = double.IsFinite(r.truePeak) ? Loc.f("editor.peak", Format.number(r.truePeak)) : "";
    }

    public void relocalize()
    {
        foreach (var t in tracks) t.relocalize();
        raise(nameof(selectionText));
        raise(nameof(selectionLength));
        setStatus(statusKey);
        renderMix();
        if (!string.IsNullOrEmpty(path)) title = titleFor(path);
        if (media is not null) subtitle = subtitleFor(media);
    }

    static string cacheKey(string p)
    {
        var f = new FileInfo(p);
        var raw = p.ToLowerInvariant() + "|" + (f.Exists ? f.Length + "|" + f.LastWriteTimeUtc.Ticks : "");
        return Convert.ToHexString(SHA1.HashData(Encoding.UTF8.GetBytes(raw)))[..16];
    }

    public void unload()
    {
        if (dirty) save();
        pausePlayback();
        stopTicking();
        loadCts?.Cancel();
        mixCts?.Cancel();
        trackCts?.Cancel();
        saveTimer.Stop();
        mixTimer.Stop();
        trackTimer.Stop();
        video?.Dispose();
        video = null;
        audio?.Dispose();
        audio = null;
        mixer = null;
        var old = pcm;
        pcm = new();
        foreach (var p in old) p.Dispose();
        var building = peaksTask;
        peaksTask = null;
        if (cacheDir is not null)
        {
            var dir = cacheDir;
            _ = Task.Run(() => deleteCache(dir, building));
        }
        cacheDir = null;
        tracks.Clear();
        meta = null;
        media = null;
        bitmap = null;
        frame = null;
        audioReady = false;
        isLoaded = false;
        isLoading = false;
        path = "";
        title = "";
        subtitle = "";
        mixLufs = double.NegativeInfinity;
        mixLufsText = "";
        mixPeakText = "";
        mixResult = null;
        dirty = false;
        stillActive = false;
        nextStill = null;
    }

    static async Task deleteCache(string dir, Task? building)
    {
        if (building is not null)
        {
            try { await building; } catch (Exception) { }
        }
        for (var attempt = 0; attempt < 6; attempt++)
        {
            try
            {
                if (Directory.Exists(dir)) Directory.Delete(dir, true);
                return;
            }
            catch (Exception)
            {
                await Task.Delay(250);
            }
        }
    }

    void togglePlay()
    {
        if (isPlaying) pausePlayback();
        else play();
    }

    public void play()
    {
        if (!audioReady || audio is null) return;
        var from = position;
        if (from >= effectiveOut - 0.05 || from < trimIn) from = trimIn;
        mixer!.end = (long)(effectiveOut * PcmTrack.sampleRate);
        stillActive = false;
        nextStill = null;
        video?.start(from, false);
        audio.play(from);
        position = from;
        isPlaying = true;
        startTicking();
    }

    public void pausePlayback()
    {
        if (!isPlaying) return;
        var at = audio?.pause() ?? position;
        video?.stop();
        isPlaying = false;
        position = Math.Clamp(at, 0, effectiveOut);
    }

    public void seek(double t)
    {
        if (!isLoaded) return;
        t = Math.Clamp(t, 0, duration);
        position = t;
        if (isPlaying)
        {
            if (t >= effectiveOut - 0.05 || t < trimIn)
            {
                pausePlayback();
                position = t;
                requestStill(t);
                return;
            }
            video?.start(t, false);
            audio?.play(t);
        }
        else
        {
            requestStill(t);
        }
    }

    void step(double frames)
    {
        if (!isLoaded) return;
        pausePlayback();
        seek(position + frames / Math.Max(1, fps));
    }

    void requestStill(double t)
    {
        if (video is null) return;
        if (stillActive)
        {
            nextStill = t;
            return;
        }
        stillActive = true;
        nextStill = null;
        video.start(t, true);
        startTicking();
    }

    void startTicking()
    {
        if (ticking) return;
        ticking = true;
        CompositionTarget.Rendering += onRendering;
    }

    void stopTicking()
    {
        if (!ticking) return;
        ticking = false;
        CompositionTarget.Rendering -= onRendering;
    }

    void present(byte[] data)
    {
        if (bitmap is null || video is null) return;
        bitmap.WritePixels(new Int32Rect(0, 0, video.width, video.height), data, video.width * 4, 0);
    }

    void onRendering(object? sender, EventArgs e)
    {
        var now = clock.Elapsed.TotalSeconds;
        var busy = false;
        if (isPlaying && audio is not null)
        {
            busy = true;
            var t = audio.clock;
            if (t >= effectiveOut)
            {
                pausePlayback();
                position = effectiveOut;
            }
            else
            {
                if (video is not null && video.tryTake(t, false, out var data, out var slot, out _))
                {
                    present(data!);
                    video.release(slot);
                }
                if (now - lastUi >= 1.0 / 60)
                {
                    lastUi = now;
                    position = t;
                    if (viewLength > 0 && (t > viewStart + viewLength * 0.97 || t < viewStart)) viewStart = Math.Clamp(t - viewLength * 0.03, 0, Math.Max(0, duration - viewLength));
                }
            }
        }
        else if (stillActive && video is not null)
        {
            busy = true;
            if (video.tryTake(0, true, out var data, out var slot, out _))
            {
                present(data!);
                video.release(slot);
                stillActive = false;
            }
            else if (video.finished)
            {
                stillActive = false;
            }
            if (!stillActive && nextStill is double n)
            {
                nextStill = null;
                requestStill(n);
            }
        }
        if (now - lastMeter >= 1.0 / 30)
        {
            var dt = lastMeter == 0 ? 0 : now - lastMeter;
            lastMeter = now;
            busy |= updateMeters(now, dt);
        }
        if (!busy && !stillActive) stopTicking();
    }

    bool updateMeters(double now, double dt)
    {
        var active = false;
        foreach (var t in tracks)
        {
            var p = t.channel.takePeak();
            var db = p > 1e-6f ? 20 * Math.Log10(p) : -100;
            var next = Math.Max(db, t.level - 30 * dt);
            if (next < -70) next = -100;
            t.level = next;
            if (db >= t.peakHold || now > t.holdUntil)
            {
                t.peakHold = db >= t.peakHold ? db : Math.Max(-100, t.peakHold - 20 * dt);
                if (db >= t.peakHold - 0.01) t.holdUntil = now + 1.2;
            }
            if (t.level > -100 || t.peakHold > -100) active = true;
        }
        return active;
    }

    async Task measureTracks()
    {
        if (!isLoaded || media is null || media.audio.Count == 0) return;
        trackCts?.Cancel();
        trackCts = new CancellationTokenSource();
        var ct = trackCts.Token;
        var file = path;
        var a = trimIn;
        var b = effectiveOut;
        foreach (var t in tracks) t.measuring = true;
        try
        {
            var results = await Task.WhenAll(tracks.Select(t => Loudness.track(file, t.index, a, b, ct)));
            if (ct.IsCancellationRequested) return;
            for (var i = 0; i < tracks.Count && i < results.Length; i++) tracks[i].setMeasured(results[i]);
        }
        catch (OperationCanceledException)
        {
        }
        catch (Exception ex)
        {
            Log.write("loudness: " + ex.Message);
            foreach (var t in tracks) t.measuring = false;
        }
    }

    List<TrackMix> currentMix() => tracks.Select(t => new TrackMix { index = t.index, volumeDb = (float)t.volumeDb, muted = t.muted }).ToList();

    async Task<LoudnessResult?> measureMix()
    {
        if (!isLoaded || media is null || media.audio.Count == 0) return null;
        mixCts?.Cancel();
        mixCts = new CancellationTokenSource();
        var ct = mixCts.Token;
        mixMeasuring = true;
        renderMix();
        try
        {
            var r = await Loudness.mix(path, currentMix(), media.audio.Count, trimIn, effectiveOut, ct);
            if (ct.IsCancellationRequested) return null;
            mixLufs = r.integrated;
            mixResult = r;
            mixMeasuring = false;
            renderMix();
            return r;
        }
        catch (OperationCanceledException)
        {
            return null;
        }
        catch (Exception ex)
        {
            Log.write("loudness mix: " + ex.Message);
            mixMeasuring = false;
            mixResult = null;
            mixLufsText = "";
            return null;
        }
    }

    async Task normalize()
    {
        mixTimer.Stop();
        for (var i = 0; i < 3; i++)
        {
            var r = await measureMix();
            if (r is null) return;
            if (!r.valid)
            {
                Toasts.error(Loc.t("editor.nothingToNormalize"));
                return;
            }
            var delta = -14 - r.integrated;
            if (Math.Abs(delta) < 0.25) break;
            var changed = false;
            suppress = true;
            foreach (var t in tracks.Where(t => !t.muted))
            {
                var before = t.volumeDb;
                t.volumeDb = before + delta;
                changed |= Math.Abs(t.volumeDb - before) > 0.01;
            }
            suppress = false;
            if (!changed) break;
        }
        dirty = true;
        save();
        var final = await measureMix();
        if (final?.valid == true) Toasts.info(Loc.f("editor.normalized", Format.number(final.integrated)));
    }

    async Task openExport()
    {
        if (media is null) return;
        pausePlayback();
        save();
        var request = new ExportRequest { input = path, preset = ExportPreset.Share, inSeconds = trimIn, outSeconds = effectiveOut, tracks = currentMix(), media = media };
        await shell.showDialog(new ExportDialogVm(request));
    }

    void save()
    {
        saveTimer.Stop();
        if (!dirty || media is null || string.IsNullOrEmpty(path)) return;
        dirty = false;
        try
        {
            var m = meta ?? new ClipMeta
            {
                createdAt = (Format.parseClipName(Path.GetFileNameWithoutExtension(path)) ?? File.GetCreationTime(path)).ToString("yyyy-MM-ddTHH:mm:sszzz"),
                kind = Paths.isUnder(path, Paths.recordingsDirectory(shell.config)) ? "recording" : "clip",
                durationSeconds = duration,
                trigger = Trigger.Ui,
                video = new ClipVideo { codec = media.videoCodec, width = media.width, height = media.height, fps = media.fps },
                tracks = tracks.Select(t => new ClipTrack { index = t.index, id = t.id, name = t.fallbackName ? "" : t.name }).ToList()
            };
            m.trim = trimIn <= 0.001 && effectiveOut >= duration - 0.001 ? null : new ClipTrim { inSeconds = Math.Round(trimIn, 3), outSeconds = Math.Round(effectiveOut, 3) };
            m.mix = tracks.Select(t => new ClipMix { trackId = t.id, volumeDb = (float)t.volumeDb, muted = t.muted }).ToList();
            Sidecar.write(path, m);
            meta = m;
        }
        catch (Exception ex)
        {
            Log.write("sidecar: " + ex.Message);
            Toasts.error(Loc.f("editor.saveFailed", ex.Message));
        }
    }

    public void Dispose() => unload();
}
