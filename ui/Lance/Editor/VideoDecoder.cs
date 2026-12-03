using System.Diagnostics;
using System.IO;
using Lance.Services;

namespace Lance.Editor;

public sealed class VideoDecoder : IDisposable
{
    const int slotCount = 6;
    readonly string path;
    readonly double fps;
    readonly double duration;
    readonly byte[][] slots;
    readonly Queue<int> free = new(slotCount);
    readonly Queue<(int slot, double pts)> ready = new(slotCount);
    readonly object gate = new();
    readonly SemaphoreSlim freeCount = new(slotCount, slotCount);
    Process? process;
    Thread? reader;
    CancellationTokenSource? cancel;
    static bool hardwareFailed;
    public readonly int width;
    public readonly int height;
    public int frameBytes => width * height * 4;
    public bool finished { get; private set; }
    public int generation { get; private set; }

    public VideoDecoder(string path, int sourceWidth, int sourceHeight, double fps, int targetWidth = 960, double duration = 0)
    {
        this.path = path;
        this.fps = fps > 0 ? fps : 60;
        this.duration = duration;
        width = Math.Min(targetWidth, sourceWidth > 0 ? sourceWidth : targetWidth) & ~1;
        var aspect = sourceWidth > 0 && sourceHeight > 0 ? sourceHeight / (double)sourceWidth : 9.0 / 16.0;
        height = Math.Max(2, (int)Math.Round(width * aspect / 2) * 2);
        slots = new byte[slotCount][];
        for (var i = 0; i < slotCount; i++)
        {
            slots[i] = new byte[frameBytes];
            free.Enqueue(i);
        }
    }

    List<string> args(double seconds, bool single, bool hardware)
    {
        var a = new List<string> { "-hide_banner", "-loglevel", "error", "-nostdin" };
        if (hardware) a.AddRange(["-hwaccel", "d3d11va"]);
        a.AddRange(["-ss", Ffmpeg.num(Math.Max(0, seconds)), "-i", path, "-map", "0:v:0", "-an", "-sn", "-dn", "-vf", $"scale={width}:{height}:flags=bilinear,format=bgra", "-fps_mode", "passthrough"]);
        if (single) a.AddRange(["-frames:v", "1"]);
        a.AddRange(["-f", "rawvideo", "-pix_fmt", "bgra", "pipe:1"]);
        return a;
    }

    public static bool hardwareDisabled => hardwareFailed;

    public double clampStart(double seconds) => duration > 0 ? Math.Clamp(seconds, 0, Math.Max(0, duration - 1.0 / fps)) : Math.Max(0, seconds);

    public void start(double seconds, bool single)
    {
        seconds = clampStart(seconds);
        stop();
        finished = false;
        generation++;
        cancel = new CancellationTokenSource();
        var token = cancel.Token;
        var hardware = !hardwareFailed;
        var gen = generation;
        reader = new Thread(() => run(seconds, single, hardware, token, gen)) { IsBackground = true, Name = "lance-video", Priority = ThreadPriority.AboveNormal };
        reader.Start();
    }

    void run(double seconds, bool single, bool hardware, CancellationToken token, int gen)
    {
        var produced = 0;
        try
        {
            produced = pump(seconds, single, hardware, token);
            if (produced == 0 && hardware && !token.IsCancellationRequested)
            {
                var soft = pump(seconds, single, false, token);
                if (soft > 0 && !token.IsCancellationRequested)
                {
                    hardwareFailed = true;
                    Log.write("vídeo: d3d11va falhou, usando decodificação por software");
                }
            }
        }
        catch (Exception ex) when (ex is OperationCanceledException or ObjectDisposedException)
        {
        }
        catch (Exception ex)
        {
            Log.write("vídeo: " + ex.Message);
        }
        finally
        {
            if (gen == generation) finished = true;
        }
    }

    int pump(double seconds, bool single, bool hardware, CancellationToken token)
    {
        var info = Ffmpeg.startInfo(Ffmpeg.ffmpeg, args(seconds, single, hardware), true);
        var p = Ffmpeg.launch(info);
        lock (gate) process = p;
        p.ErrorDataReceived += (_, e) => { if (!string.IsNullOrWhiteSpace(e.Data)) Log.write("ffmpeg vídeo: " + e.Data); };
        p.BeginErrorReadLine();
        var stream = p.StandardOutput.BaseStream;
        var k = 0;
        try
        {
            while (!token.IsCancellationRequested)
            {
                freeCount.Wait(token);
                int slot;
                lock (gate) slot = free.Dequeue();
                var buffer = slots[slot];
                var read = 0;
                try
                {
                    while (read < buffer.Length)
                    {
                        var n = stream.Read(buffer, read, buffer.Length - read);
                        if (n <= 0) break;
                        read += n;
                    }
                }
                catch (Exception)
                {
                    read = -1;
                }
                if (read < buffer.Length)
                {
                    lock (gate) free.Enqueue(slot);
                    freeCount.Release();
                    break;
                }
                lock (gate) ready.Enqueue((slot, seconds + k / fps));
                k++;
                if (single) break;
            }
        }
        finally
        {
            Ffmpeg.kill(p);
            try { p.WaitForExit(500); } catch (Exception) { }
            p.Dispose();
            lock (gate)
            {
                if (ReferenceEquals(process, p)) process = null;
            }
        }
        return k;
    }

    public bool tryTake(double clock, bool latestOnly, out byte[]? frame, out int slot, out double pts)
    {
        frame = null;
        slot = -1;
        pts = 0;
        lock (gate)
        {
            while (ready.Count > 0)
            {
                var head = ready.Peek();
                if (!latestOnly && head.pts > clock + 0.5 / fps) break;
                ready.Dequeue();
                if (slot >= 0)
                {
                    free.Enqueue(slot);
                    freeCount.Release();
                }
                slot = head.slot;
                pts = head.pts;
            }
        }
        if (slot < 0) return false;
        frame = slots[slot];
        return true;
    }

    public void release(int slot)
    {
        if (slot < 0) return;
        lock (gate) free.Enqueue(slot);
        freeCount.Release();
    }

    public void stop()
    {
        var c = cancel;
        cancel = null;
        c?.Cancel();
        Process? p;
        lock (gate) p = process;
        Ffmpeg.kill(p);
        var t = reader;
        reader = null;
        if (t is not null && t.IsAlive) t.Join(1500);
        c?.Dispose();
        lock (gate)
        {
            while (ready.Count > 0)
            {
                free.Enqueue(ready.Dequeue().slot);
                freeCount.Release();
            }
        }
    }

    public void Dispose()
    {
        stop();
        freeCount.Dispose();
    }
}
