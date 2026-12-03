# Avisos de software de terceiros

O código-fonte do Lance é licenciado sob a Licença MIT (veja [`LICENSE`](LICENSE)). Este arquivo lista os componentes de terceiros que o Lance usa, baixa ou distribui, com a licença de cada um. Cada componente continua sob a sua própria licença. Os textos completos ficam em [`third_party/licenses/`](third_party/licenses/) e, no pacote distribuído, na pasta `licenses\`.

## Resumo

| Componente | Licença | Como o Lance o usa | Está neste repositório? |
|---|---|---|---|
| FFmpeg 8.1.4 (build `lgpl-shared`) | LGPL-3.0 | Executado como processo separado (`ffmpeg.exe`, `ffprobe.exe`) | Não; baixado por `tools/fetch-deps.ps1` |
| Bibliotecas embutidas no FFmpeg | várias (veja `third_party/licenses/ffmpeg/`) | Fazem parte das DLLs do FFmpeg | Só os textos de licença |
| Vosk API 0.3.45 (`libvosk.dll`) | Apache-2.0 | Carregado em tempo de execução pelo `lance-voice` | Não; baixado pelo script |
| Kaldi, OpenFst | Apache-2.0 | Dentro da `libvosk.dll` | Só os textos |
| OpenBLAS, CLAPACK/LAPACK | BSD-3-Clause | Dentro da `libvosk.dll` | Só os textos |
| libf2c (CLAPACK) | aviso próprio (`libf2c.Notice`) | Dentro da `libvosk.dll` | Só o texto |
| MinGW-w64 winpthreads | MIT / BSD-3-Clause | `libwinpthread-1.dll`, que acompanha o Vosk | Só o texto |
| Runtime do GCC (libgcc, libstdc++) | GPL-3.0 com GCC Runtime Library Exception 3.1 | `libgcc_s_seh-1.dll` e `libstdc++-6.dll`, que acompanham o Vosk | Só os textos |
| Modelo `vosk-model-small-pt-0.3` | Apache-2.0 | Reconhecimento de voz em português | Não; baixado pelo script |
| NVIDIA `nvEncodeAPI.h` (NVENC API 13.1) | MIT (aviso no próprio arquivo) | Cabeçalho do qual foram gerados os bindings do `lance-nvenc` | Sim |
| libfvad / WebRTC VAD (pelo crate `webrtc-vad` 0.4.0) | BSD-3-Clause | Detecção de voz, compilado dentro do `lance-core` | Não; vem pelo `cargo` |
| Crates Rust | MIT, Apache-2.0, ISC, Zlib, 0BSD, Unlicense, Unicode-3.0 | Dependências do `lance-core` | Não; vêm pelo `cargo` |
| WPF-UI 4.3.0 | MIT | Interface (WPF) | Não; vem pelo NuGet |
| NAudio 3.3.0 (Core, Wasapi, WinMM, Midi) | MIT | Áudio no editor | Não; vem pelo NuGet |

## FFmpeg

O Lance usa o FFmpeg 8.1.4 numa build Windows x64 `lgpl-shared` do projeto [FFmpeg-Builds](https://github.com/FFmpeg-Builds/FFmpeg-Builds) (commit `451e14d68f79cb7aa7916ff7f50961fc306ffb1f`, release `autobuild-2026-12-02-15-56`, asset `ffmpeg-n8.1.4-win64-lgpl-shared-8.1.zip`, SHA-256 `41db09c49929ba60c95196710cb223cf989c91d9af17bc42222d884847bb2b6d`). A build é configurada com `--enable-version3`, sem `--enable-gpl` e sem `--enable-nonfree`, e por isso está sob a [GNU Lesser General Public License, versão 3](https://www.gnu.org/licenses/lgpl-3.0.html).

- O Lance executa o `ffmpeg.exe` e o `ffprobe.exe` como programas separados. Nenhum código do Lance se liga às bibliotecas do FFmpeg.
- Código-fonte correspondente: a tag `n8.1.4` do FFmpeg (<https://github.com/FFmpeg/FFmpeg/tree/n8.1.4>) mais o commit da FFmpeg-Builds citado acima, que fixa a versão de cada biblioteca embutida e os patches aplicados.
- A linha de configure completa e as versões fixadas de cada biblioteca embutida estão em [`third_party/licenses/ffmpeg/build.json`](third_party/licenses/ffmpeg/build.json), com os arquivos de licença de cada uma nas pastas ao lado.
- Como o FFmpeg é um executável externo, você pode trocá-lo por outra build compatível.

## Vosk e modelo de voz

- [Vosk API](https://github.com/alphacep/vosk-api) 0.3.45, Apache License 2.0, Copyright Alpha Cephei Inc.
- Componentes dentro da `libvosk.dll`: Kaldi (Apache-2.0), OpenFst (Apache-2.0), OpenBLAS (BSD-3-Clause), CLAPACK (BSD-3-Clause) e libf2c. A lista com repositórios e revisões está em [`third_party/licenses/vosk/components.json`](third_party/licenses/vosk/components.json).
- DLLs de runtime do MinGW-w64 que acompanham o Vosk: `libwinpthread-1.dll` (winpthreads, MIT / BSD-3-Clause) e `libgcc_s_seh-1.dll` / `libstdc++-6.dll` (GPL-3.0 com GCC Runtime Library Exception 3.1).
- Modelo `vosk-model-small-pt-0.3` da Alpha Cephei (<https://alphacephei.com/vosk/models>), distribuído sob a Apache License 2.0, conforme a página de modelos.

## NVIDIA Video Codec SDK (somente o cabeçalho)

O arquivo [`third_party/nvenc/nvEncodeAPI.h`](third_party/nvenc/nvEncodeAPI.h) (NVENC API 13.1) e o [`crates/lance-nvenc/src/sys.rs`](crates/lance-nvenc/src/sys.rs), gerado a partir dele, trazem o aviso "Copyright (c) 2010-2026 NVIDIA Corporation" com uma permissão no formato da Licença MIT, que vale somente para esse cabeçalho. O texto integral está no topo desses arquivos e não deve ser removido.

O Lance não distribui o SDK da NVIDIA nem nenhuma DLL da NVIDIA. Ele carrega em tempo de execução a `nvEncodeAPI64.dll`, que faz parte do driver da placa de vídeo.

## Detecção de voz (WebRTC VAD)

O crate `webrtc-vad` 0.4.0 (MIT) compila o libfvad, sob a licença BSD-3-Clause:

```
Copyright (c) 2011, The WebRTC project authors. All rights reserved.
Copyright (c) 2016 Daniel Pirch.
```

O texto da licença e o arquivo `PATENTS` do libfvad acompanham o crate (`resources/libfvad/LICENSE` e `resources/libfvad/PATENTS`).

## Crates Rust

Dependências diretas (versões do `Cargo.lock`):

| Crate | Versão | Licença |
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
| png (só nos testes) | 0.18.1 | MIT OR Apache-2.0 |

As dependências transitivas usam MIT OR Apache-2.0, com estas exceções: adler2 (0BSD OR MIT OR Apache-2.0), miniz_oxide (MIT OR Zlib OR Apache-2.0), zlib-rs (Zlib), simd-adler32 e zmij (MIT) e unicode-ident ((MIT OR Apache-2.0) AND Unicode-3.0). O `tools/package.ps1` gera `licenses\Rust-crates.txt` no pacote a partir do `cargo metadata`, com a lista completa.

## Pacotes .NET (NuGet)

- [WPF-UI](https://github.com/lepoco/wpfui) 4.3.0 (e WPF-UI.Abstractions), MIT.
- [NAudio](https://github.com/naudio/NAudio) 3.3.0 (NAudio.Core, NAudio.Wasapi, NAudio.WinMM, NAudio.Midi), MIT.

O .NET 10 e o WPF são da Microsoft, sob a Licença MIT, e não ficam neste repositório. A interface usa as fontes do sistema (Segoe UI), que o Lance não distribui.

## Como obter o que não está no repositório

Execute `tools\fetch-deps.ps1`. Ele baixa o FFmpeg, o Vosk e o modelo de voz para `third_party\`. Esses binários não são redistribuídos por este repositório. Quem redistribuir um pacote com o FFmpeg deve conseguir fornecer o código-fonte correspondente descrito acima.
