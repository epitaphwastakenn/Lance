#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    PtBr,
}

impl Lang {
    pub fn parse(tag: &str) -> Lang {
        if tag.trim().to_ascii_lowercase().starts_with("pt") { Lang::PtBr } else { Lang::En }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::PtBr => "pt-BR",
        }
    }

    pub fn index(self) -> u8 {
        match self {
            Lang::En => 0,
            Lang::PtBr => 1,
        }
    }

    pub fn fromIndex(i: u8) -> Lang {
        if i == 1 { Lang::PtBr } else { Lang::En }
    }

    pub fn decimal(self, value: f64, places: usize) -> String {
        let text = format!("{value:.places$}");
        if self == Lang::PtBr { text.replace('.', ",") } else { text }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arg {
    Text(String),
    Msg(Msg),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Msg {
    pub code: &'static str,
    pub args: Vec<Arg>,
}

impl Msg {
    pub fn new(code: &'static str) -> Msg {
        Msg { code, args: Vec::new() }
    }

    pub fn arg(mut self, a: impl ToString) -> Msg {
        self.args.push(Arg::Text(a.to_string()));
        self
    }

    pub fn inner(mut self, m: Msg) -> Msg {
        self.args.push(Arg::Msg(m));
        self
    }

    pub fn argTexts(&self, lang: Lang) -> Vec<String> {
        self.args.iter().map(|a| match a {
            Arg::Text(t) => t.clone(),
            Arg::Msg(m) => m.text(lang),
        }).collect()
    }

    pub fn text(&self, lang: Lang) -> String {
        fill(template(self.code, lang).unwrap_or(self.code), &self.argTexts(lang))
    }

    pub fn fromCode(code: &str, args: &[String]) -> Option<Msg> {
        let code = intern(code)?;
        Some(Msg { code, args: args.iter().map(|a| Arg::Text(a.clone())).collect() })
    }
}

impl std::fmt::Display for Msg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text(Lang::En))
    }
}

impl std::error::Error for Msg {}

pub fn fromError(e: &anyhow::Error, wrap: &'static str) -> Msg {
    match e.downcast_ref::<Msg>() {
        Some(m) => m.clone(),
        None => Msg::new(wrap).arg(format!("{e:#}")),
    }
}

pub const catalog: &[(&str, &str, &str)] = &[
    ("core.internal", "Internal error: {0}", "Erro interno: {0}"),
    ("core.panic", "Internal error in Lance", "Erro interno no Lance"),
    ("core.shuttingDown", "Lance is shutting down", "O Lance está encerrando"),
    ("buffer.createFailed", "Couldn't create the replay buffer: {0}", "Não foi possível criar o buffer de replay: {0}"),
    ("buffer.off", "The replay buffer is off", "O buffer de replay está desligado"),
    ("buffer.starting", "The replay buffer is still starting", "O buffer de replay ainda está iniciando"),
    ("buffer.empty", "The buffer is empty", "O buffer está vazio"),
    ("buffer.pushVideoFailed", "The replay buffer isn't keeping video: {0}", "O buffer de replay não está guardando vídeo: {0}"),
    ("buffer.pushAudioFailed", "The replay buffer isn't keeping audio: {0}", "O buffer de replay não está guardando áudio: {0}"),
    ("buffer.diskWriteFailing", "The replay buffer can't write to disk ({0})", "O buffer de replay não está conseguindo gravar no disco ({0})"),
    ("buffer.slowDisk", "Slow disk: the replay buffer dropped frames in the last few seconds", "Disco lento: o buffer de replay descartou quadros nos últimos segundos"),
    ("audio.unavailable", "Audio unavailable: {0}", "Áudio indisponível: {0}"),
    ("audio.listDevicesFailed", "Couldn't list the audio devices: {0}", "Não foi possível listar os dispositivos de áudio: {0}"),
    ("audio.listAppsFailed", "Couldn't list the apps playing audio: {0}", "Não foi possível listar os aplicativos com áudio: {0}"),
    ("capture.videoStalled", "Video stopped arriving {0} s ago; restarting capture", "O vídeo parou de chegar há {0} s; reiniciando a captura"),
    ("capture.audioStalled", "Audio stopped arriving {0} s ago; restarting audio", "O áudio parou de chegar há {0} s; reiniciando o áudio"),
    ("monitor.notConnected", "Monitor {0} isn't connected; capture is paused until it comes back", "O monitor {0} não está conectado; a captura fica parada até ele voltar"),
    ("monitor.disconnected", "Monitor {0} disconnected; capture resumes when it's reconnected", "Monitor {0} desconectado; a captura volta quando ele for reconectado"),
    ("monitors.listFailed", "Couldn't list the monitors: {0}", "Não foi possível listar os monitores: {0}"),
    ("clip.startFailed", "Couldn't start the clip: {0}", "Não foi possível iniciar o clipe: {0}"),
    ("clip.noVideo", "The buffer has no video yet", "O buffer ainda não tem vídeo"),
    ("clip.createFileFailed", "Couldn't create the clip file: {0}", "Não foi possível criar o arquivo do clipe: {0}"),
    ("clip.saveFailed", "Couldn't save the clip: {0}", "Não foi possível salvar o clipe: {0}"),
    ("clip.interrupted", "Lance closed before finishing the clip", "O Lance encerrou antes de terminar o clipe"),
    ("clip.sidecarFailed", "Couldn't save the clip's data: {0}", "Não foi possível salvar os dados do clipe: {0}"),
    ("clip.olderPartFailed", "Couldn't save the earlier part of the clip: {0}", "Não foi possível salvar a parte anterior do clipe: {0}"),
    ("recording.startFailed", "Couldn't start recording: {0}", "Não foi possível começar a gravar: {0}"),
    ("recording.videoNotStarted", "the video didn't start", "o vídeo não iniciou"),
    ("recording.videoStopped", "The video stopped before recording started", "O vídeo parou antes de começar a gravar"),
    ("recording.createFileFailed", "Couldn't create the recording file: {0}", "Não foi possível criar o arquivo da gravação: {0}"),
    ("recording.notRunning", "No recording in progress", "Não há gravação em andamento"),
    ("recording.noVideo", "The recording captured no video", "A gravação não capturou vídeo"),
    ("recording.failed", "The recording failed", "A gravação falhou"),
    ("recording.finishFailed", "Couldn't finish the recording: {0}", "Não foi possível finalizar a gravação: {0}"),
    ("recording.sidecarFailed", "Couldn't save the recording's data: {0}", "Não foi possível salvar os dados da gravação: {0}"),
    ("recording.segmentFailed", "Failed to write {0}: {1}", "Falha ao gravar {0}: {1}"),
    ("recording.internal", "The recording ended with an internal error", "A gravação terminou com erro interno"),
    ("ipc.badParams", "Invalid parameters: {0}", "Parâmetros inválidos: {0}"),
    ("ipc.setConfigNeedsFull", "Invalid parameters: setConfig needs the full configuration", "Parâmetros inválidos: setConfig precisa da configuração completa"),
    ("ipc.unknownMethod", "Unknown method: {0}", "Método desconhecido: {0}"),
    ("ipc.badRequest", "Invalid request: {0}", "Requisição inválida: {0}"),
    ("ipc.notSupported", "Not supported: {0}", "Não suportado: {0}"),
    ("config.invalid", "Invalid configuration: {0}", "Configuração inválida: {0}"),
    ("config.hotkeyInvalid", "Invalid shortcut: {0}", "Atalho inválido: {0}"),
    ("config.hotkeyDuplicate", "Shortcut {0} is repeated", "O atalho {0} está repetido"),
    ("config.saveFailed", "Couldn't save the configuration: {0}", "Não foi possível salvar a configuração: {0}"),
    ("video.nvencUnavailable", "NVIDIA video encoder unavailable: {0}", "Codificador de vídeo da NVIDIA indisponível: {0}"),
    ("video.captureFailed", "Couldn't capture monitor {0}: {1}", "Não foi possível capturar o monitor {0}: {1}"),
    ("video.capturePrimaryFailed", "Couldn't capture the primary monitor: {0}", "Não foi possível capturar o monitor principal: {0}"),
    ("video.failed", "Video failure: {0}", "Falha no vídeo: {0}"),
    ("hotkey.empty", "Empty shortcut", "Atalho vazio"),
    ("hotkey.unknownModifier", "Unknown modifier \"{0}\" in \"{1}\"", "Modificador desconhecido \"{0}\" em \"{1}\""),
    ("hotkey.repeatedModifier", "Repeated modifier in \"{0}\"", "Modificador repetido em \"{0}\""),
    ("hotkey.noKey", "Shortcut without a key in \"{0}\"", "Atalho sem tecla em \"{0}\""),
    ("hotkey.unknownKey", "Unknown key \"{0}\" in \"{1}\"", "Tecla desconhecida \"{0}\" em \"{1}\""),
    ("hotkey.threadStopped", "Shortcut thread stopped", "Thread de atalhos parada"),
    ("hotkey.threadNotResponding", "Shortcut thread isn't responding", "Thread de atalhos não respondeu"),
    ("hotkey.duplicate", "Shortcut {0} is repeated; only the first one works", "Atalho {0} repetido; só o primeiro vale"),
    ("hotkey.inUse", "Shortcut {0} is already used by another program", "O atalho {0} já está em uso por outro programa"),
    ("hotkey.registerFailed", "Couldn't register shortcut {0}: {1}", "Não foi possível registrar o atalho {0}: {1}"),
    ("voice.modelMissing", "Voice model not found.", "Modelo de voz não encontrado."),
    ("voice.modelMissingAt", "Voice model not found in {0}. Reinstall Lance to use voice commands.", "Modelo de voz não encontrado em {0}. Reinstale o Lance para usar os comandos de voz."),
    ("voice.libMissing", "Voice model not found: {0} is missing. Reinstall Lance to use voice commands.", "Modelo de voz não encontrado: falta {0}. Reinstale o Lance para usar os comandos de voz."),
    ("voice.unavailable", "Speech recognition unavailable: {0}", "Reconhecimento de voz indisponível: {0}"),
    ("voice.calibrate.emptyWord", "Type the wake word.", "Digite a palavra de ativação."),
    ("voice.calibrate.inactive", "Speech recognition isn't running.", "O reconhecimento de voz não está ativo."),
    ("voice.calibrate.stopped", "Speech recognition was turned off.", "O reconhecimento de voz foi desligado."),
    ("voice.calibrate.timeout", "Timed out waiting for the word.", "Tempo esgotado esperando a palavra."),
    ("voice.calibrate.noMic", "Microphone unavailable.", "Microfone indisponível."),
    ("voice.calibrate.failed", "Calibration failed: {0}", "A calibração falhou: {0}"),
    ("voice.reason.nothing", "nothing recognized", "nada reconhecido"),
    ("voice.reason.unrecognized", "speech not recognized", "fala não reconhecida"),
    ("voice.reason.noWake", "no wake word", "sem palavra de ativação"),
    ("voice.reason.lowWake", "low confidence in the wake word ({0} < {1})", "confiança baixa na palavra de ativação ({0} < {1})"),
    ("voice.reason.unknownCommand", "command not recognized", "comando não reconhecido"),
    ("voice.reason.midSentence", "wake word in the middle of a sentence", "palavra de ativação no meio da frase"),
    ("voice.reason.soundAlike", "word that sounds like the wake word ({0})", "palavra parecida com a de ativação ({0})"),
    ("voice.reason.notCommand", "sentence doesn't look like a command ({0})", "frase não parece um comando ({0})"),
    ("voice.reason.beyondCommand", "speech beyond the command ({0})", "fala além do comando ({0})"),
    ("voice.reason.armed", "wake word heard, waiting for the command", "palavra de ativação ouvida, aguardando comando"),
    ("voice.reason.testMode", "test mode", "modo de teste"),
    ("voice.reason.cooldown", "waiting for the interval between commands", "aguardando intervalo entre comandos"),
    ("ui.notFound", "Couldn't find {0}", "Não encontrei o {0}"),
    ("ui.openFailed", "Couldn't open {0}: {1}", "Não foi possível abrir {0}: {1}"),
    ("track.numbered", "Track {0}", "Faixa {0}"),
    ("track.gameAndSystem", "Game and system", "Jogo e sistema"),
    ("tray.open", "Open Lance", "Abrir Lance"),
    ("tray.clipNow", "Clip now (2 min)", "Clipar agora (2 min)"),
    ("tray.startRecording", "Start recording", "Iniciar gravação"),
    ("tray.stopRecording", "Stop recording", "Parar gravação"),
    ("tray.voiceOn", "Voice: on", "Voz: ligada"),
    ("tray.voiceOff", "Voice: off", "Voz: desligada"),
    ("tray.pauseBuffer", "Pause buffer", "Pausar buffer"),
    ("tray.resumeBuffer", "Resume buffer", "Retomar buffer"),
    ("tray.exit", "Exit", "Sair"),
    ("tray.update", "Update to {0}", "Atualizar para {0}"),
    ("tray.tip.savingClips.one", "Saving 1 clip before exiting…", "Salvando 1 clipe antes de sair…"),
    ("tray.tip.savingClips.other", "Saving {0} clips before exiting…", "Salvando {0} clipes antes de sair…"),
    ("tray.tip.bufferPaused", "Buffer paused", "Buffer pausado"),
    ("tray.tip.buffer", "Buffer: {0} of {1} min", "Buffer: {0} de {1} min"),
    ("tray.tip.recording", " · Recording {0}", " · Gravando {0}"),
    ("tray.tip.voiceOff", "Voice: off", "Voz: desligada"),
    ("tray.tip.voiceUnavailable", "Voice: unavailable", "Voz: indisponível"),
    ("tray.tip.voiceOn", "Voice: on", "Voz: ligada"),
    ("tray.tip.pipeBusy", "App can't connect (pipe busy)", "App não consegue conectar (pipe ocupado)"),
    ("tray.tip.lastClip", "Last clip: {0} ({1} s)", "Último clipe: {0} ({1} s)"),
    ("tray.tip.updateReady", "Update {0} ready", "Atualização {0} pronta"),
    ("tray.tip.updated", "Updated to {0}", "Atualizado para {0}"),
    ("update.disabled", "Updates are turned off", "As atualizações estão desligadas"),
    ("update.tryAgainIn", "Try again in {0} s", "Tente de novo em {0} s"),
    ("update.devBuild", "Development build: updates are disabled", "Versão de desenvolvimento: atualizações desativadas"),
    ("update.busy", "Can't update now: {0}", "Não dá para atualizar agora: {0}"),
    ("update.blocker.recording", "a recording is in progress", "há uma gravação em andamento"),
    ("update.blocker.saving", "a clip is being saved", "um clipe está sendo salvo"),
    ("update.blocker.voiceTest", "the voice test is running", "o teste de voz está em andamento"),
    ("update.none", "No update available", "Nenhuma atualização disponível"),
    ("update.installing", "Lance is closing to install an update", "O Lance está fechando para instalar uma atualização"),
];

pub fn template(code: &str, lang: Lang) -> Option<&'static str> {
    catalog.iter().find(|(c, _, _)| *c == code).map(|(_, en, pt)| if lang == Lang::PtBr { *pt } else { *en })
}

pub fn intern(code: &str) -> Option<&'static str> {
    catalog.iter().find(|(c, _, _)| *c == code).map(|(c, _, _)| *c)
}

pub fn placeholders(t: &str) -> Vec<usize> {
    let bytes = t.as_bytes();
    let mut found = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' && i + 2 < bytes.len() && bytes[i + 1].is_ascii_digit() && bytes[i + 2] == b'}' {
            let n = (bytes[i + 1] - b'0') as usize;
            if !found.contains(&n) {
                found.push(n);
            }
            i += 3;
        } else {
            i += 1;
        }
    }
    found.sort();
    found
}

pub fn fill(t: &str, args: &[String]) -> String {
    let mut out = String::with_capacity(t.len() + args.iter().map(|a| a.len()).sum::<usize>());
    let mut rest = t;
    while let Some(start) = rest.find('{') {
        let tail = &rest[start..];
        let b = tail.as_bytes();
        if b.len() >= 3 && b[1].is_ascii_digit() && b[2] == b'}' {
            out.push_str(&rest[..start]);
            let n = (b[1] - b'0') as usize;
            out.push_str(args.get(n).map(String::as_str).unwrap_or(""));
            rest = &tail[3..];
        } else {
            out.push_str(&rest[..start + 1]);
            rest = &tail[1..];
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    #[test]
    fn langParsesTags() {
        assert_eq!(Lang::parse("en"), Lang::En);
        assert_eq!(Lang::parse("en-US"), Lang::En);
        assert_eq!(Lang::parse(" pt-br "), Lang::PtBr);
        assert_eq!(Lang::parse("PT"), Lang::PtBr);
        assert_eq!(Lang::parse(""), Lang::En);
        assert_eq!(Lang::parse("klingon"), Lang::En);
        assert_eq!(Lang::PtBr.tag(), "pt-BR");
        assert_eq!(Lang::En.tag(), "en");
        assert_eq!(Lang::fromIndex(Lang::PtBr.index()), Lang::PtBr);
        assert_eq!(Lang::fromIndex(Lang::En.index()), Lang::En);
        assert_eq!(Lang::PtBr.decimal(1.25, 1), "1,2");
        assert_eq!(Lang::En.decimal(3.5, 1), "3.5");
    }

    #[test]
    fn fillReplacesPlaceholders() {
        assert_eq!(fill("a {0} b {1} {0}", &["x".into(), "y".into()]), "a x b y x");
        assert_eq!(fill("{0}", &[]), "");
        assert_eq!(fill("{x} {", &["a".into()]), "{x} {");
        assert_eq!(fill("ção {0}", &["é".into()]), "ção é");
        assert_eq!(placeholders("{1} a {0} {1}"), vec![0, 1]);
    }

    #[test]
    fn messagesRenderInBothLanguages() {
        let m = Msg::new("hotkey.inUse").arg("Alt+F10");
        assert_eq!(m.text(Lang::En), "Shortcut Alt+F10 is already used by another program");
        assert_eq!(m.text(Lang::PtBr), "O atalho Alt+F10 já está em uso por outro programa");
        assert_eq!(m.to_string(), m.text(Lang::En));
        let nested = Msg::new("config.hotkeyInvalid").inner(Msg::new("hotkey.unknownKey").arg("Xyz").arg("Alt+Xyz"));
        assert_eq!(nested.text(Lang::En), "Invalid shortcut: Unknown key \"Xyz\" in \"Alt+Xyz\"");
        assert_eq!(nested.text(Lang::PtBr), "Atalho inválido: Tecla desconhecida \"Xyz\" em \"Alt+Xyz\"");
        assert_eq!(nested.argTexts(Lang::En), vec!["Unknown key \"Xyz\" in \"Alt+Xyz\"".to_string()]);
        assert_eq!(Msg::new("sem.codigo").text(Lang::En), "sem.codigo");
        assert_eq!(Msg::fromCode("voice.reason.testMode", &[]).map(|m| m.text(Lang::PtBr)).as_deref(), Some("modo de teste"));
        assert!(Msg::fromCode("nope.code", &[]).is_none());
        let e = anyhow::Error::new(Msg::new("clip.noVideo")).context("reading");
        assert_eq!(fromError(&e, "clip.saveFailed"), Msg::new("clip.noVideo"));
        let e = anyhow::anyhow!("disk gone");
        assert_eq!(fromError(&e, "clip.saveFailed").text(Lang::En), "Couldn't save the clip: disk gone");
    }

    #[test]
    fn catalogIsConsistent() {
        let mut codes: Vec<&str> = catalog.iter().map(|(c, _, _)| *c).collect();
        let total = codes.len();
        codes.sort();
        codes.dedup();
        assert_eq!(codes.len(), total, "códigos repetidos no catálogo");
        for (code, en, pt) in catalog {
            assert!(!code.is_empty() && !en.trim().is_empty() && !pt.trim().is_empty(), "{code}");
            assert_eq!(placeholders(en), placeholders(pt), "{code}");
            let p = placeholders(en);
            assert!(p.iter().enumerate().all(|(i, n)| i == *n), "{code}: {p:?}");
            assert!(code.split('.').all(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric())), "{code}");
        }
    }

    fn rustFiles(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                if p.file_name().is_some_and(|n| n != "target") {
                    rustFiles(&p, out);
                }
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }

    fn literalsAfter(text: &str, marker: &str) -> Vec<String> {
        let mut found = Vec::new();
        let mut rest = text;
        while let Some(i) = rest.find(marker) {
            let tail = &rest[i + marker.len()..];
            if let Some(end) = tail.find('"') {
                found.push(format!("{}{}", marker.trim_start_matches("Msg::new(\"").trim_start_matches('"'), &tail[..end]));
            }
            rest = tail;
        }
        found
    }

    #[test]
    fn everyCodeInTheSourcesIsInTheCatalog() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut files = Vec::new();
        rustFiles(&crates, &mut files);
        assert!(files.len() > 20, "{}", files.len());
        let mut missing = Vec::new();
        let mut seen = 0;
        for f in files {
            let full = std::fs::read_to_string(&f).unwrap_or_default();
            let text = full.split("#[cfg(test)]").next().unwrap_or_default();
            let mut codes = literalsAfter(text, "Msg::new(\"");
            codes.extend(literalsAfter(text, "\"voice.reason."));
            codes.extend(literalsAfter(text, "\"voice.calibrate."));
            codes.extend(literalsAfter(text, "\"tray."));
            for code in codes {
                seen += 1;
                if code.is_empty() || code.ends_with('.') {
                    continue;
                }
                if intern(&code).is_none() {
                    missing.push(format!("{}: {code}", f.display()));
                }
            }
        }
        assert!(seen > 50, "{seen}");
        assert!(missing.is_empty(), "{missing:#?}");
    }
}
