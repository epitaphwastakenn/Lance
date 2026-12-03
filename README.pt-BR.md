# Lance

**Gravador de clipes de jogos para Windows, leve, com NVENC, áudio em faixas separadas, comandos de voz em inglês ou português e atualização automática.**

[English](README.md)

[![Licença: MIT](https://img.shields.io/badge/licen%C3%A7a-MIT-blue)](LICENSE)
[![Plataforma: Windows 10/11 x64](https://img.shields.io/badge/plataforma-Windows%2010%2F11%20x64-0078D6)](#requisitos)
[![GPU: NVIDIA NVENC](https://img.shields.io/badge/GPU-NVIDIA%20NVENC-76B900)](#requisitos)
[![Rust 2024](https://img.shields.io/badge/Rust-edi%C3%A7%C3%A3o%202024-orange)](#compilando-a-partir-do-código)
[![.NET 10 WPF](https://img.shields.io/badge/.NET%2010-WPF-512BD4)](#compilando-a-partir-do-código)

---

## Sumário

- [O que é](#o-que-é)
- [Recursos](#recursos)
- [Requisitos](#requisitos)
- [Instalação](#instalação)
- [Atualizações](#atualizações)
- [Primeiro uso](#primeiro-uso)
- [Atalhos padrão](#atalhos-padrão)
- [Comandos de voz](#comandos-de-voz)
- [Áudio em várias faixas](#áudio-em-várias-faixas)
- [Exportação](#exportação)
- [Desempenho](#desempenho)
- [Anticheat](#anticheat)
- [Arquitetura](#arquitetura)
- [Compilando a partir do código](#compilando-a-partir-do-código)
- [Publicando uma versão](#publicando-uma-versão)
- [Estrutura do repositório](#estrutura-do-repositório)
- [Limitações conhecidas](#limitações-conhecidas)
- [Contribuindo](#contribuindo)
- [Licença](#licença)

## O que é

O Lance grava clipes e gravações da tela usando o encoder de vídeo da placa NVIDIA (NVENC). Ele mantém sempre os últimos minutos de jogo num buffer de replay e salva um clipe quando você aperta um atalho, clica no ícone da bandeja ou fala, por exemplo, "Jarvis, clipe os últimos 2 minutos". Não faz transmissão ao vivo.

O projeto tem três prioridades, nesta ordem:

1. **Pesar o mínimo no FPS do jogo.** A imagem capturada vai direto da GPU para o encoder, sem cópia para a CPU, sem preview e sem composição.
2. **Saída correta e sincronizada:** vídeo mais várias faixas de áudio no mesmo relógio.
3. **Interface simples e com cara de Windows**, em inglês (o padrão) ou português (Brasil).

## Recursos

- **Buffer de replay** sempre ligado (padrão: 10 minutos, em disco) e **gravação manual** que roda ao mesmo tempo que o buffer.
- **Encoder NVENC** com H.264, HEVC (padrão) e AV1, 30/60/120/144 fps, resolução nativa, 1080p ou 720p.
- **Captura** por Windows Graphics Capture ou DXGI Desktop Duplication. No modo Automático, usa WGC e cai para Desktop Duplication quando necessário. Funciona em tela cheia exclusiva e em janela sem bordas.
- **Áudio em várias faixas** (até 8): sistema, microfone, um aplicativo específico (por exemplo o Discord) ou "outros apps". Cada faixa sai separada no MKV.
- **Comandos de voz em inglês ou português**, reconhecidos localmente com o Vosk, com palavra de ativação configurável e calibrável.
- **Atalhos globais** e **menu na bandeja** para clipar, gravar, ligar a voz e pausar o buffer.
- **Biblioteca de clipes** com miniaturas, renomear, apagar (para a Lixeira) e abrir no editor.
- **Editor** com preview, forma de onda por faixa, corte de início e fim, mixer (volume em dB, mudo, solo, medidores ao vivo, LUFS e true peak por faixa e da mixagem) e "Normalizar mix para −14 LUFS".
- **Exportação** com presets prontos, incluindo um que cabe no limite de 10 MB do Discord.
- **Atualização automática** pelas versões do GitHub deste repositório. O download é conferido com o SHA-256 publicado, e configurações, clipes e atalhos são mantidos.
- **Interface em inglês por padrão**, com Português (Brasil) nas Configurações. A janela, o menu da bandeja e as mensagens do Lance mudam na hora.
- Janela **Novidades**, que mostra o que mudou em cada versão.
- Fundo de **vidro Mica ou Acrílico** no Windows 11 (Mica por padrão), ou fundo sólido.
- **Pergunta ao fechar**: fechar a janela pergunta se o Lance deve continuar na bandeja ou sair, e pode lembrar a resposta.
- **Instalador** (`Lance-Setup.exe`) que instala para o usuário atual sem pedir administrador, e um zip **portátil**.
- **Muxer Matroska próprio** em Rust: o arquivo continua reproduzível mesmo se a escrita for interrompida.
- Sons curtos de confirmação (clipe salvo, gravação ligada/desligada, voz ouvida, erro).

## Requisitos

| Item | Detalhe |
|---|---|
| Sistema | Windows 10 ou 11, x64. O desenvolvimento e os testes foram feitos no Windows 11. |
| Placa de vídeo | NVIDIA com NVENC e [driver recente](https://www.nvidia.com/Download/index.aspx). H.264 funciona em qualquer placa com NVENC; HEVC precisa de GTX 10xx ou mais nova; AV1 precisa de RTX 40xx ou mais nova. O suporte é verificado ao abrir o encoder. |
| .NET | [.NET Desktop Runtime 10 (x64)](https://dotnet.microsoft.com/download/dotnet/10.0) para a janela (`Lance.exe`). O motor (`lance-core.exe`) não precisa de .NET. O instalador confere o runtime e, se faltar, mostra um link para a página de download da Microsoft. |
| Visual C++ | Não precisa do Visual C++ Redistributable. |
| Windows edição N | Instale o Media Feature Pack, que fornece o encoder AAC. |
| Disco | O buffer padrão (10 min a 50 Mbps) ocupa até cerca de 3,75 GB em `%LOCALAPPDATA%\Lance\buffer`. |
| Permissões | Não precisa de administrador. |
| Fundo de vidro | Mica e Acrílico precisam do Windows 11. No Windows 10 o Lance usa fundo sólido. |

## Instalação

Baixe na página de [Releases](https://github.com/epitaphwastakenn/Lance/releases). Cada versão tem:

| Arquivo | O que é |
|---|---|
| `Lance-Setup.exe` | Instalador. Recomendado. |
| `Lance-<versão>-portable.zip` | Cópia portátil: uma pasta `Lance` que pode ficar em qualquer lugar. |
| `SHA256SUMS.txt` | SHA-256 dos dois arquivos acima. |

Os dois trazem o FFmpeg, o Vosk, os modelos de voz em inglês e em português e os textos de licença de todos os componentes.

### Instalador

1. Rode o `Lance-Setup.exe`. Ele não pede administrador. Instala em `%LOCALAPPDATA%\Programs\Lance` (dá para escolher outra pasta), cria o atalho no Menu Iniciar e, se você deixar marcado, na Área de Trabalho, e liga o Lance junto com o Windows.
2. No fim, o Lance abre.

O instalador aparece em inglês ou português, conforme o idioma de exibição do Windows, e tem botões para trocar. Se você trocar para Português numa instalação nova, o próprio Lance também já abre em português; senão ele abre em inglês e o idioma pode ser trocado nas Configurações.

Rodar um `Lance-Setup.exe` mais novo sobre uma cópia existente atualiza no lugar e mantém configurações, clipes e atalhos. Para desinstalar, use Configurações do Windows > Aplicativos > Aplicativos instalados > Lance (a pasta do programa tem o `Uninstall Lance.exe`). Configurações e clipes só são apagados se você marcar essas opções.

Os executáveis não têm assinatura digital, então o SmartScreen do Windows pode avisar antes da primeira execução. Veja em [Security model](docs/UPDATES.md#security-model) o que é conferido no lugar disso.

### Portátil

Extraia o zip e coloque a pasta `Lance` onde quiser (por exemplo `C:\Programas\Lance`), depois abra o `Lance.exe`. Para remover: bandeja > Sair, dois cliques em `Uninstall.cmd` na pasta (tira a inicialização com o Windows, apaga buffer, logs e cache e pergunta antes de apagar configurações e clipes) e depois apague a pasta.

## Atualizações

O Lance 1.0.0 em diante se atualiza sozinho pelas [versões do GitHub](https://github.com/epitaphwastakenn/Lance/releases) deste repositório:

- Cerca de um minuto depois de iniciar (a menos que já tenha conferido nos últimos 30 minutos) e depois a cada 6 horas, mais ou menos, o Lance pergunta ao GitHub qual é a versão mais recente. Rascunhos e pré-lançamentos são ignorados, e só versões mais novas que a sua são oferecidas.
- A versão nova é baixada em segundo plano, a até 4 MB/s, e conferida com o SHA-256 do `SHA256SUMS.txt` da versão. Um arquivo que não bate é apagado.
- A atualização é instalada na próxima vez que o Lance iniciar em segundo plano (por exemplo, quando você entra no Windows), antes de começar a gravar. Dá para instalar na hora com **Atualizar agora** no aviso de atualização da janela, em **Novidades** ou no menu da bandeja (**Atualizar para x.y.z**).
- Nunca instala enquanto você grava, salva um clipe ou testa a voz.
- Configurações, clipes, gravações e atalhos são mantidos. A cópia portátil é atualizada na própria pasta.
- Configurações > Geral > Atualizações: desligue a verificação ou as atualizações automáticas, procure agora, pule uma versão ou abra a página da versão. Com as atualizações automáticas desligadas, o Lance só avisa que há versão nova; **Atualizar agora** continua baixando e instalando.

O Lance 0.1.x não tem atualização automática: instale a 1.0.0 uma vez pelo `Lance-Setup.exe`. Ele atualiza essa cópia no lugar.

Detalhes, o procedimento de publicação e o modelo de segurança estão em [`docs/UPDATES.md`](docs/UPDATES.md) (em inglês).

## Primeiro uso

1. Abra o Lance. A janela abre e inicia o motor, que fica no ícone da bandeja, perto do relógio.
2. Em **Configurações > Vídeo**, confira o monitor. O padrão é o monitor principal do Windows; escolha o monitor do jogo se for outro. O Lance grava só o monitor escolhido.
3. Em **Configurações > Áudio e faixas**, confira as faixas.
4. Para usar em português, escolha **Português (Brasil)** em **Settings > General > App language** (Configurações > Geral > Idioma do app). Os comandos de voz seguem o idioma do app, a menos que você escolha outro em **Configurações > Voz**.
5. Iniciar com o Windows fica em **Configurações > Geral > Inicialização**. Ele inicia escondido na bandeja.

Na primeira vez que você fecha a janela, o Lance pergunta se deve **Minimizar para a bandeja** (atalhos, voz e buffer seguem funcionando) ou **Sair por completo**, e pode lembrar a resposta. Dá para mudar depois em **Configurações > Geral > Ao fechar a janela**. Para desligar tudo a qualquer momento, clique com o botão direito no ícone da bandeja e escolha **Sair**. Ao sair, o Lance espera os clipes pendentes terminarem de salvar.

O guia completo está em [`docs/GUIA.md`](docs/GUIA.md) (inglês: [`docs/GUIDE.md`](docs/GUIDE.md)).

### Onde ficam os arquivos

| O quê | Onde |
|---|---|
| Clipes | `Vídeos\Lance\Lance_AAAA-MM-DD_HH-mm-ss.mkv`, mais um `.lance.json` com o corte e a mixagem |
| Gravações | `Vídeos\Lance\Recordings` (ou `Vídeos\Lance\Gravacoes`, se essa pasta já existir) |
| Exportações | `Vídeos\Lance\Exports` (ou `Vídeos\Lance\Exportados`, se essa pasta já existir) |
| Configurações | `%APPDATA%\Lance\config.json` (há um `.bak` se o arquivo corromper) |
| Buffer | `%LOCALAPPDATA%\Lance\buffer` |
| Atualizações baixadas | `%LOCALAPPDATA%\Lance\updates` |
| Logs | `%LOCALAPPDATA%\Lance\logs\core.log` e `ui.log` (**Configurações > Geral > Abrir registros**) |

O buffer guarda o que estava na tela e no microfone nos últimos minutos. Trate essa pasta como dado sensível.

### Padrões de vídeo

| Configuração | Padrão |
|---|---|
| Codec | HEVC |
| Taxa de quadros | 60 fps |
| Resolução | nativa |
| Qualidade | Alta: VBR, 50 Mbps de média e 75 Mbps de pico (também há Equilibrada 35, Máxima 80 e Personalizada) |
| Intervalo de keyframe | 1 s |
| Cursor no vídeo | desligado |
| Método de captura | Automático |
| Buffer | ligado, 10 min, em disco |
| Áudio | 48 kHz, AAC 192 kbps |

## Atalhos padrão

| Atalho | Ação |
|---|---|
| `Alt+F10` | Clipe dos últimos 2 minutos |
| `Alt+F11` | Clipe dos últimos 30 segundos |
| `Alt+F9` | Começa ou para uma gravação |

Em **Configurações > Atalhos** dá para criar outros (com outras durações), ligar ou desligar a voz e pausar ou retomar o buffer. Se outro programa já usar a combinação, o Lance avisa.

A bandeja tem: Abrir Lance, Clipar agora (2 min), Iniciar/Parar gravação, Voz: ligada/desligada, Pausar/Retomar buffer, Atualizar para x.y.z (quando há versão nova) e Sair.

## Comandos de voz

A voz vem ligada. Um comando só é aceito quando a frase **começa com a palavra de ativação**, que por padrão é **"Jarvis"**. O idioma dos comandos segue o idioma do app; para falar no outro idioma, mude **Configurações > Voz > Idioma dos comandos de voz**. Cópias atualizadas da 0.1.x continuam com os comandos em português.

### Português

| Você fala | O que acontece |
|---|---|
| "Jarvis, clipe os últimos 2 minutos" | Clipe de 2 min |
| "Jarvis, grava os últimos trinta segundos" | Clipe de 30 s |
| "Jarvis, salva os últimos 30 segundos" | Clipe de 30 s |
| "Jarvis, clipe isso" | Clipe com a duração padrão (60 s) |
| "Jarvis, um minuto e meio" | Clipe de 90 s |
| "Jarvis, corta de três minutos atrás" | Clipe de 3 min |
| "Jarvis, começa a gravar" | Inicia uma gravação |
| "Jarvis, para a gravação" | Para a gravação |

- **Verbos de clipe:** clipe, clip, grava, salva, corta. Falar "clipa" também funciona, porque o modelo ouve como "clipe". O modelo em português costuma ouvir "Jarvis" como "jarbas", então esse apelido já vem incluído.
- **Durações:** "últimos N minutos/segundos", "(isso) até N minutos atrás", "N segundos", "um minuto e meio", "dois minutos e trinta segundos". Os números vão até 199 (cento e noventa e nove).
- **Gravação:** começa / começar / inicia a gravar; para / parar / encerra / termina a gravação ou "de gravar".

### Inglês

| Você fala | O que acontece |
|---|---|
| "Jarvis, clip the last 2 minutes" | Clipe de 2 min |
| "Jarvis, save the last 30 seconds" | Clipe de 30 s |
| "Jarvis, clip that" | Clipe com a duração padrão (60 s) |
| "Jarvis, clip a minute and a half" | Clipe de 90 s |
| "Jarvis, grab the previous ten seconds" | Clipe de 10 s |
| "Jarvis, clip from three minutes ago" | Clipe de 3 min |
| "Jarvis, start recording" | Inicia uma gravação |
| "Jarvis, stop recording" | Para a gravação |

- **Verbos de clipe:** clip, save, capture, grab, record. "Jarvis, record that" salva um clipe; para começar uma gravação, diga "start recording".
- **Durações:** "the last / past / previous N seconds/minutes/hours", "N minutes ago", "a minute and a half", "half a minute", "two minutes and thirty seconds". Os números vão até 199 ("one hundred and ninety-nine"). Falar só a duração ("Jarvis, the last two minutes") também clipa, desde que seja de pelo menos 5 segundos.
- **Gravação:** start / begin recording; stop / end / finish recording.

### Nos dois idiomas

- As unidades são segundos, minutos e horas. O clipe nunca passa do que o buffer tem (padrão 10 min).
- Depois de cada comando há um intervalo (padrão 3 s). Palavras fora do vocabulário são ignoradas.
- Em **Configurações > Voz** há o **Teste de reconhecimento** (mostra o que foi entendido sem salvar clipe), **Calibrar** a palavra de ativação (a calibração é guardada por idioma), o controle **Exigência do reconhecimento**, o microfone, a duração padrão e outras palavras de ativação, inclusive de duas palavras, como "ei jarvis". Se o microfone escolhido estiver desconectado, o Lance usa o microfone padrão do Windows.

O reconhecimento roda no seu computador (Vosk, modelos `vosk-model-small-pt-0.3` e `vosk-model-small-en-us-0.15`). Um detector de voz (WebRTC VAD) deixa o Vosk parado enquanto ninguém fala; a meta de projeto é menos de 0,5% de CPU nesse estado.

## Áudio em várias faixas

Cada clipe sai com uma faixa de áudio separada para cada grupo configurado, até 8. O padrão é:

| Faixa | Conteúdo |
|---|---|
| Jogo e sistema | Tudo que toca no PC, menos os apps que têm faixa própria |
| Discord | Só o Discord |
| Microfone | O microfone padrão |

Tipos de fonte:

- **Sistema todo**: loopback da saída de áudio.
- **Microfone**.
- **Um aplicativo**: o som de um `.exe` e dos processos filhos dele. Se o app estiver fechado, a faixa grava silêncio e o app entra sozinho quando começar a tocar.
- **Outros apps**: todo processo com sessão de áudio que não tem faixa própria.

Cada fonte tem ganho próprio, e os medidores mostram o nível de cada faixa ao vivo, para testar antes de jogar. O áudio é capturado em 48 kHz estéreo no mesmo relógio do vídeo e codificado em AAC-LC 192 kbps pelo Media Foundation.

## Exportação

O editor exporta o trecho cortado com a mixagem que você ajustou:

| Preset | Formato | Detalhes |
|---|---|---|
| Compartilhar | MP4 H.264 (NVENC) | Uma faixa AAC mixada, `faststart` |
| Alta qualidade | MP4 HEVC | Uma faixa AAC mixada |
| Discord 10 MB | MP4 | Mira cerca de 9,4 MB, áudio 128 kbps, reduz a resolução se precisar |
| Original | MKV | Cópia sem recodificar do trecho cortado, com todas as faixas separadas |

## Desempenho

Qualquer programa que captura a tela pelas APIs do Windows (Lance, OBS, etc.) tira o jogo do modo de apresentação direta (*independent flip*) e passa a imagem pela composição do Windows. É daí que vem a maior parte do custo em FPS. O encoder NVENC em si custa quase nada.

Medições feitas durante o desenvolvimento, em jogos reais:

- O Lance a 60 fps custou de **3% a 25% do FPS médio**, dependendo do jogo e da rodada, e piorou mais as quedas (1% low).
- Um gravador no estilo OBS (Desktop Duplication) custou de **17% a 44%** nas mesmas condições.
- Gravar um monitor diferente do monitor do jogo custou só **2% a 4%**.

Para pesar menos: grave a 30 fps, deixe o cursor desligado e grave em resolução nativa.

## Anticheat

O Lance foi escrito para não mexer em processos de jogo. O que o código faz e o que ele não faz:

**Faz:**

- Captura a tela com Windows Graphics Capture ou DXGI Desktop Duplication, as APIs oficiais de captura do Windows.
- Para montar as faixas de áudio, lista os processos (`CreateToolhelp32Snapshot`) e abre os que têm sessão de áudio só com `PROCESS_QUERY_LIMITED_INFORMATION`, para ler o nome do executável e o tempo de CPU.
- Captura o som de um app com o *process loopback* do Windows (`ActivateAudioInterfaceAsync`), que entrega o áudio daquele processo sem abrir a memória dele.
- Registra os atalhos com `RegisterHotKey`, numa janela só de mensagens.
- Para as atualizações, lista os processos (`EnumProcesses`) e os abre com `PROCESS_QUERY_LIMITED_INFORMATION` só para ler o caminho do executável, procurando o próprio `Lance.exe` e o instalador. O único tráfego de rede é HTTPS para o GitHub (`api.github.com`, `github.com` e `*.githubusercontent.com`), e nada disso acontece com **Procurar novas versões** desligado.

**Não faz:** não injeta DLL nem código, não lê nem escreve memória de outros processos (`ReadProcessMemory`, `WriteProcessMemory`, `VirtualAllocEx`, `CreateRemoteThread` não aparecem no código), não instala hooks de teclado, mouse ou janela (`SetWindowsHookEx`, `SetWinEventHook`), não lê o teclado com `GetAsyncKeyState` nem com raw input, e o motor distribuído não usa `SendInput`.

O código e os executáveis foram auditados com esse objetivo, mas **não há garantia** sobre o que um anticheat vai decidir no futuro. Use por sua conta.

## Arquitetura

O Lance são dois processos que conversam por um named pipe, mais um instalador que também aplica as atualizações:

```mermaid
flowchart LR
    UI["Lance.exe<br/>WPF .NET 10"] <-->|"JSON por linha<br/>\\.\pipe\lance-core"| CORE["lance-core.exe<br/>Rust"]
    UI --> FF["ffmpeg.exe / ffprobe.exe<br/>preview, forma de onda, exportação"]
    subgraph CORE_PIPE["dentro do lance-core"]
        CAP["Captura<br/>WGC / DXGI (D3D11)"] -->|"textura NV12 na GPU"| ENC["NVENC<br/>H.264 / HEVC / AV1"]
        AUD["Áudio<br/>WASAPI loopback, apps, mic"] --> AAC["AAC<br/>Media Foundation"]
        ENC --> BUF["Buffer de replay<br/>blocos em disco ou RAM"]
        AAC --> BUF
        BUF --> MKV["Clipe / gravação<br/>muxer MKV"]
        VOZ["Voz<br/>VAD + Vosk"] -->|"comando"| BUF
        UPD["Atualizador<br/>WinHTTP + SHA-256"]
    end
    CORE --- CORE_PIPE
    UPD -->|"HTTPS: versão mais recente,<br/>SHA256SUMS.txt, Lance-Setup.exe"| GH["GitHub Releases"]
    UPD -->|"inicia com /UPDATE,<br/>depois o motor sai"| SETUP["Lance-Setup.exe<br/>.NET Framework 4.8"]
    SETUP -->|"troca a pasta do programa,<br/>inicia o motor de novo"| CORE
```

| Processo | Papel |
|---|---|
| `lance-core.exe` | Motor em Rust, sem console, instância única. Bandeja, atalhos, captura, encoder, áudio, buffer, clipes, gravação, voz, atualizador e servidor IPC. |
| `Lance.exe` | Interface WPF (.NET 10, WPF-UI, NAudio): configurações, biblioteca, editor, exportação e Novidades. Inicia o motor se ele não estiver rodando. |
| `ffmpeg.exe` / `ffprobe.exe` | FFmpeg 8.1 LGPL, usado só pela interface. Não roda enquanto você só joga. |
| `Lance-Setup.exe` | Instalador (.NET Framework 4.8, que já vem no Windows): instala, atualiza no lugar e desinstala. Na pasta do programa ele fica copiado como `Uninstall Lance.exe`. |

| Crate | Papel |
|---|---|
| `lance-ipc` | Tipos compartilhados: esquema de configuração, protocolo IPC, estado da atualização e metadados do clipe (JSON em camelCase). É o contrato entre motor e interface. |
| `lance-mkv` | Muxer Matroska em Rust puro (SeekHead, Cues, hvcC/avcC/av1C), intercala as faixas por pts. |
| `lance-nvenc` | Encoder NVENC com carga dinâmica da `nvEncodeAPI64.dll` do driver. Bindings pré-gerados em `src/sys.rs`. |
| `lance-capture` | Dispositivo D3D11, WGC e Desktop Duplication, conversão BGRA para NV12 na GPU (BT.709) e ritmo de quadros constante. |
| `lance-audio` | Loopback WASAPI, loopback por processo, microfone, mixer para N faixas, AAC e medidores. |
| `lance-voice` | Microfone a 16 kHz, VAD, Vosk, gramática e interpretação dos comandos em inglês e português, calibração. |
| `lance-core` | O binário `lance-core`: orquestração, buffer, clipes, gravação, atalhos, bandeja, sons, IPC, configuração, catálogo de mensagens em inglês e português, atualizador e logs. |
| `tools/lance-bench` | Benchmark D3D11 sem limite de FPS, usado para medir o impacto da captura. Não é distribuído. |

O protocolo IPC está em [`docs/IPC.md`](docs/IPC.md). O pipe aceita conexões só do usuário atual (e do SYSTEM). Mais detalhes de projeto em [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) e [`docs/MODULES.md`](docs/MODULES.md); o sistema de atualização está em [`docs/UPDATES.md`](docs/UPDATES.md).

## Compilando a partir do código

### Ferramentas

- [Rust](https://rustup.rs) estável, 1.88 ou mais novo (edição 2024), alvo `x86_64-pc-windows-msvc`.
- Visual Studio Build Tools com o workload de C++ (linker MSVC).
- [.NET 10 SDK](https://dotnet.microsoft.com/download/dotnet/10.0). Ele também compila o instalador, que usa o .NET Framework 4.8.
- PowerShell e git.

### Passos

```powershell
git clone https://github.com/epitaphwastakenn/Lance.git
cd Lance

# 1. Baixa FFmpeg, Vosk e os dois modelos de voz para third_party\
powershell -ExecutionPolicy Bypass -File tools\fetch-deps.ps1

# 2. Motor
cargo build --release --locked -p lance-core --bin lance-core

# 3. Interface (build de desenvolvimento)
dotnet build ui\Lance\Lance.csproj -c Release
```

O `fetch-deps.ps1` tenta primeiro a release espelho `deps-1` do repositório e depois os endereços originais, e sempre confere cada zip com o SHA-256 fixado no script. `-noMirror` pula o espelho.

Esse motor de release só procura a voz ao lado do executável. Para testar a voz sem montar o pacote, copie `third_party\vosk` para `target\release\vosk`, `third_party\vosk-model` para `target\release\models\vosk-pt` e `third_party\vosk-model-en` para `target\release\models\vosk-en` (ou use `tools\package.ps1` e rode o `Lance.exe` do pacote). Pelo mesmo motivo, o item "Abrir Lance" da bandeja não acha a interface de desenvolvimento num motor de release.

O `dotnet build` comum gera uma build de desenvolvimento (`LanceDevPaths=true`): inclui arquivos de teste da interface e grava no executável caminhos da sua cópia do repositório, para achar o motor e o FFmpeg. Para uma build limpa da interface, use:

```powershell
dotnet publish ui\Lance\Lance.csproj -c Release -r win-x64 --self-contained false -p:PublishSingleFile=true -p:LanceDevPaths=false -p:DebugType=none -p:GenerateDocumentationFile=false -o <pasta>
```

Builds de debug e cópias sem desinstalador nem `Uninstall.cmd` ao lado do `lance-core.exe` contam como builds de desenvolvimento: procuram atualizações, mas nunca as instalam.

### Pacote e instalador

```powershell
powershell -ExecutionPolicy Bypass -File tools\package.ps1 -installer
```

O script compila o motor (CRT estático, caminhos locais removidos com `--remap-path-prefix`) e a interface, e monta `dist\Lance` com `lance-core.exe`, `Lance.exe`, FFmpeg, Vosk, os dois modelos de voz, as licenças, o `CHANGELOG.md` e os arquivos de `docs\dist\`. Com `-installer` ele também gera `dist\Lance-Setup.exe` ao lado da pasta (o `tools\build-installer.ps1` faz só essa etapa). Ele falha se algum executável contiver o caminho do repositório ou do seu perfil, e se o FFmpeg em `third_party\ffmpeg` não for exatamente a build descrita em `third_party\licenses\ffmpeg\build.json`.

Outros parâmetros: `-output <pasta chamada Lance>`, `-targetDir <pasta de build do cargo>` (padrão: `CARGO_TARGET_DIR` ou `%TEMP%\lance-target`), `-skipBuild` e `-force`. Sem `-force`, o `package.ps1` e o `build-installer.ps1` se recusam a escrever em `dist\` enquanto um Lance estiver rodando de lá.

Se o clone estiver numa pasta muito longa, defina `CARGO_TARGET_DIR` com um caminho curto (por exemplo `C:\lt`) para não passar do limite de caminho do Windows.

### Testes

```powershell
cargo test --workspace --release
```

Muitos testes precisam de uma placa NVIDIA, de um monitor e de um dispositivo de áudio, e os de validação do `lance-mkv` precisam do `ffmpeg`/`ffprobe`. Os testes de encoder (`lance-nvenc`) podem falhar em paralelo por causa do limite de sessões NVENC; rode-os com `-- --test-threads=1`. Alguns testes de captura assumem uma configuração com vários monitores, e `lance-core/tests/running.rs` não deve rodar com um Lance real aberto.

O `tools\test-update.ps1` testa a atualização de ponta a ponta contra um servidor de versões falso em `127.0.0.1`, com pasta de dados, pipe e nomes de registro de teste (veja [`docs/UPDATES.md`](docs/UPDATES.md#testing-updates)).

## Publicando uma versão

As versões são compiladas e publicadas pelo workflow `release` do GitHub Actions quando uma tag `v<x.y.z>` é enviada:

1. Descreva as mudanças em `## [Unreleased]` no [`CHANGELOG.md`](CHANGELOG.md).
2. Rode `tools\set-version.ps1 <x.y.z>`, revise, faça o commit e o push.
3. Envie a tag `v<x.y.z>`. O workflow confere as versões, roda os testes, monta o pacote e publica `Lance-Setup.exe`, `Lance-<x.y.z>-portable.zip` e `SHA256SUMS.txt`. As cópias instaladas acham a versão na próxima verificação.

O procedimento completo, o espelho de dependências `deps-1` e como retirar uma versão ruim estão em [`docs/UPDATES.md`](docs/UPDATES.md).

## Estrutura do repositório

```
Cargo.toml, Cargo.lock       workspace Rust (a versão em [workspace.package] é a versão do Lance)
CHANGELOG.md                 mudanças por versão; aparece em Novidades e vira as notas da release
crates/                      lance-ipc, lance-mkv, lance-nvenc, lance-capture, lance-audio, lance-voice, lance-core
ui/Lance/                    interface WPF (.NET 10)
installer/LanceSetup/        instalador, alvo das atualizações e desinstalador (Lance-Setup.exe)
.github/workflows/           release.yml: compila e publica uma versão quando uma tag v<x.y.z> é enviada
tools/fetch-deps.ps1         baixa FFmpeg, Vosk e os modelos de voz (espelho primeiro, SHA-256 conferido)
tools/package.ps1            monta o pacote portátil (e o instalador com -installer)
tools/build-installer.ps1    gera o Lance-Setup.exe a partir de uma pasta de pacote
tools/set-version.ps1        define a versão e dá data à seção do CHANGELOG
tools/release-notes.ps1      confere as versões e escreve as notas da release a partir do CHANGELOG.md
tools/release-assets.ps1     gera o instalador, o zip portátil e o SHA256SUMS.txt para publicar
tools/test-update.ps1        teste de atualização de ponta a ponta contra uma release falsa local
tools/lance-bench/           benchmark de impacto no FPS
docs/                        arquitetura, protocolo IPC, módulos, atualizações, guia do usuário (GUIA.md, GUIDE.md)
docs/dist/                   README.txt, LEIA-ME.txt e o desinstalador portátil que vão no pacote
third_party/licenses/        textos de licença de FFmpeg, Vosk, modelos de voz e runtimes
third_party/nvenc/           cabeçalho nvEncodeAPI.h da NVIDIA (licença MIT)
```

`third_party/ffmpeg`, `third_party/vosk`, `third_party/vosk-model`, `third_party/vosk-model-en` e `dist/` não ficam no repositório: são baixados ou gerados pelos scripts.

## Limitações conhecidas

- **Só Windows e só NVIDIA.** Sem NVENC não há gravação; atualize o driver.
- Grava **um monitor por vez**. Se o monitor escolhido for desconectado, o Lance avisa ("Monitor X desconectado") e não troca sozinho.
- O **cursor** fica fora do vídeo por padrão. Na Desktop Duplication ele não é desenhado mesmo se você ligar a opção.
- As faixas de **aplicativo** e **outros apps** (process loopback) têm uma diferença de tempo de 12 a 22 ms que varia a cada abertura da captura.
- Ao escolher na caixa de atalhos uma combinação que o próprio Lance já usa, a ação existente pode disparar em vez de ser registrada. Use outra combinação ou desligue o atalho antigo antes.
- **Executáveis sem assinatura digital.** O SmartScreen do Windows pode avisar antes da primeira execução.
- **Sem volta automática** se uma versão nova for instalada e depois não abrir. Instale à mão o `Lance-Setup.exe` anterior pela página de Releases. Uma instalação que falha é desfeita pelo próprio instalador.
- As atualizações precisam do GitHub acessível. O Lance 0.1.x precisa de uma instalação manual da 1.0.0.
- O FFmpeg incluído é grande; uma build LGPL menor, só com o necessário, ainda não foi feita.
- `tools/fetch-deps.ps1` baixa versões fixas de FFmpeg, Vosk e dos modelos de voz e confere o SHA-256 de cada zip. Ao atualizar uma dependência, atualize a URL e o hash no script (e `third_party/licenses/ffmpeg/build.json` para o FFmpeg) e deixe o workflow de release pôr o arquivo novo no espelho `deps-1`.

## Contribuindo

Issues e pull requests são bem-vindos. Antes de mandar código:

- Leia [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md). O estilo do projeto vale para Rust e C#: nomes em camelCase (tipos em PascalCase), chamadas curtas numa linha só e sem comentários no código.
- Não rode `rustfmt`, `cargo fmt` nem `dotnet format`: eles desfazem esse estilo.
- Mudanças no protocolo entre motor e interface passam por `crates/lance-ipc`, `ui/Lance/Models/Contract.cs` e [`docs/IPC.md`](docs/IPC.md).
- Texto que o usuário vê vai nos dois idiomas: `ui/Lance/Strings/en.xaml` e `pt-BR.xaml` na interface, o catálogo em `crates/lance-core/src/i18n.rs` nas mensagens do motor e os dois arquivos de textos do instalador.
- Registre a mudança em `## [Unreleased]` no `CHANGELOG.md`.
- Diga em que placa e versão do Windows você testou.

## Licença

O código do Lance é distribuído sob a [Licença MIT](LICENSE).

Os componentes de terceiros têm licenças próprias, listadas em [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md). O FFmpeg distribuído junto com o Lance é uma build **LGPL-3.0**, executada como processo separado; o código-fonte correspondente está descrito em [`third_party/licenses/README.md`](third_party/licenses/README.md). O Vosk e os modelos de voz são Apache-2.0, e o cabeçalho NVENC da NVIDIA é MIT.
