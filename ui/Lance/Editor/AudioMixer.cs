using System.Diagnostics;
using NAudio.Wave;
using Lance.Services;

namespace Lance.Editor;

public sealed class MixChannel
{
    public volatile float gain = 1f;
    public volatile bool muted;
    public volatile bool solo;
    internal float currentGain = 1f;
    float peakBits;

    internal void reportPeak(float value)
    {
        if (value > peak) peak = value;
    }

    public float peak
    {
        get => Volatile.Read(ref peakBits);
        private set => Volatile.Write(ref peakBits, value);
    }

    public float takePeak()
    {
        var v = Interlocked.Exchange(ref peakBits, 0f);
        return v;
    }
}

public sealed unsafe class MixerProvider(IReadOnlyList<PcmTrack> tracks, IReadOnlyList<MixChannel> channels) : ISampleProvider
{
    long position;
    long endFrame = long.MaxValue;

    public WaveFormat WaveFormat { get; } = WaveFormat.CreateIeeeFloatWaveFormat(PcmTrack.sampleRate, PcmTrack.channels);

    public long frame
    {
        get => Interlocked.Read(ref position);
        set => Interlocked.Exchange(ref position, Math.Max(0, value));
    }

    public long end
    {
        get => Interlocked.Read(ref endFrame);
        set => Interlocked.Exchange(ref endFrame, value);
    }

    public int Read(Span<float> buffer)
    {
        buffer.Clear();
        var frames = buffer.Length / 2;
        var pos = Interlocked.Read(ref position);
        var stop = Interlocked.Read(ref endFrame);
        var available = (int)Math.Clamp(stop - pos, 0, frames);
        var anySolo = false;
        for (var i = 0; i < channels.Count; i++) anySolo |= channels[i].solo;
        fixed (float* outPtr = buffer)
        {
            for (var t = 0; t < tracks.Count && t < channels.Count; t++)
            {
                var ch = channels[t];
                var audible = !ch.muted && (!anySolo || ch.solo);
                var target = audible ? ch.gain : 0f;
                var g0 = ch.currentGain;
                ch.currentGain = target;
                var track = tracks[t];
                var count = (int)Math.Clamp(track.frames - pos, 0, available);
                if (count <= 0 || (g0 == 0f && target == 0f))
                {
                    continue;
                }
                if (!track.tryAcquire()) continue;
                var peak = 0f;
                try
                {
                    var src = track.samples + pos * 2;
                    var step = (target - g0) / count;
                    var g = g0;
                    for (var f = 0; f < count; f++)
                    {
                        var l = src[f * 2] * g;
                        var r = src[f * 2 + 1] * g;
                        outPtr[f * 2] += l;
                        outPtr[f * 2 + 1] += r;
                        var a = l < 0 ? -l : l;
                        var b = r < 0 ? -r : r;
                        if (a > peak) peak = a;
                        if (b > peak) peak = b;
                        g += step;
                    }
                }
                finally
                {
                    track.release();
                }
                ch.reportPeak(peak);
            }
            for (var i = 0; i < available * 2; i++)
            {
                var v = outPtr[i];
                outPtr[i] = v > 1f ? 1f : v < -1f ? -1f : v;
            }
        }
        Interlocked.Add(ref position, available);
        return buffer.Length;
    }
}

public sealed class AudioOutput : IDisposable
{
    readonly MixerProvider mixer;
    WasapiPlayer? player;
    readonly Stopwatch fallback = new();
    double baseSeconds;
    double bytesPerSecond;
    bool playing;

    public AudioOutput(MixerProvider mixer)
    {
        this.mixer = mixer;
        try
        {
            player = new WasapiPlayerBuilder().WithSharedMode().WithLatency(60).Build();
            player.Init(new NAudio.Wave.SampleProviders.SampleToWaveProvider(mixer));
            bytesPerSecond = player.OutputWaveFormat.AverageBytesPerSecond;
        }
        catch (Exception ex)
        {
            Log.write("áudio indisponível: " + ex.Message);
            player?.Dispose();
            player = null;
        }
    }

    public bool hasDevice => player is not null;

    public double clock
    {
        get
        {
            if (!playing) return baseSeconds;
            if (player is null) return baseSeconds + fallback.Elapsed.TotalSeconds;
            try
            {
                return baseSeconds + player.GetPosition() / bytesPerSecond;
            }
            catch (Exception)
            {
                return baseSeconds + fallback.Elapsed.TotalSeconds;
            }
        }
    }

    public void play(double fromSeconds)
    {
        stopDevice();
        baseSeconds = fromSeconds;
        mixer.frame = (long)Math.Round(fromSeconds * PcmTrack.sampleRate);
        fallback.Restart();
        playing = true;
        try
        {
            player?.Play();
        }
        catch (Exception ex)
        {
            Log.write("play falhou: " + ex.Message);
            player?.Dispose();
            player = null;
        }
    }

    public double pause()
    {
        var at = clock;
        stopDevice();
        baseSeconds = at;
        playing = false;
        return at;
    }

    void stopDevice()
    {
        try
        {
            if (player is not null && player.PlaybackState != PlaybackState.Stopped) player.Stop();
        }
        catch (Exception)
        {
        }
        fallback.Reset();
    }

    public void Dispose()
    {
        playing = false;
        try { player?.Stop(); } catch (Exception) { }
        player?.Dispose();
        player = null;
    }
}
