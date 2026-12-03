#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VoiceCommand {
    Clip { seconds: u32 },
    ClipDefault,
    StartRecording,
    StopRecording
}

impl VoiceCommand {
    pub fn label(&self) -> String {
        match self {
            VoiceCommand::Clip { seconds } => format!("clip:{seconds}"),
            VoiceCommand::ClipDefault => "clipDefault".into(),
            VoiceCommand::StartRecording => "startRecording".into(),
            VoiceCommand::StopRecording => "stopRecording".into()
        }
    }
}

pub const maxClipSeconds: u32 = 3600;

pub(crate) const unkToken: &str = "[unk]";

pub(crate) const clipVerbs: &[&str] = &["clipe", "clip", "grava", "salva", "corta"];
pub(crate) const fillerWords: &[&str] = &["os", "as", "o", "a", "isso", "aí", "últimos", "últimas", "último", "última", "até", "atrás", "de", "por", "favor"];
pub(crate) const startVerbs: &[&str] = &["começa", "começar", "inicia", "iniciar"];
pub(crate) const stopVerbs: &[&str] = &["para", "parar", "encerra", "encerrar", "termina", "terminar"];
pub(crate) const recordingNouns: &[&str] = &["gravar", "gravação"];
pub(crate) const unitWords: &[&str] = &["segundo", "segundos", "minuto", "minutos", "hora", "horas", "meio", "meia", "e"];
pub(crate) const numberWords: &[&str] = &[
    "um", "uma", "dois", "duas", "três", "quatro", "cinco", "seis", "sete", "oito", "nove", "dez", "onze", "doze", "treze", "catorze",
    "quatorze", "quinze", "dezesseis", "dezessete", "dezoito", "dezenove", "vinte", "trinta", "quarenta", "cinquenta", "sessenta",
    "setenta", "oitenta", "noventa", "cem", "cento"
];

pub(crate) fn grammarVocabulary() -> Vec<&'static str> {
    let mut v = Vec::new();
    for list in [clipVerbs, fillerWords, startVerbs, stopVerbs, recordingNouns, unitWords, numberWords] {
        v.extend_from_slice(list);
    }
    v
}

pub fn stripAccents(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            _ => c
        })
        .collect()
}

pub fn normalizeWord(word: &str) -> String {
    let lower = word.trim().to_lowercase();
    if lower == unkToken {
        return lower;
    }
    stripAccents(&lower).chars().filter(|c| c.is_alphanumeric() || *c == '-').collect()
}

pub(crate) fn tokenize(words: &[String]) -> Vec<String> {
    words.iter().flat_map(|w| w.split_whitespace().map(normalizeWord).collect::<Vec<_>>()).filter(|w| !w.is_empty()).collect()
}

pub(crate) fn aliasTokens(aliases: &[String]) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = aliases.iter().map(|a| a.split_whitespace().map(normalizeWord).filter(|w| !w.is_empty()).collect::<Vec<_>>()).filter(|t| !t.is_empty()).collect();
    out.sort_by(|a, b| b.len().cmp(&a.len()));
    out.dedup();
    out
}

pub(crate) fn matchAlias(tokens: &[String], at: usize, aliases: &[Vec<String>]) -> Option<usize> {
    aliases.iter().find(|a| tokens.len() >= at + a.len() && tokens[at..at + a.len()] == a[..]).map(|a| a.len())
}

fn isIn(word: &str, list: &[&str]) -> bool {
    list.iter().any(|w| stripAccents(w) == word)
}

fn isFiller(word: &str) -> bool {
    isIn(word, fillerWords) || matches!(word, "ai" | "atras" | "ate" | "ultimos" | "ultimas" | "ultimo" | "ultima")
}

fn smallNumber(word: &str) -> Option<u32> {
    Some(match word {
        "um" | "uma" => 1,
        "dois" | "duas" => 2,
        "tres" => 3,
        "quatro" => 4,
        "cinco" => 5,
        "seis" => 6,
        "sete" => 7,
        "oito" => 8,
        "nove" => 9,
        "dez" => 10,
        "onze" => 11,
        "doze" => 12,
        "treze" => 13,
        "catorze" | "quatorze" => 14,
        "quinze" => 15,
        "dezesseis" | "dezasseis" => 16,
        "dezessete" | "dezassete" => 17,
        "dezoito" => 18,
        "dezenove" | "dezanove" => 19,
        _ => return None
    })
}

fn tensNumber(word: &str) -> Option<u32> {
    Some(match word {
        "vinte" => 20,
        "trinta" => 30,
        "quarenta" => 40,
        "cinquenta" => 50,
        "sessenta" => 60,
        "setenta" => 70,
        "oitenta" => 80,
        "noventa" => 90,
        _ => return None
    })
}

fn below100(t: &[String], pos: usize) -> Option<(u32, usize)> {
    let w = t.get(pos)?;
    if let Some(tens) = tensNumber(w) {
        if t.get(pos + 1).map(|s| s == "e").unwrap_or(false) {
            if let Some(u) = t.get(pos + 2).and_then(|s| smallNumber(s)).filter(|u| *u <= 9) {
                return Some((tens + u, 3));
            }
        }
        if let Some(u) = t.get(pos + 1).and_then(|s| smallNumber(s)).filter(|u| *u <= 9) {
            return Some((tens + u, 2));
        }
        return Some((tens, 1));
    }
    smallNumber(w).map(|v| (v, 1))
}

fn parseNumber(t: &[String], pos: usize) -> Option<(u32, usize)> {
    let w = t.get(pos)?;
    match w.as_str() {
        "cem" => Some((100, 1)),
        "cento" => {
            if t.get(pos + 1).map(|s| s == "e").unwrap_or(false) {
                if let Some((v, used)) = below100(t, pos + 2) {
                    return Some((100 + v, 2 + used));
                }
            }
            if let Some((v, used)) = below100(t, pos + 1) {
                return Some((100 + v, 1 + used));
            }
            Some((100, 1))
        }
        _ => below100(t, pos)
    }
}

fn unitOf(word: &str) -> Option<(u32, bool)> {
    Some(match word {
        "segundo" => (1, false),
        "segundos" => (1, true),
        "minuto" => (60, false),
        "minutos" => (60, true),
        "hora" => (3600, false),
        "horas" => (3600, true),
        _ => return None
    })
}

fn isHalf(word: &str) -> bool {
    word == "meio" || word == "meia"
}

pub(crate) fn parseDuration(t: &[String]) -> Option<u32> {
    let mut total: u64 = 0;
    let mut lastUnit: u32 = u32::MAX;
    let mut pos = 0;
    let mut parts = 0;
    let mut closed = false;
    while pos < t.len() {
        if closed {
            return None;
        }
        if parts > 0 && t[pos] == "e" {
            pos += 1;
            if pos >= t.len() {
                return None;
            }
            if isHalf(&t[pos]) && lastUnit != u32::MAX && lastUnit > 1 {
                total += (lastUnit / 2) as u64;
                pos += 1;
                closed = true;
                continue;
            }
        }
        let w = &t[pos];
        if isHalf(w) {
            let (unit, _) = unitOf(t.get(pos + 1)?)?;
            if unit >= lastUnit || unit < 60 {
                return None;
            }
            total += (unit / 2) as u64;
            lastUnit = unit;
            pos += 2;
            parts += 1;
            continue;
        }
        if let Some((n, used)) = parseNumber(t, pos) {
            pos += used;
            if let Some((unit, _)) = t.get(pos).and_then(|s| unitOf(s)) {
                if unit >= lastUnit {
                    return None;
                }
                total += n as u64 * unit as u64;
                lastUnit = unit;
                pos += 1;
            } else if lastUnit != u32::MAX && lastUnit > 1 && n < 60 {
                let unit = lastUnit / 60;
                total += n as u64 * unit as u64;
                lastUnit = unit;
                closed = true;
            } else {
                return None;
            }
            parts += 1;
            continue;
        }
        if let Some((unit, plural)) = unitOf(w) {
            if plural || parts > 0 {
                return None;
            }
            total += unit as u64;
            lastUnit = unit;
            pos += 1;
            parts += 1;
            continue;
        }
        return None;
    }
    if parts == 0 || total == 0 {
        return None;
    }
    Some(total.min(maxClipSeconds as u64) as u32)
}

pub(crate) fn parseBody(tokens: &[String]) -> Option<VoiceCommand> {
    if tokens.iter().any(|w| w == unkToken) {
        return None;
    }
    let core: Vec<String> = tokens.iter().filter(|w| !isFiller(w)).cloned().collect();
    let first = core.first()?;
    if isIn(first, startVerbs) || isIn(first, stopVerbs) {
        if core.len() == 2 && isIn(&core[1], recordingNouns) {
            return Some(if isIn(first, startVerbs) { VoiceCommand::StartRecording } else { VoiceCommand::StopRecording });
        }
        return None;
    }
    let isClip = isIn(first, clipVerbs);
    let mut rest = if isClip { &core[1..] } else { &core[..] };
    if isClip && rest.first().is_some_and(|w| w == "para" || w == "pra") {
        rest = &rest[1..];
    }
    if rest.is_empty() {
        return Some(VoiceCommand::ClipDefault);
    }
    parseDuration(rest).map(|seconds| VoiceCommand::Clip { seconds })
}

pub(crate) fn splitWake(tokens: &[String], aliases: &[Vec<String>]) -> Option<(usize, usize)> {
    let start = tokens.iter().position(|w| w != unkToken)?;
    let len = matchAlias(tokens, start, aliases)?;
    Some((start, len))
}

pub fn parseCommand(words: &[String], wakeAliases: &[String]) -> Option<VoiceCommand> {
    let tokens = tokenize(words);
    let aliases = aliasTokens(wakeAliases);
    let mut pos = 0;
    while pos < tokens.len() && tokens[pos] == unkToken {
        pos += 1;
    }
    if !aliases.is_empty() {
        let (start, len) = splitWake(&tokens, &aliases)?;
        pos = start + len;
        while let Some(more) = matchAlias(&tokens, pos, &aliases) {
            pos += more;
        }
    }
    let mut end = tokens.len();
    while end > pos && tokens[end - 1] == unkToken {
        end -= 1;
    }
    parseBody(&tokens[pos..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> Option<VoiceCommand> {
        let words: Vec<String> = s.split_whitespace().map(String::from).collect();
        parseCommand(&words, &["jarbas".to_string()])
    }

    fn clip(seconds: u32) -> Option<VoiceCommand> {
        Some(VoiceCommand::Clip { seconds })
    }

    #[test]
    fn bareVerbs() {
        for v in ["clipe", "clip", "grava", "salva", "corta"] {
            assert_eq!(p(&format!("jarbas {v}")), Some(VoiceCommand::ClipDefault), "{v}");
        }
        assert_eq!(p("jarbas clipe isso"), Some(VoiceCommand::ClipDefault));
        assert_eq!(p("jarbas clipe isso aí"), Some(VoiceCommand::ClipDefault));
        assert_eq!(p("jarbas clipe isso ai por favor"), Some(VoiceCommand::ClipDefault));
        assert_eq!(p("jarbas salva isso"), Some(VoiceCommand::ClipDefault));
    }

    #[test]
    fn wakeRequired() {
        assert_eq!(p("clipe trinta segundos"), None);
        assert_eq!(p("vinte [unk] dez uma"), None);
        assert_eq!(p("o jarbas clipe"), None);
        assert_eq!(p("jarbas"), None);
        assert_eq!(p("jarbas isso"), None);
        assert_eq!(p(""), None);
        assert_eq!(p("[unk] [unk]"), None);
    }

    #[test]
    fn unkHandling() {
        assert_eq!(p("[unk] jarbas clipe"), Some(VoiceCommand::ClipDefault));
        assert_eq!(p("jarbas clipe trinta segundos [unk]"), clip(30));
        assert_eq!(p("jarbas clipe [unk] trinta segundos"), None);
        assert_eq!(p("jarbas jarbas clipe"), Some(VoiceCommand::ClipDefault));
    }

    #[test]
    fn noAliasesMeansNoWakeCheck() {
        let words: Vec<String> = "clipe dois minutos".split_whitespace().map(String::from).collect();
        assert_eq!(parseCommand(&words, &[]), clip(120));
    }

    #[test]
    fn lastMinutes() {
        assert_eq!(p("jarbas clipe os últimos cinco minutos"), clip(300));
        assert_eq!(p("jarbas clipe os ultimos cinco minutos"), clip(300));
        assert_eq!(p("jarbas último cinco minutos"), clip(300));
        assert_eq!(p("jarbas últimos cinco minutos"), clip(300));
        assert_eq!(p("jarbas grava os últimos trinta segundos"), clip(30));
        assert_eq!(p("jarbas salva as últimas duas horas"), clip(3600));
        assert_eq!(p("jarbas clipe o último minuto"), clip(60));
        assert_eq!(p("jarbas clipe a última hora"), clip(3600));
        assert_eq!(p("jarbas clipe os últimos minutos"), None);
    }

    #[test]
    fn untilAgo() {
        assert_eq!(p("jarbas isso até dois minutos atrás"), clip(120));
        assert_eq!(p("jarbas clipe isso até dois minutos atrás"), clip(120));
        assert_eq!(p("jarbas clipe ate dois minutos atras"), clip(120));
        assert_eq!(p("jarbas corta de três minutos atrás"), clip(180));
    }

    #[test]
    fn plainDurations() {
        assert_eq!(p("jarbas trinta segundos"), clip(30));
        assert_eq!(p("jarbas clipe trinta segundos"), clip(30));
        assert_eq!(p("jarbas clipe um minuto"), clip(60));
        assert_eq!(p("jarbas clipe uma hora"), clip(3600));
        assert_eq!(p("jarbas clipe dez segundos"), clip(10));
        assert_eq!(p("jarbas clipe quarenta e cinco segundos"), clip(45));
        assert_eq!(p("jarbas clipe noventa segundos"), clip(90));
        assert_eq!(p("jarbas clipe cem segundos"), clip(100));
        assert_eq!(p("jarbas clipe cento e vinte segundos"), clip(120));
        assert_eq!(p("jarbas clipe cento e cinco segundos"), clip(105));
        assert_eq!(p("jarbas clipe cento e quinze segundos"), clip(115));
        assert_eq!(p("jarbas clipe vinte e cinco minutos"), clip(1500));
        assert_eq!(p("jarbas clipe duas horas"), clip(3600));
        assert_eq!(p("jarbas clipe cento e vinte minutos"), clip(3600));
    }

    #[test]
    fn droppedConjunction() {
        assert_eq!(p("jarbas clipe vinte cinco segundos"), clip(25));
        assert_eq!(p("jarbas clipe os últimos quarenta cinco segundos"), clip(45));
        assert_eq!(p("jarbas clipe cento vinte segundos"), clip(120));
        assert_eq!(p("jarbas clipe cento vinte cinco segundos"), clip(125));
        assert_eq!(p("jarbas clipe cento cinco segundos"), clip(105));
        assert_eq!(p("jarbas clipe cento e vinte cinco segundos"), clip(125));
        assert_eq!(p("jarbas clipe trinta e cinco minutos"), clip(2100));
    }

    #[test]
    fn halves() {
        assert_eq!(p("jarbas um minuto e meio"), clip(90));
        assert_eq!(p("jarbas clipe um minuto e meio"), clip(90));
        assert_eq!(p("jarbas clipe dois minutos e meio"), clip(150));
        assert_eq!(p("jarbas clipe meio minuto"), clip(30));
        assert_eq!(p("jarbas clipe meia hora"), clip(1800));
        assert_eq!(p("jarbas clipe uma hora e meia"), clip(3600));
        assert_eq!(p("jarbas clipe meio"), None);
        assert_eq!(p("jarbas clipe meio segundo"), None);
        assert_eq!(p("jarbas clipe dez segundos e meio"), None);
        assert_eq!(p("jarbas clipe um minuto e meio e dez segundos"), None);
    }

    #[test]
    fn combos() {
        assert_eq!(p("jarbas clipe dois minutos e trinta segundos"), clip(150));
        assert_eq!(p("jarbas clipe dois minutos trinta segundos"), clip(150));
        assert_eq!(p("jarbas clipe dois minutos e trinta"), clip(150));
        assert_eq!(p("jarbas clipe um minuto e quinze segundos"), clip(75));
        assert_eq!(p("jarbas clipe um minuto e trinta e cinco segundos"), clip(95));
        assert_eq!(p("jarbas clipe meia hora e dez minutos"), clip(2400));
        assert_eq!(p("jarbas clipe meio minuto e dez segundos"), clip(40));
        assert_eq!(p("jarbas clipe trinta segundos e dois minutos"), None);
        assert_eq!(p("jarbas clipe dois minutos e dois minutos"), None);
        assert_eq!(p("jarbas clipe uma hora e dez minutos"), clip(3600));
    }

    #[test]
    fn numbersExhaustive() {
        let units = ["", "um", "dois", "três", "quatro", "cinco", "seis", "sete", "oito", "nove"];
        let teens = ["dez", "onze", "doze", "treze", "catorze", "quinze", "dezesseis", "dezessete", "dezoito", "dezenove"];
        let tens = ["", "", "vinte", "trinta", "quarenta", "cinquenta", "sessenta", "setenta", "oitenta", "noventa"];
        let spell = |n: u32| -> String {
            let below = |m: u32| -> String {
                if m < 10 {
                    units[m as usize].to_string()
                } else if m < 20 {
                    teens[(m - 10) as usize].to_string()
                } else if m % 10 == 0 {
                    tens[(m / 10) as usize].to_string()
                } else {
                    format!("{} e {}", tens[(m / 10) as usize], units[(m % 10) as usize])
                }
            };
            if n == 100 { "cem".into() } else if n > 100 { format!("cento e {}", below(n - 100)) } else { below(n) }
        };
        for n in 1..=120 {
            assert_eq!(p(&format!("jarbas clipe {} segundos", spell(n))), clip(n), "{n} {}", spell(n));
            assert_eq!(p(&format!("jarbas {} minutos", spell(n))), clip((n * 60).min(3600)), "{n}");
        }
    }

    #[test]
    fn feminineAndVariants() {
        assert_eq!(p("jarbas clipe duas horas"), clip(3600));
        assert_eq!(p("jarbas clipe uma hora"), clip(3600));
        assert_eq!(p("jarbas clipe quatorze segundos"), clip(14));
        assert_eq!(p("jarbas clipe catorze segundos"), clip(14));
        assert_eq!(p("jarbas clipe tres minutos"), clip(180));
        assert_eq!(p("jarbas clipe cinqüenta segundos"), clip(50));
        assert_eq!(p("JARBAS Clipe Trinta Segundos"), clip(30));
        assert_eq!(p("jarbas, clipe trinta segundos."), clip(30));
    }

    #[test]
    fn recording() {
        assert_eq!(p("jarbas começa a gravar"), Some(VoiceCommand::StartRecording));
        assert_eq!(p("jarbas comeca a gravacao"), Some(VoiceCommand::StartRecording));
        assert_eq!(p("jarbas começar a gravação"), Some(VoiceCommand::StartRecording));
        assert_eq!(p("jarbas inicia a gravação"), Some(VoiceCommand::StartRecording));
        assert_eq!(p("jarbas iniciar gravação"), Some(VoiceCommand::StartRecording));
        assert_eq!(p("jarbas inicia a gravar"), Some(VoiceCommand::StartRecording));
        assert_eq!(p("jarbas para a gravação"), Some(VoiceCommand::StopRecording));
        assert_eq!(p("jarbas para de gravar"), Some(VoiceCommand::StopRecording));
        assert_eq!(p("jarbas parar a gravação"), Some(VoiceCommand::StopRecording));
        assert_eq!(p("jarbas encerra a gravação"), Some(VoiceCommand::StopRecording));
        assert_eq!(p("jarbas encerrar gravação"), Some(VoiceCommand::StopRecording));
        assert_eq!(p("jarbas termina a gravação"), Some(VoiceCommand::StopRecording));
        assert_eq!(p("jarbas terminar de gravar por favor"), Some(VoiceCommand::StopRecording));
        assert_eq!(p("jarbas para"), None);
        assert_eq!(p("jarbas começa"), None);
        assert_eq!(p("jarbas começa a gravar trinta segundos"), None);
        assert_eq!(p("jarbas gravar"), None);
        assert_eq!(p("jarbas gravação"), None);
    }

    #[test]
    fn clipParaIsClipar() {
        assert_eq!(p("jarbas clip para os últimos trinta segundos"), clip(30));
        assert_eq!(p("jarbas clipe para os últimos cinco minutos"), clip(300));
        assert_eq!(p("jarbas clip pra dois minutos"), clip(120));
        assert_eq!(p("jarbas clip para"), Some(VoiceCommand::ClipDefault));
        assert_eq!(p("jarbas grava para de gravar"), None);
        assert_eq!(p("jarbas para os últimos trinta segundos"), None);
        assert_eq!(p("jarbas clip para para trinta segundos"), None);
    }

    #[test]
    fn rejectsGarbage() {
        assert_eq!(p("jarbas clipe trinta"), None);
        assert_eq!(p("jarbas trinta"), None);
        assert_eq!(p("jarbas clipe segundos"), None);
        assert_eq!(p("jarbas clipe e"), None);
        assert_eq!(p("jarbas clipe trinta segundos e"), None);
        assert_eq!(p("jarbas clipe clipe"), None);
        assert_eq!(p("jarbas segundos minutos"), None);
        assert_eq!(p("jarbas a de o"), None);
        assert_eq!(p("jarbas vinte dez"), None);
        assert_eq!(p("jarbas clipe vinte e dez segundos"), None);
        assert_eq!(p("jarbas clipe vinte dez segundos"), None);
        assert_eq!(p("jarbas clipe cinco vinte segundos"), None);
    }

    #[test]
    fn multiWordAlias() {
        let words: Vec<String> = "ei jarbas clipe".split_whitespace().map(String::from).collect();
        assert_eq!(parseCommand(&words, &["ei jarbas".into(), "jarbas".into()]), Some(VoiceCommand::ClipDefault));
        let words: Vec<String> = "ei clipe".split_whitespace().map(String::from).collect();
        assert_eq!(parseCommand(&words, &["ei jarbas".into()]), None);
    }

    #[test]
    fn normalization() {
        assert_eq!(normalizeWord("Gravação"), "gravacao");
        assert_eq!(normalizeWord("ÚLTIMOS"), "ultimos");
        assert_eq!(normalizeWord("[unk]"), "[unk]");
        assert_eq!(normalizeWord("atrás,"), "atras");
    }
}
