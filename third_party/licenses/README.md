# Third-party license sources

`tools/package.ps1` builds `dist/Lance/licenses` from this folder. Everything here is text; no binaries.

| Path | What | Where it came from |
|---|---|---|
| `GPL-3.0.txt` | GNU GPL v3 text (LGPLv3 is built on it; GCC runtime) | MSYS2 `gcc-libs` COPYING3 (canonical text, md5 d32239bcb673463ab874e80d47fae504) |
| `LGPL-2.1.txt` | GNU LGPL v2.1 text | MSYS2 `gcc-libs` COPYING.LIB |
| `GCC-Runtime-Library-Exception.txt` | GCC Runtime Library Exception 3.1 | MSYS2 `gcc-libs` COPYING.RUNTIME |
| `ffmpeg/build.json` | Exact FFmpeg build: version, configure line, FFmpeg-Builds commit, release, zip SHA-256, and the list of statically linked libraries with repo + pinned revision + license files | see below |
| `ffmpeg/<library>/*` | License, copying, notice and patent files of each library, fetched at the exact revision pinned by the build recipe | raw files from each upstream repo (`source` in build.json) |
| `vosk/components.json`, `vosk/*` | Components inside `libvosk.dll` (Kaldi, OpenFst, OpenBLAS, CLAPACK/libf2c) and the MinGW runtime DLLs shipped with Vosk 0.3.45 | vosk-api v0.3.45 `travis/Dockerfile.win` and `travis/build-wheels-win.sh`; license files from the repos/tags named there |
| (generated) `Voice-models.txt` | Notice for the two Vosk models shipped in `models\vosk-pt` and `models\vosk-en` (Apache License 2.0, text in `Apache-2.0.txt`) | written by `package.ps1`; models listed below |

The Rust crate notices are not stored here: `package.ps1` generates `Rust-crates.txt` from `cargo metadata` (normal dependencies of `lance-core`, Windows target) and the license files in the local cargo registry.

## Voice models

Both models come from https://alphacephei.com/vosk/models (Alpha Cephei, Apache License 2.0) and ship unmodified. The models page publishes no checksums, so `tools/fetch-deps.ps1` pins the SHA-256 of the zips as downloaded on the dates below.

| Folder in the package | Model | Zip SHA-256 | Pinned |
|---|---|---|---|
| `models\vosk-pt` | `vosk-model-small-pt-0.3` | `6e1ce909032e1afa7a88e68a3d628ecafff302bdf195befab308826c395e93b7` | 2026-12-02 |
| `models\vosk-en` | `vosk-model-small-en-us-0.15` | `30f26242c4eb449f948e42cb302dd7a686cb29a3423a8367f99ff41780942498` | 2026-12-03 |

## The FFmpeg build

- `third_party/ffmpeg` is `ffmpeg-n8.1-latest-win64-lgpl-shared-8.1.zip` (SHA-256 `41db09c4…2b6d`), the asset of the FFmpeg-Builds `latest` release uploaded on 2026-12-02 (the `autobuild-2026-12-02-15-56` build), mirrored in this repository's `deps-1` release, built from commit `451e14d68f79cb7aa7916ff7f50961fc306ffb1f`.
- The library list is every `scripts.d` recipe of that commit that is enabled for `win64` / `lgpl-shared` / `8.1` and whose `ffbuild_configure` output appears in the build's `configuration:` line, plus their `ffbuild_depends` closure, the MinGW-w64 runtime and the GCC runtime (libgcc, libstdc++, libgomp).
- Corresponding source = FFmpeg tag `n8.1.4` + the FFmpeg-Builds commit above (its `scripts.d` pin every library's repo and commit; `patches/` holds the changes applied). Upstream hosts can disappear: whoever redistributes the package should keep an archive of those sources (for example the FFmpeg-Builds commit zip and `git archive` of each pinned library) so they can be provided on request.

`package.ps1` refuses to package when `ffmpeg -version` in `third_party/ffmpeg/bin` does not report the version and configure line in `ffmpeg/build.json`.

## Updating after a new FFmpeg download

1. Find the FFmpeg-Builds release whose asset digest matches the new zip (GitHub releases API, `assets[].digest`) and the commit of its `autobuild-*` tag.
2. Recompute the library list from that commit's `scripts.d` as described above and fetch each library's license files at its pinned revision.
3. Rewrite `ffmpeg/build.json` (version, configuration, commit, release, asset, SHA-256, components) and replace `ffmpeg/<library>/`.

A smaller custom LGPL FFmpeg (only the decoders, NVENC encoders, AAC, Matroska/MP4 and the few filters preview/export use) would shrink both this list and about 120 MB of the package; it needs a MinGW cross build and is not done yet.
