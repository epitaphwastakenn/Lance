using System.IO;
using System.IO.MemoryMappedFiles;
using Lance.Services;

namespace Lance.Editor;

public sealed class PcmTrack : IDisposable
{
    public const int sampleRate = 48_000;
    public const int channels = 2;
    readonly MemoryMappedFile? map;
    readonly MemoryMappedViewAccessor? view;
    readonly unsafe byte* basePointer;
    readonly object gate = new();
    int leases;
    bool disposed;
    bool released;
    public readonly string file;
    public readonly long frames;

    unsafe PcmTrack(string file)
    {
        this.file = file;
        var length = new FileInfo(file).Length;
        frames = length / (sizeof(float) * channels);
        if (frames <= 0) return;
        map = MemoryMappedFile.CreateFromFile(file, FileMode.Open, null, 0, MemoryMappedFileAccess.Read);
        view = map.CreateViewAccessor(0, 0, MemoryMappedFileAccess.Read);
        byte* p = null;
        view.SafeMemoryMappedViewHandle.AcquirePointer(ref p);
        basePointer = p + view.PointerOffset;
    }

    public unsafe float* samples => (float*)basePointer;
    public double seconds => frames / (double)sampleRate;

    public static PcmTrack open(string file) => new(file);

    public static async Task<List<PcmTrack>> decode(string input, int trackCount, string cacheDir, CancellationToken ct)
    {
        Directory.CreateDirectory(cacheDir);
        var files = Enumerable.Range(0, trackCount).Select(i => Path.Combine(cacheDir, $"a{i}.f32")).ToList();
        var args = new List<string> { "-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-i", input };
        for (var i = 0; i < trackCount; i++)
        {
            args.AddRange(["-map", $"0:a:{i}", "-af", "aresample=async=1:first_pts=0", "-ac", "2", "-ar", sampleRate.ToString(), "-c:a", "pcm_f32le", "-f", "f32le", files[i]]);
        }
        var r = await Ffmpeg.run(Ffmpeg.ffmpeg, args, ct);
        if (r.exitCode != 0) throw new IOException("Não foi possível decodificar o áudio do clipe. " + MediaProbe.firstLine(r.stderr));
        return files.Select(open).ToList();
    }

    public bool isDisposed { get { lock (gate) return disposed; } }

    public bool tryAcquire()
    {
        lock (gate)
        {
            if (disposed) return false;
            leases++;
            return true;
        }
    }

    public void release()
    {
        lock (gate)
        {
            leases--;
            if (disposed && leases == 0) unmap();
        }
    }

    public void Dispose()
    {
        lock (gate)
        {
            if (disposed) return;
            disposed = true;
            if (leases == 0) unmap();
        }
    }

    void unmap()
    {
        if (released) return;
        released = true;
        if (view is not null)
        {
            view.SafeMemoryMappedViewHandle.ReleasePointer();
            view.Dispose();
        }
        map?.Dispose();
    }
}

public sealed unsafe class WaveformPeaks
{
    public const int bucketFrames = 256;
    const int coarse = 32;
    public readonly float[] lows;
    public readonly float[] highs;
    readonly float[] coarseLows;
    readonly float[] coarseHighs;
    public readonly int count;
    readonly double bucketSeconds = bucketFrames / (double)PcmTrack.sampleRate;

    WaveformPeaks(int count)
    {
        this.count = count;
        lows = new float[count];
        highs = new float[count];
        var c = (count + coarse - 1) / coarse;
        coarseLows = new float[c];
        coarseHighs = new float[c];
    }

    public static WaveformPeaks build(PcmTrack track) => build(track, CancellationToken.None);

    public static WaveformPeaks build(PcmTrack track, CancellationToken ct)
    {
        if (!track.tryAcquire()) throw new OperationCanceledException(ct);
        try
        {
            return scan(track, ct);
        }
        finally
        {
            track.release();
        }
    }

    static WaveformPeaks scan(PcmTrack track, CancellationToken ct)
    {
        var buckets = (int)((track.frames + bucketFrames - 1) / bucketFrames);
        var p = new WaveformPeaks(buckets);
        var s = track.samples;
        var total = track.frames * 2;
        for (var b = 0; b < buckets; b++)
        {
            if ((b & 4095) == 0) ct.ThrowIfCancellationRequested();
            long i0 = (long)b * bucketFrames * 2;
            var i1 = Math.Min(total, i0 + bucketFrames * 2);
            float lo = 0, hi = 0;
            for (var i = i0; i < i1; i++)
            {
                var v = s[i];
                if (v < lo) lo = v;
                if (v > hi) hi = v;
            }
            p.lows[b] = Math.Max(-1f, lo);
            p.highs[b] = Math.Min(1f, hi);
        }
        for (var c = 0; c < p.coarseLows.Length; c++)
        {
            float lo = 0, hi = 0;
            var end = Math.Min(buckets, (c + 1) * coarse);
            for (var b = c * coarse; b < end; b++)
            {
                if (p.lows[b] < lo) lo = p.lows[b];
                if (p.highs[b] > hi) hi = p.highs[b];
            }
            p.coarseLows[c] = lo;
            p.coarseHighs[c] = hi;
        }
        return p;
    }

    public void range(double t0, double t1, out float lo, out float hi)
    {
        lo = 0;
        hi = 0;
        var b0 = Math.Max(0, (int)(t0 / bucketSeconds));
        var b1 = Math.Min(count, (int)Math.Ceiling(t1 / bucketSeconds));
        if (b1 <= b0)
        {
            if (b0 < count)
            {
                lo = lows[b0];
                hi = highs[b0];
            }
            return;
        }
        var b = b0;
        while (b < b1 && b % coarse != 0)
        {
            if (lows[b] < lo) lo = lows[b];
            if (highs[b] > hi) hi = highs[b];
            b++;
        }
        while (b + coarse <= b1)
        {
            var c = b / coarse;
            if (coarseLows[c] < lo) lo = coarseLows[c];
            if (coarseHighs[c] > hi) hi = coarseHighs[c];
            b += coarse;
        }
        while (b < b1)
        {
            if (lows[b] < lo) lo = lows[b];
            if (highs[b] > hi) hi = highs[b];
            b++;
        }
    }
}
