Lance — guia rápido
===================

O Lance grava clipes e gravações da tela com o encoder da placa NVIDIA (NVENC). Ele fica o tempo todo guardando os últimos minutos (o buffer de replay) e salva um clipe quando você aperta um atalho, clica na bandeja ou fala "Jarvis, clipa...".

Requisitos
----------
- Windows 10/11 x64 e placa NVIDIA com driver recente (HEVC: GTX 10xx ou mais nova; AV1: RTX 40xx ou mais nova).
- .NET Desktop Runtime 10 (x64) para a janela do app (Lance.exe). O instalador confere e, se faltar, mostra um botão para a página de download da Microsoft ("Download .NET 10.0 Desktop Runtime x64"). O motor (lance-core.exe) funciona sem ele.
- Não precisa de Visual C++ Redistributable.
- Windows edição N: instale o Media Feature Pack (é ele que faz o áudio AAC).
- Espaço em disco: o buffer padrão (10 min a 50 Mbps) ocupa até uns 3,75 GB em %LOCALAPPDATA%\Lance\buffer.

Primeiro uso
------------
1. Rode o Lance-Setup.exe. Ele não pede administrador: instala em %LOCALAPPDATA%\Programs\Lance (dá para escolher outra pasta), cria o atalho no Menu Iniciar e, se você deixar marcado, na Área de Trabalho, e liga o Lance junto com o Windows.
2. No fim, o Lance abre e inicia o motor, que fica no ícone da bandeja (perto do relógio).
3. Em Configurações > Vídeo, confira o monitor. O padrão é o monitor principal do Windows; escolha o monitor do jogo se ele não for o principal. O Lance grava só o monitor escolhido.
4. Em Configurações > Áudio e faixas, confira as faixas (veja abaixo).
5. Iniciar com o Windows: o instalador já liga (dá para mudar em Configurações > Geral > Inicialização). Ele inicia escondido na bandeja.

Para atualizar, rode o Lance-Setup.exe da versão nova: ele fecha o Lance, troca os arquivos e mantém configurações e clipes.

Versão portátil (sem instalar): coloque a pasta Lance onde quiser (por exemplo, C:\Programas\Lance) e abra o Lance.exe.

Fechar a janela não para a gravação: o motor continua na bandeja. Para desligar tudo, clique com o botão direito no ícone da bandeja > Sair.

Atalhos padrão
--------------
- Alt+F10: clipe dos últimos 2 minutos.
- Alt+F11: clipe dos últimos 30 segundos.
- Alt+F9: começa/para uma gravação.
- Dá para criar mais atalhos (com outras durações), ligar/desligar a voz e pausar/retomar o buffer. Tudo em Configurações > Atalhos. Se outro programa já usar a combinação, o Lance avisa.

Comandos de voz
---------------
A voz vem ligada. A palavra de ativação é "Jarvis" (ele também aceita "jarbas", que é como o modelo costuma ouvir).

Exemplos que funcionam:
- "Jarvis, clipa os últimos 2 minutos"
- "Jarvis, grava os últimos trinta segundos"
- "Jarvis, salva os últimos 30 segundos"
- "Jarvis, clipa isso" (usa a duração padrão, 60 s)
- "Jarvis, um minuto e meio"
- "Jarvis, começa a gravar" / "Jarvis, para a gravação"

Verbos aceitos: clipa, clipe, grava, salva, corta; começa/inicia a gravar; para/encerra/termina a gravação.

Em Configurações > Voz:
- Teste de reconhecimento: mostra o que ele entendeu, sem salvar nenhum clipe.
- Calibrar: você fala a palavra algumas vezes e ele aprende como o modelo ouve a sua voz.
- Palavra de ativação: dá para adicionar outras (inclusive com duas palavras, tipo "ei jarvis"). Calibre cada palavra nova.
- Se ele clipar sozinho quando você não pediu, calibre a palavra. Se continuar, feche o Lance e aumente "sensitivity" (padrão 0.6, por exemplo para 0.7) na seção "voice" do arquivo %APPDATA%\Lance\config.json. Baixar esse valor faz ele te ouvir mais fácil, mas aumenta os clipes falsos.
- Microfone: se o microfone escolhido estiver desconectado, ele usa o microfone padrão do Windows.

Áudio em várias faixas
----------------------
Cada clipe sai com uma faixa de áudio separada para cada grupo que você definir (até 8). O padrão é:
- "Jogo e sistema": tudo que toca no PC, menos os apps que têm faixa própria.
- "Discord": só o Discord.
- "Microfone": o microfone padrão.

Para mudar: Configurações > Áudio e faixas > Nova faixa, e Adicionar dentro da faixa. Tipos de fonte: Sistema todo, Um aplicativo, Microfone, Outros apps. Um app fechado grava silêncio e entra sozinho na faixa quando começar a tocar som. Os medidores mostram o nível de cada faixa ao vivo, para você testar antes de jogar.

Vídeo (padrões)
---------------
- Captura Automática (Windows Graphics Capture; se não der, usa Desktop Duplication). Funciona em tela cheia exclusiva e em janela sem bordas.
- 60 fps, resolução nativa, HEVC, qualidade Alta (VBR 50 Mbps, pico 75 Mbps). Também tem Equilibrada (35), Máxima (80) e Personalizada; H.264 e AV1; 30/120/144 fps; 1080p/720p.
- O cursor do mouse não aparece no vídeo (dá para ligar).

Clipes, editor e exportação
---------------------------
- Clipes: Vídeos\Lance (arquivo .mkv mais um .lance.json com os ajustes). Gravações: Vídeos\Lance\Gravacoes. Exportações: Vídeos\Lance\Exportados.
- Na aba Clipes você vê, renomeia, apaga (vai para a Lixeira) e abre no editor.
- No Editor: corta início e fim, ajusta volume/mudo/solo de cada faixa e pode normalizar a mixagem para −14 LUFS.
- Exportar junta as faixas numa só:
  - Compartilhar: MP4 H.264, boa qualidade.
  - Alta qualidade: MP4 HEVC.
  - Discord 10 MB: cabe no limite do Discord (reduz a resolução se precisar).
  - Original: MKV com todas as faixas separadas, sem perder qualidade.

Desempenho (números honestos)
-----------------------------
Qualquer gravador que capture a tela pelo Windows (Lance, OBS, etc.) tira o jogo do modo de apresentação direta, e isso custa FPS. O custo do encoder em si é quase zero.
- Medido aqui: o Lance a 60 fps custou de 3% a 25% do FPS médio, dependendo do jogo e da rodada, e piora mais as quedas (1% low). Um gravador estilo OBS (Desktop Duplication) custou de 17% a 40%.
- Para pesar menos: grave a 30 fps (pesa bem menos, principalmente nas quedas), deixe o cursor desligado e grave em resolução nativa.
- Gravar um monitor diferente do monitor do jogo custa só 2–4%.

Anticheat (Fortnite/EAC, CS2/VAC)
---------------------------------
O Lance não injeta nada em jogo, não instala hooks de teclado/mouse (os atalhos usam RegisterHotKey, o mesmo mecanismo comum de atalhos globais) e não lê a memória de nenhum processo. A única coisa que ele abre de outro programa é a permissão mínima do Windows para ler o nome e o tempo de CPU dos apps que estão tocando som (a mesma usada pelo mixer de volume do Windows), para montar as faixas de áudio. Isso foi auditado no código e nos executáveis, mas não dá para garantir o que um anticheat vai decidir no futuro.

Bandeja
-------
Abrir Lance, Clipar agora (2 min), Iniciar/Parar gravação, Voz ligada/desligada, Pausar/Retomar buffer, Sair. Passe o mouse no ícone para ver o estado.

Onde ficam as coisas
--------------------
- Pasta do programa (%LOCALAPPDATA%\Programs\Lance, ou a pasta portátil): os programas, FFmpeg, Vosk, modelo de voz e licenças.
- %APPDATA%\Lance: configurações (config.json; se corromper, há um .bak).
- %LOCALAPPDATA%\Lance: buffer (contém o que estava na tela e no microfone), logs, miniaturas e cache.
- Logs: %LOCALAPPDATA%\Lance\logs (core.log e ui.log). Configurações > Geral > "Abrir registros".

Problemas comuns
----------------
- A janela não abre: instale o .NET Desktop Runtime 10 x64.
- "Monitor X desconectado": o Lance não troca de monitor sozinho. Reconecte ou escolha outro em Configurações > Vídeo.
- Sem NVENC: atualize o driver da NVIDIA.
- Atalho não funciona: outro programa pegou a combinação; troque em Configurações > Atalhos.
- Ao escolher um atalho novo que já está em uso pelo próprio Lance, ele pode disparar a ação em vez de registrar. Use outra combinação ou desligue o atalho antigo antes.
- "Modelo de voz não encontrado": a pasta models foi apagada; rode o Lance-Setup.exe de novo (na versão portátil, copie a pasta do Lance de novo).
- Clipe disparando sozinho por voz: calibre a palavra em Configurações > Voz (veja "Comandos de voz").
- Ao sair, o Lance espera os clipes pendentes terminarem de salvar.

Como remover
------------
Configurações do Windows > Aplicativos > Aplicativos instalados > Lance > Desinstalar (ou Painel de Controle > Programas). O desinstalador fecha o Lance, tira os atalhos e a inicialização com o Windows e apaga o programa, o buffer, os logs e o cache. Configurações e clipes só são apagados se você marcar (os clipes não vão para a Lixeira).

Versão portátil: Bandeja > Sair, dois cliques em Desinstalar.cmd (tira a inicialização com o Windows e apaga buffer, logs e cache; pergunta antes de apagar configurações e clipes) e depois apague a pasta do Lance.

Licenças
--------
A pasta licenses tem as licenças de todos os componentes (FFmpeg LGPL, Vosk e modelo de voz, NVIDIA Video Codec SDK headers, WPF-UI, NAudio) e onde achar o código-fonte do FFmpeg.
