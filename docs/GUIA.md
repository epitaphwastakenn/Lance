# Guia do Lance

[English](GUIDE.md)

O Lance grava clipes e gravações da tela com o encoder da placa NVIDIA (NVENC). Ele fica o tempo todo guardando os últimos minutos (o buffer de replay) e salva um clipe quando você aperta um atalho, clica na bandeja ou fala "Jarvis, clipa isso".

Este mesmo guia vai na pasta do programa como `LEIA-ME.txt` (inglês: `README.txt`).

## Sumário

- [Requisitos](#requisitos)
- [Instalação](#instalação)
- [Primeiro uso](#primeiro-uso)
- [Idioma](#idioma)
- [Fechar a janela](#fechar-a-janela)
- [Atualizações](#atualizações)
- [Atalhos padrão](#atalhos-padrão)
- [Comandos de voz](#comandos-de-voz)
- [Áudio em várias faixas](#áudio-em-várias-faixas)
- [Vídeo (padrões)](#vídeo-padrões)
- [Clipes, editor e exportação](#clipes-editor-e-exportação)
- [Aparência](#aparência)
- [Desempenho](#desempenho)
- [Anticheat](#anticheat)
- [Bandeja](#bandeja)
- [Onde ficam as coisas](#onde-ficam-as-coisas)
- [Problemas comuns](#problemas-comuns)
- [Como remover](#como-remover)
- [Licenças](#licenças)

## Requisitos

- Windows 10/11 x64 e placa NVIDIA com driver recente (HEVC: GTX 10xx ou mais nova; AV1: RTX 40xx ou mais nova).
- .NET Desktop Runtime 10 (x64) para a janela do app (`Lance.exe`). O instalador confere e, se faltar, mostra um botão para a página de download da Microsoft ("Download .NET 10.0 Desktop Runtime x64"). O motor (`lance-core.exe`) funciona sem ele.
- Não precisa de Visual C++ Redistributable.
- Windows edição N: instale o Media Feature Pack (é ele que faz o áudio AAC).
- Espaço em disco: o buffer padrão (10 min a 50 Mbps) ocupa até uns 3,75 GB em `%LOCALAPPDATA%\Lance\buffer`.

## Instalação

Baixe o `Lance-Setup.exe` na página de [Releases](https://github.com/epitaphwastakenn/Lance/releases) e rode.

- Ele não pede administrador. Instala em `%LOCALAPPDATA%\Programs\Lance` (dá para escolher outra pasta), cria o atalho no Menu Iniciar e, se você deixar marcado, na Área de Trabalho, e liga o Lance junto com o Windows.
- Ele aparece em inglês ou português, conforme o idioma de exibição do Windows, e tem botões para trocar. Se você trocar para Português numa instalação nova, o próprio Lance também já abre em português.
- Rodar o instalador sobre uma cópia existente atualiza essa cópia e mantém configurações, clipes e atalhos.
- Os arquivos não têm assinatura digital, então o SmartScreen do Windows pode avisar antes da primeira execução.

**Versão portátil** (sem instalar): baixe o `Lance-<versão>-portable.zip`, coloque a pasta `Lance` onde quiser (por exemplo, `C:\Programas\Lance`) e abra o `Lance.exe`. Ela também se atualiza, na própria pasta.

## Primeiro uso

1. No fim da instalação, o Lance abre e inicia o motor, que fica no ícone da bandeja (perto do relógio).
2. Em **Configurações > Vídeo**, confira o monitor. O padrão é o monitor principal do Windows; escolha o monitor do jogo se ele não for o principal. O Lance grava só o monitor escolhido.
3. Em **Configurações > Áudio e faixas**, confira as faixas (veja [abaixo](#áudio-em-várias-faixas)).
4. Iniciar com o Windows: o instalador já liga (dá para mudar em **Configurações > Geral > Inicialização**). Ele inicia escondido na bandeja.

## Idioma

O app vem em inglês. Para usar em português, escolha **Português (Brasil)** em **Settings > General > App language**; a janela, o menu da bandeja e as mensagens mudam na hora. Os nomes de tela deste guia são os da interface em português.

Os comandos de voz seguem o idioma do app. Para falar no outro idioma, mude **Configurações > Voz > Idioma dos comandos de voz**. Cópias atualizadas do Lance 0.1.x continuam com os comandos de voz em português.

## Fechar a janela

Na primeira vez que você fecha a janela, o Lance pergunta se deve **Minimizar para a bandeja** (atalhos, voz e buffer seguem funcionando) ou **Sair por completo**, e pode lembrar a resposta (**Não perguntar de novo**). Dá para mudar depois em **Configurações > Geral > Ao fechar a janela**: Perguntar, Minimizar para a bandeja ou Sair do Lance. Se houver uma gravação em andamento, sair encerra e salva a gravação.

Para desligar tudo a qualquer momento: botão direito no ícone da bandeja > **Sair**. O Lance espera os clipes pendentes terminarem de salvar.

## Atualizações

O Lance se atualiza pela página de versões do GitHub ([github.com/epitaphwastakenn/Lance/releases](https://github.com/epitaphwastakenn/Lance/releases)):

- Ele confere algumas vezes por dia e baixa a versão nova em segundo plano. O download é conferido com o SHA-256 publicado junto com a versão.
- A atualização é instalada na próxima vez que o Lance iniciar em segundo plano (por exemplo, quando você entra no Windows), antes de começar a gravar, ou na hora quando você clica em **Atualizar agora** (aviso de atualização na janela, **Novidades** ou **Atualizar para x.y.z** no menu da bandeja).
- Ela nunca é instalada enquanto você grava, salva um clipe ou testa a voz.
- Configurações, clipes, gravações e atalhos são mantidos. A versão portátil é atualizada na própria pasta.
- **Configurações > Geral > Atualizações**: desligue **Procurar novas versões** ou **Atualizações automáticas**, use **Procurar atualizações** para conferir agora, **Pular esta versão** ou abra a **Página da versão**. Com as atualizações automáticas desligadas, o Lance só avisa que há versão nova; **Atualizar agora** continua instalando.
- **Novidades** (embaixo, na barra lateral) mostra o que mudou em cada versão. Ela abre sozinha uma vez depois de uma atualização.

O Lance 0.1.x não tem atualização automática: instale a 1.0.0 uma vez pelo `Lance-Setup.exe`.

Como funciona em detalhe (em inglês): [UPDATES.md](UPDATES.md).

## Atalhos padrão

| Atalho | Ação |
|---|---|
| `Alt+F10` | Clipe dos últimos 2 minutos |
| `Alt+F11` | Clipe dos últimos 30 segundos |
| `Alt+F9` | Começa/para uma gravação |

Dá para criar mais atalhos (com outras durações), ligar/desligar a voz e pausar/retomar o buffer, tudo em **Configurações > Atalhos**. Se outro programa já usar a combinação, o Lance avisa.

## Comandos de voz

A voz vem ligada. Todo comando começa com a palavra de ativação, **"Jarvis"**. O idioma segue o do app; dá para trocar em **Configurações > Voz** (English ou Português).

### Português

- "Jarvis, clipa os últimos 2 minutos"
- "Jarvis, grava os últimos trinta segundos"
- "Jarvis, salva os últimos 30 segundos"
- "Jarvis, clipa isso" (usa a duração padrão, 60 s)
- "Jarvis, um minuto e meio"
- "Jarvis, começa a gravar" / "Jarvis, para a gravação"

Verbos aceitos: clipa, clipe, grava, salva, corta; começa/inicia a gravar; para/encerra/termina a gravação. Em português ele também aceita "jarbas", que é como o modelo costuma ouvir "Jarvis". As durações podem ser "últimos N minutos/segundos", "até N minutos atrás", "um minuto e meio" ou "dois minutos e trinta segundos", com números até 199.

### Inglês

- "Jarvis, clip the last 2 minutes"
- "Jarvis, save the last 30 seconds"
- "Jarvis, clip that" (usa a duração padrão, 60 s)
- "Jarvis, clip a minute and a half"
- "Jarvis, grab the previous ten seconds"
- "Jarvis, start recording" / "Jarvis, stop recording"

Verbos: clip, save, capture, grab, record; start/begin recording; stop/end/finish recording. "Jarvis, record that" salva um clipe; para começar uma gravação, diga "start recording".

### Configurações > Voz

- **Teste de reconhecimento**: mostra o que ele entendeu, sem salvar nenhum clipe.
- **Calibrar**: você fala a palavra algumas vezes e ele aprende como o modelo ouve a sua voz. A calibração é guardada por idioma.
- **Palavra de ativação**: dá para adicionar outras (inclusive com duas palavras, tipo "ei jarvis"). Calibre cada palavra nova.
- **Exigência do reconhecimento**: se ele clipar sozinho quando você não pediu, calibre a palavra primeiro; se continuar, mova o controle para o lado exigente (é o valor `sensitivity` na seção `voice` do arquivo `%APPDATA%\Lance\config.json`, padrão 0.6). Mover para o lado tolerante faz ele te ouvir mais fácil, mas aumenta os clipes falsos.
- **Microfone para comandos**: se o microfone escolhido estiver desconectado, ele usa o microfone padrão do Windows.
- **Duração quando você não diz o tempo** (padrão 60 s) e **Som de confirmação**.

Depois de cada comando há uma pausa de 3 s antes do próximo. O clipe nunca passa do que o buffer tem (padrão 10 min).

## Áudio em várias faixas

Cada clipe sai com uma faixa de áudio separada para cada grupo que você definir (até 8). O padrão é:

| Faixa | Conteúdo |
|---|---|
| Jogo e sistema | Tudo que toca no PC, menos os apps que têm faixa própria |
| Discord | Só o Discord |
| Microfone | O microfone padrão |

Para mudar: **Configurações > Áudio e faixas > Nova faixa**, e **Adicionar** dentro da faixa. Tipos de fonte: **Sistema todo**, **Um aplicativo**, **Microfone**, **Outros apps**. Um app fechado grava silêncio e entra sozinho na faixa quando começar a tocar som. Os medidores mostram o nível de cada faixa ao vivo, para você testar antes de jogar.

## Vídeo (padrões)

- Captura Automática (Windows Graphics Capture; se não der, usa Desktop Duplication). Funciona em tela cheia exclusiva e em janela sem bordas.
- 60 fps, resolução nativa, HEVC, qualidade Alta (VBR 50 Mbps, pico 75 Mbps). Também tem Equilibrada (35), Máxima (80) e Personalizada; H.264 e AV1; 30/120/144 fps; 1080p/720p.
- O cursor do mouse não aparece no vídeo (dá para ligar).

## Clipes, editor e exportação

- Clipes: `Vídeos\Lance` (arquivo `.mkv` mais um `.lance.json` com os ajustes). Gravações: `Vídeos\Lance\Recordings`. Exportações: `Vídeos\Lance\Exports`. Quem já usava o Lance continua com as pastas `Gravacoes` e `Exportados`.
- Na aba **Clipes** você vê, renomeia, apaga (vai para a Lixeira) e abre no editor.
- No **Editor**: corta início e fim, ajusta volume/mudo/solo de cada faixa e pode normalizar a mixagem para −14 LUFS.
- **Exportar** junta as faixas numa só:

| Preset | Resultado |
|---|---|
| Compartilhar | MP4 H.264, boa qualidade, toca em qualquer lugar |
| Alta qualidade | MP4 HEVC |
| Discord 10 MB | Cabe no limite do Discord (reduz a resolução se precisar) |
| Original | MKV com todas as faixas separadas, sem perder qualidade |

## Aparência

**Configurações > Aparência > Fundo da janela**: **Sólido**, **Mica** (o padrão) ou **Acrílico** (vidro) no Windows 11. Mica e Acrílico ficam sólidos enquanto a janela não está em foco; é assim que o Windows desenha. No Windows 10, e com alto contraste ligado, o Lance usa o fundo sólido.

## Desempenho

Qualquer gravador que capture a tela pelo Windows (Lance, OBS, etc.) tira o jogo do modo de apresentação direta, e isso custa FPS. O custo do encoder em si é quase zero.

- Medido durante o desenvolvimento: o Lance a 60 fps custou de 3% a 25% do FPS médio, dependendo do jogo e da rodada, e piora mais as quedas (1% low). Um gravador estilo OBS (Desktop Duplication) custou de 17% a 44%.
- Para pesar menos: grave a 30 fps (pesa bem menos, principalmente nas quedas), deixe o cursor desligado e grave em resolução nativa.
- Gravar um monitor diferente do monitor do jogo custa só de 2% a 4%.

## Anticheat

O Lance não injeta nada em jogo, não instala hooks de teclado/mouse (os atalhos usam `RegisterHotKey`, o mesmo mecanismo comum de atalhos globais) e não lê a memória de nenhum processo. A única coisa que ele abre de outro programa é a permissão mínima do Windows para ler o nome e o tempo de CPU dos apps que estão tocando som (a mesma usada pelo mixer de volume do Windows), para montar as faixas de áudio, e o caminho dos próprios programas, para as atualizações. Isso foi auditado no código e nos executáveis, mas não dá para garantir o que um anticheat vai decidir no futuro.

## Bandeja

Abrir Lance, Clipar agora (2 min), Iniciar/Parar gravação, Voz: ligada/desligada, Pausar/Retomar buffer, Atualizar para x.y.z (quando houver versão nova), Sair. Passe o mouse no ícone para ver o estado.

## Onde ficam as coisas

| O quê | Onde |
|---|---|
| Pasta do programa | `%LOCALAPPDATA%\Programs\Lance`, ou a pasta portátil: os programas, FFmpeg, Vosk, os modelos de voz (`models\vosk-pt` e `models\vosk-en`), o histórico de mudanças e as licenças |
| Configurações | `%APPDATA%\Lance\config.json` (se corromper, há um `.bak`) |
| Dados locais | `%LOCALAPPDATA%\Lance`: buffer (contém o que estava na tela e no microfone), logs, miniaturas, cache e atualizações baixadas (pasta `updates`) |
| Logs | `%LOCALAPPDATA%\Lance\logs` (`core.log` e `ui.log`), ou **Configurações > Geral > Abrir registros** |

## Problemas comuns

- **A janela não abre:** instale o .NET Desktop Runtime 10 x64.
- **"Monitor X desconectado":** o Lance não troca de monitor sozinho. Reconecte ou escolha outro em **Configurações > Vídeo**.
- **Sem NVENC:** atualize o driver da NVIDIA.
- **Atalho não funciona:** outro programa pegou a combinação; troque em **Configurações > Atalhos**.
- **Escolher um atalho novo dispara uma ação:** quando a combinação já está em uso pelo próprio Lance, ele pode disparar a ação em vez de registrar. Use outra combinação ou desligue o atalho antigo antes.
- **"Modelo de voz não encontrado":** a pasta `models` foi apagada; rode o `Lance-Setup.exe` de novo (na versão portátil, copie a pasta do Lance de novo).
- **Clipe disparando sozinho por voz:** calibre a palavra em **Configurações > Voz** e, se precisar, aumente a **Exigência do reconhecimento** (veja [Comandos de voz](#comandos-de-voz)).
- **Atualização falhando sempre:** **Configurações > Geral > Atualizações** mostra o erro e **Tentar de novo**; ou baixe o `Lance-Setup.exe` na página de versões e rode.
- **O Windows avisa sobre o arquivo:** os executáveis não têm assinatura digital. Baixe-os só pela página de Releases do projeto.

## Como remover

**Cópia instalada:** Configurações do Windows > Aplicativos > Aplicativos instalados > Lance > Desinstalar (ou Painel de Controle > Programas). O desinstalador fecha o Lance, tira os atalhos e a inicialização com o Windows e apaga o programa, o buffer, os logs, o cache e as atualizações baixadas. Configurações e clipes só são apagados se você marcar (os clipes não vão para a Lixeira).

**Versão portátil:** bandeja > Sair, dois cliques em `Uninstall.cmd` (tira a inicialização com o Windows e apaga buffer, logs e cache; pergunta antes de apagar configurações e clipes) e depois apague a pasta do Lance.

## Licenças

A pasta `licenses` tem as licenças de todos os componentes (FFmpeg LGPL, Vosk e modelos de voz, NVIDIA Video Codec SDK headers, WPF-UI, NAudio) e onde achar o código-fonte do FFmpeg. Veja também o [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md).
