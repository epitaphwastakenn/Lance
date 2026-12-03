using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Security.Cryptography;
using System.Text;

namespace LanceSetup
{
    public sealed class Payload : IDisposable
    {
        const int trailerSize = 52;
        static readonly byte[] magic = Encoding.ASCII.GetBytes("LANCEPKG");

        FileStream file;
        public string exePath;
        public long exeLength;
        public long zipOffset;
        public long zipLength;
        public byte[] hash;
        public string version = "";
        public long unpackedSize;
        public int fileCount;
        public bool verified;

        public static Payload open(string exePath)
        {
            FileStream fs = null;
            try
            {
                fs = new FileStream(exePath, FileMode.Open, FileAccess.Read, FileShare.Read, 1 << 16);
                if (fs.Length < trailerSize + 64) return close(fs);
                var trailer = new byte[trailerSize];
                fs.Seek(-trailerSize, SeekOrigin.End);
                readExactly(fs, trailer, trailerSize);
                if (!trailer.Skip(trailerSize - magic.Length).SequenceEqual(magic)) return close(fs);
                var zipLength = BitConverter.ToInt64(trailer, 0);
                var metaLength = BitConverter.ToInt32(trailer, 8);
                var hash = new byte[32];
                Array.Copy(trailer, 12, hash, 0, 32);
                var zipOffset = fs.Length - trailerSize - metaLength - zipLength;
                if (zipLength <= 0 || metaLength < 0 || metaLength > 65536 || zipOffset <= 0) throw new SetupError("O instalador está corrompido (cabeçalho do pacote inválido). Baixe o Lance-Setup.exe de novo.");
                var metaBytes = new byte[metaLength];
                fs.Seek(zipOffset + zipLength, SeekOrigin.Begin);
                readExactly(fs, metaBytes, metaLength);
                var p = new Payload { file = fs, exePath = exePath, exeLength = zipOffset, zipOffset = zipOffset, zipLength = zipLength, hash = hash };
                foreach (var line in Encoding.UTF8.GetString(metaBytes).Split('\n'))
                {
                    var at = line.IndexOf('=');
                    if (at <= 0) continue;
                    var key = line.Substring(0, at).Trim();
                    var value = line.Substring(at + 1).Trim();
                    if (key == "version") p.version = value;
                    else if (key == "size") long.TryParse(value, out p.unpackedSize);
                    else if (key == "files") int.TryParse(value, out p.fileCount);
                }
                return p;
            }
            catch (SetupError)
            {
                fs?.Dispose();
                throw;
            }
            catch (Exception ex)
            {
                fs?.Dispose();
                Log.error("lendo o pacote", ex);
                return null;
            }
        }

        static Payload close(FileStream fs)
        {
            fs.Dispose();
            return null;
        }

        static void readExactly(Stream s, byte[] buffer, int count)
        {
            var done = 0;
            while (done < count)
            {
                var n = s.Read(buffer, done, count - done);
                if (n <= 0) throw new EndOfStreamException();
                done += n;
            }
        }

        public void verify(Action<double> progress)
        {
            using (var sha = SHA256.Create())
            {
                var buffer = new byte[1 << 20];
                file.Seek(zipOffset, SeekOrigin.Begin);
                var left = zipLength;
                while (left > 0)
                {
                    var n = file.Read(buffer, 0, (int)Math.Min(buffer.Length, left));
                    if (n <= 0) throw new SetupError("O instalador está incompleto. Baixe o Lance-Setup.exe de novo.");
                    sha.TransformBlock(buffer, 0, n, null, 0);
                    left -= n;
                    progress((zipLength - left) / (double)zipLength);
                }
                sha.TransformFinalBlock(buffer, 0, 0);
                if (!sha.Hash.SequenceEqual(hash)) throw new SetupError("O instalador está corrompido (a verificação SHA-256 falhou). Baixe o Lance-Setup.exe de novo.");
            }
            verified = true;
            Log.write("pacote verificado (SHA-256 " + BitConverter.ToString(hash).Replace("-", "").ToLowerInvariant() + ", " + zipLength + " bytes)");
        }

        public List<string> extract(string targetDir, Action<double, string> progress)
        {
            if (!verified) throw new InvalidOperationException("pacote não verificado");
            var root = Dirs.full(targetDir) + "\\";
            var top = new List<string>();
            var total = Math.Max(1, unpackedSize);
            long done = 0;
            var buffer = new byte[1 << 20];
            using (var zip = new ZipArchive(new SubStream(file, zipOffset, zipLength), ZipArchiveMode.Read, true))
            {
                foreach (var entry in zip.Entries)
                {
                    var relative = entry.FullName.Replace('/', '\\');
                    var dest = Path.GetFullPath(Path.Combine(root, relative));
                    if (!dest.StartsWith(root, StringComparison.OrdinalIgnoreCase)) throw new SetupError("O pacote tem um caminho inválido: " + entry.FullName);
                    var first = relative.Split('\\')[0];
                    if (first.Length > 0 && !top.Contains(first, StringComparer.OrdinalIgnoreCase)) top.Add(first);
                    if (relative.EndsWith("\\"))
                    {
                        Directory.CreateDirectory(dest);
                        continue;
                    }
                    Directory.CreateDirectory(Path.GetDirectoryName(dest));
                    progress(done / (double)total, relative);
                    using (var input = entry.Open())
                    using (var output = new FileStream(dest, FileMode.CreateNew, FileAccess.Write, FileShare.None, 1 << 16))
                    {
                        int n;
                        while ((n = input.Read(buffer, 0, buffer.Length)) > 0)
                        {
                            output.Write(buffer, 0, n);
                            done += n;
                            progress(done / (double)total, relative);
                        }
                    }
                    if (new FileInfo(dest).Length != entry.Length) throw new SetupError("Um arquivo saiu com tamanho errado do pacote: " + relative);
                    File.SetLastWriteTime(dest, entry.LastWriteTime.LocalDateTime);
                }
            }
            return top;
        }

        public void writeUninstaller(string dest) => copyHead(file, exeLength, dest);

        public static void copyHead(Stream source, long length, string dest)
        {
            var buffer = new byte[1 << 16];
            source.Seek(0, SeekOrigin.Begin);
            using (var output = new FileStream(dest, FileMode.Create, FileAccess.Write, FileShare.None))
            {
                var left = length;
                while (left > 0)
                {
                    var n = source.Read(buffer, 0, (int)Math.Min(buffer.Length, left));
                    if (n <= 0) throw new EndOfStreamException();
                    output.Write(buffer, 0, n);
                    left -= n;
                }
            }
        }

        public void Dispose() => file?.Dispose();
    }

    sealed class SubStream : Stream
    {
        readonly Stream inner;
        readonly long start;
        readonly long length;
        long position;

        public SubStream(Stream inner, long start, long length)
        {
            this.inner = inner;
            this.start = start;
            this.length = length;
        }

        public override bool CanRead => true;
        public override bool CanSeek => true;
        public override bool CanWrite => false;
        public override long Length => length;

        public override long Position
        {
            get => position;
            set => position = Math.Max(0, Math.Min(length, value));
        }

        public override int Read(byte[] buffer, int offset, int count)
        {
            var left = length - position;
            if (left <= 0) return 0;
            if (count > left) count = (int)left;
            inner.Seek(start + position, SeekOrigin.Begin);
            var n = inner.Read(buffer, offset, count);
            position += n;
            return n;
        }

        public override long Seek(long offset, SeekOrigin origin)
        {
            var target = origin == SeekOrigin.Begin ? offset : origin == SeekOrigin.Current ? position + offset : length + offset;
            Position = target;
            return position;
        }

        public override void Flush() { }
        public override void SetLength(long value) => throw new NotSupportedException();
        public override void Write(byte[] buffer, int offset, int count) => throw new NotSupportedException();
    }
}
