pub(crate) mod en;
pub(crate) mod pt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VoiceLang {
    PtBr,
    #[default]
    En
}

impl VoiceLang {
    pub fn parse(tag: &str) -> VoiceLang {
        if tag.trim().to_ascii_lowercase().starts_with("pt") { VoiceLang::PtBr } else { VoiceLang::En }
    }

    pub fn tag(self) -> &'static str {
        match self {
            VoiceLang::PtBr => "pt-BR",
            VoiceLang::En => "en"
        }
    }
}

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

pub(crate) fn grammarVocabulary(lang: VoiceLang) -> Vec<&'static str> {
    match lang {
        VoiceLang::PtBr => pt::grammarVocabulary(),
        VoiceLang::En => en::grammarVocabulary()
    }
}

fn bodyParser(lang: VoiceLang) -> fn(&[String]) -> Option<VoiceCommand> {
    match lang {
        VoiceLang::PtBr => pt::parseBody,
        VoiceLang::En => en::parseBody
    }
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

pub(crate) fn tokenize(words: &[String], lang: VoiceLang) -> Vec<String> {
    let split = |w: &str| -> Vec<String> {
        match lang {
            VoiceLang::PtBr => w.split_whitespace().map(normalizeWord).collect(),
            VoiceLang::En => w.split_whitespace().map(normalizeWord).flat_map(|t| t.split('-').map(String::from).collect::<Vec<_>>()).collect()
        }
    };
    words.iter().flat_map(|w| split(w)).filter(|w| !w.is_empty()).collect()
}

pub(crate) fn aliasTokens(aliases: &[String]) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = aliases.iter().map(|a| a.split_whitespace().map(normalizeWord).filter(|w| !w.is_empty()).collect::<Vec<_>>()).filter(|t| !t.is_empty()).collect();
    out.sort_by_key(|a| std::cmp::Reverse(a.len()));
    out.dedup();
    out
}

pub(crate) fn matchAlias(tokens: &[String], at: usize, aliases: &[Vec<String>]) -> Option<usize> {
    aliases.iter().find(|a| tokens.len() >= at + a.len() && tokens[at..at + a.len()] == a[..]).map(|a| a.len())
}

pub(crate) fn splitWake(tokens: &[String], aliases: &[Vec<String>]) -> Option<(usize, usize)> {
    let start = tokens.iter().position(|w| w != unkToken)?;
    let len = matchAlias(tokens, start, aliases)?;
    Some((start, len))
}

pub fn parseCommandIn(lang: VoiceLang, words: &[String], wakeAliases: &[String]) -> Option<VoiceCommand> {
    let tokens = tokenize(words, lang);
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
    bodyParser(lang)(&tokens[pos..end])
}

pub fn parseCommand(words: &[String], wakeAliases: &[String]) -> Option<VoiceCommand> {
    parseCommandIn(VoiceLang::PtBr, words, wakeAliases)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languageTags() {
        assert_eq!(VoiceLang::parse("pt-BR"), VoiceLang::PtBr);
        assert_eq!(VoiceLang::parse(" PT "), VoiceLang::PtBr);
        assert_eq!(VoiceLang::parse("en"), VoiceLang::En);
        assert_eq!(VoiceLang::parse("en-US"), VoiceLang::En);
        assert_eq!(VoiceLang::parse(""), VoiceLang::En);
        assert_eq!(VoiceLang::parse("xx"), VoiceLang::En);
        assert_eq!(VoiceLang::default(), VoiceLang::En);
        for l in [VoiceLang::PtBr, VoiceLang::En] {
            assert_eq!(VoiceLang::parse(l.tag()), l);
        }
    }

    #[test]
    fn tokenizeSplitsHyphensOnlyInEnglish() {
        let words: Vec<String> = ["Twenty-Five", "[unk]", "sexta-feira"].iter().map(|s| s.to_string()).collect();
        assert_eq!(tokenize(&words, VoiceLang::En), vec!["twenty", "five", "[unk]", "sexta", "feira"]);
        assert_eq!(tokenize(&words, VoiceLang::PtBr), vec!["twenty-five", "[unk]", "sexta-feira"]);
    }

    #[test]
    fn vocabulariesDiffer() {
        let pt = grammarVocabulary(VoiceLang::PtBr);
        let en = grammarVocabulary(VoiceLang::En);
        assert!(pt.contains(&"segundos") && !pt.contains(&"seconds"));
        assert!(en.contains(&"seconds") && !en.contains(&"segundos"));
        for w in &en {
            assert_eq!(normalizeWord(w), *w, "{w}");
        }
    }
}
