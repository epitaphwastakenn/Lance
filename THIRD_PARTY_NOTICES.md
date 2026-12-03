# Third-party notices

Lance's source code is licensed under the MIT License (see [`LICENSE`](LICENSE)). This file lists the third-party components that Lance uses, downloads or distributes, with the license of each one. Every component stays under its own license. The full texts are in [`third_party/licenses/`](third_party/licenses/) and, in the distributed package, in the `licenses\` folder.

## Summary

| Component | License | How Lance uses it | In this repository? |
|---|---|---|---|
| FFmpeg 8.1.4 (`lgpl-shared` build) | LGPL-3.0 | Run as a separate process (`ffmpeg.exe`, `ffprobe.exe`) | No; downloaded by `tools/fetch-deps.ps1` |
| Libraries built into FFmpeg | various (see `third_party/licenses/ffmpeg/`) | Part of the FFmpeg DLLs | License texts only |
| Vosk API 0.3.45 (`libvosk.dll`) | Apache-2.0 | Loaded at run time by `lance-voice` | No; downloaded by the script |
| Kaldi, OpenFst | Apache-2.0 | Inside `libvosk.dll` | Texts only |
| OpenBLAS, CLAPACK/LAPACK | BSD-3-Clause | Inside `libvosk.dll` | Texts only |
| libf2c (CLAPACK) | its own notice (`libf2c.Notice`) | Inside `libvosk.dll` | Text only |
| MinGW-w64 winpthreads | MIT / BSD-3-Clause | `libwinpthread-1.dll`, shipped with Vosk | Text only |
| GCC runtime (libgcc, libstdc++) | GPL-3.0 with GCC Runtime Library Exception 3.1 | `libgcc_s_seh-1.dll` and `libstdc++-6.dll`, shipped with Vosk | Texts only |
| Model `vosk-model-small-pt-0.3` | Apache-2.0 | Portuguese speech recognition | No; downloaded by the script |
| Model `vosk-model-small-en-us-0.15` | Apache-2.0 | English speech recognition | No; downloaded by the script |
| NVIDIA `nvEncodeAPI.h` (NVENC API 13.1) | MIT (notice in the file itself) | Header from which the `lance-nvenc` bindings were generated | Yes |
| libfvad / WebRTC VAD (through the `webrtc-vad` 0.4.0 crate) | BSD-3-Clause | Voice activity detection, compiled into `lance-core` | No; comes through `cargo` |
| Rust crates | MIT, Apache-2.0, ISC, Zlib, 0BSD, Unlicense, Unicode-3.0 | Dependencies of `lance-core` | No; come through `cargo` |
| WPF-UI 4.3.0 | MIT | Interface (WPF) | No; comes through NuGet |
| NAudio 3.3.0 (Core, Wasapi, WinMM, Midi) | MIT | Audio in the editor | No; comes through NuGet |

## FFmpeg

Lance uses FFmpeg 8.1.4 in a Windows x64 `lgpl-shared` build from the [FFmpeg-Builds](https://github.com/FFmpeg-Builds/FFmpeg-Builds) project (commit `451e14d68f79cb7aa7916ff7f50961fc306ffb1f`, asset `ffmpeg-n8.1-latest-win64-lgpl-shared-8.1.zip` of the `latest` release uploaded on 2026-12-02, mirrored in the `deps-1` release of this repository, SHA-256 `41db09c49929ba60c95196710cb223cf989c91d9af17bc42222d884847bb2b6d`). The build is configured with `--enable-version3`, without `--enable-gpl` and without `--enable-nonfree`, and is therefore under the [GNU Lesser General Public License, version 3](https://www.gnu.org/licenses/lgpl-3.0.html).

- Lance runs `ffmpeg.exe` and `ffprobe.exe` as separate programs. No Lance code links against the FFmpeg libraries.
- Corresponding source code: FFmpeg tag `n8.1.4` (<https://github.com/FFmpeg/FFmpeg/tree/n8.1.4>) plus the FFmpeg-Builds commit above, which pins the version of every built-in library and the patches applied.
- The full configure line and the pinned version of each built-in library are in [`third_party/licenses/ffmpeg/build.json`](third_party/licenses/ffmpeg/build.json), with each library's license files in the folders next to it.
- Because FFmpeg is an external executable, you can replace it with another compatible build.

## Vosk and the voice models

- [Vosk API](https://github.com/alphacep/vosk-api) 0.3.45, Apache License 2.0, Copyright Alpha Cephei Inc.
- Components inside `libvosk.dll`: Kaldi (Apache-2.0), OpenFst (Apache-2.0), OpenBLAS (BSD-3-Clause), CLAPACK (BSD-3-Clause) and libf2c. The list with repositories and revisions is in [`third_party/licenses/vosk/components.json`](third_party/licenses/vosk/components.json).
- MinGW-w64 runtime DLLs shipped with Vosk: `libwinpthread-1.dll` (winpthreads, MIT / BSD-3-Clause) and `libgcc_s_seh-1.dll` / `libstdc++-6.dll` (GPL-3.0 with GCC Runtime Library Exception 3.1).
- Models `vosk-model-small-pt-0.3` (Brazilian Portuguese, folder `models\vosk-pt`) and `vosk-model-small-en-us-0.15` (US English, folder `models\vosk-en`) from Alpha Cephei (<https://alphacephei.com/vosk/models>), distributed under the Apache License 2.0 as stated on the models page, and used unmodified. The models page publishes no checksums, so `tools/fetch-deps.ps1` pins the SHA-256 of each zip (listed in [`third_party/licenses/README.md`](third_party/licenses/README.md#voice-models)). In the package, see `licenses\Voice-models.txt` and `licenses\Apache-2.0.txt`.

## NVIDIA Video Codec SDK (header only)

The file [`third_party/nvenc/nvEncodeAPI.h`](third_party/nvenc/nvEncodeAPI.h) (NVENC API 13.1) and [`crates/lance-nvenc/src/sys.rs`](crates/lance-nvenc/src/sys.rs), generated from it, carry the notice "Copyright (c) 2010-2026 NVIDIA Corporation" with an MIT-style permission that applies to that header only. The full text is at the top of those files and must not be removed.

Lance does not distribute the NVIDIA SDK or any NVIDIA DLL. It loads `nvEncodeAPI64.dll`, which is part of the graphics driver, at run time.

## Voice activity detection (WebRTC VAD)

The `webrtc-vad` 0.4.0 crate (MIT) compiles libfvad, under the BSD-3-Clause license:

```
Copyright (c) 2011, The WebRTC project authors. All rights reserved.
Copyright (c) 2016 Daniel Pirch.
```

The license text and the `PATENTS` file of libfvad come with the crate (`resources/libfvad/LICENSE` and `resources/libfvad/PATENTS`).

## Rust crates

Direct dependencies (versions from `Cargo.lock`):

| Crate | Version | License |
|---|---|---|
| anyhow | 1.0.105 | MIT OR Apache-2.0 |
| log | 0.4.35 | MIT OR Apache-2.0 |
| serde | 1.0.229 | MIT OR Apache-2.0 |
| serde_json | 1.0.154 | MIT OR Apache-2.0 |
| libloading | 0.9.1 | ISC |
| crossbeam-channel | 0.5.17 | MIT OR Apache-2.0 |
| parking_lot | 0.13.0 | MIT OR Apache-2.0 |
| memchr | 2.8.3 | Unlicense OR MIT |
| windows, windows-core | 0.101.0 | MIT OR Apache-2.0 |
| webrtc-vad | 0.4.0 | MIT |
| png (tests only) | 0.18.1 | MIT OR Apache-2.0 |

The transitive dependencies use MIT OR Apache-2.0, with these exceptions: adler2 (0BSD OR MIT OR Apache-2.0), miniz_oxide (MIT OR Zlib OR Apache-2.0), zlib-rs (Zlib), simd-adler32 and zmij (MIT) and unicode-ident ((MIT OR Apache-2.0) AND Unicode-3.0). `tools/package.ps1` generates `licenses\Rust-crates.txt` in the package from `cargo metadata`, with the complete list.

HTTPS for updates and SHA-256 use Windows itself (WinHTTP and CNG through the `windows` crate); no extra networking or cryptography library is included.

## .NET packages (NuGet)

- [WPF-UI](https://github.com/lepoco/wpfui) 4.3.0 (and WPF-UI.Abstractions), MIT.
- [NAudio](https://github.com/naudio/NAudio) 3.3.0 (NAudio.Core, NAudio.Wasapi, NAudio.WinMM, NAudio.Midi), MIT.

.NET 10, the .NET Framework 4.8 used by the installer, and WPF are Microsoft's and are not in this repository. The interface uses the system fonts (Segoe UI), which Lance does not distribute.

## Getting what is not in the repository

Run `tools\fetch-deps.ps1`. It downloads FFmpeg, Vosk and the Portuguese and English voice models into `third_party\`, and checks each zip against the SHA-256 pinned in the script. These binaries are not part of the git tree.

The same four archives are mirrored, unmodified, in the `deps-1` prerelease of this repository, which `fetch-deps.ps1` tries before the original sites. The Lance releases (`Lance-Setup.exe` and the portable zip) include FFmpeg, Vosk, both voice models and the `licenses\` folder. Whoever redistributes a package with FFmpeg must be able to provide the corresponding source code described above.
