use super::{VoiceCommand, maxClipSeconds, unkToken};

pub(crate) const clipVerbs: &[&str] = &["clip", "save", "capture", "grab", "record"];
pub(crate) const startVerbs: &[&str] = &["start", "begin"];
pub(crate) const stopVerbs: &[&str] = &["stop", "end", "finish"];
pub(crate) const recordingNouns: &[&str] = &["recording", "record"];
pub(crate) const fillerWords: &[&str] = &["the", "last", "past", "previous", "that", "this", "it", "thats", "of", "for", "from", "ago", "back", "until", "to", "me", "please", "just", "now"];
pub(crate) const articles: &[&str] = &["a", "an"];
pub(crate) const unitWords: &[&str] = &["second", "seconds", "sec", "secs", "minute", "minutes", "min", "mins", "hour", "hours", "half", "and"];
pub(crate) const numberWords: &[&str] = &[
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen",
    "sixteen", "seventeen", "eighteen", "nineteen", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety", "hundred"
];

pub(crate) fn grammarVocabulary() -> Vec<&'static str> {
    let mut v = Vec::new();
    for list in [clipVerbs, fillerWords, startVerbs, stopVerbs, recordingNouns, articles, unitWords, numberWords] {
        for w in list {
            if !v.contains(w) {
                v.push(*w);
            }
        }
    }
    v
}

fn isIn(word: &str, list: &[&str]) -> bool {
    list.contains(&word)
}

fn isArticle(word: &str) -> bool {
    isIn(word, articles)
}

fn smallNumber(word: &str) -> Option<u32> {
    Some(match word {
        "one" => 1,
        "two" => 2,
        "three" => 3,
        "four" => 4,
        "five" => 5,
        "six" => 6,
        "seven" => 7,
        "eight" => 8,
        "nine" => 9,
        "ten" => 10,
        "eleven" => 11,
        "twelve" => 12,
        "thirteen" => 13,
        "fourteen" => 14,
        "fifteen" => 15,
        "sixteen" => 16,
        "seventeen" => 17,
        "eighteen" => 18,
        "nineteen" => 19,
        _ => return None
    })
}

fn tensNumber(word: &str) -> Option<u32> {
    Some(match word {
        "twenty" => 20,
        "thirty" => 30,
        "forty" | "fourty" => 40,
        "fifty" => 50,
        "sixty" => 60,
        "seventy" => 70,
        "eighty" => 80,
        "ninety" => 90,
        _ => return None
    })
}

fn unitOf(word: &str) -> Option<(u32, bool)> {
    Some(match word {
        "second" | "sec" => (1, false),
        "seconds" | "secs" => (1, true),
        "minute" | "min" => (60, false),
        "minutes" | "mins" => (60, true),
        "hour" => (3600, false),
        "hours" => (3600, true),
        _ => return None
    })
}

fn isUnit(word: Option<&String>) -> bool {
    word.is_some_and(|w| unitOf(w).is_some())
}

fn below100(t: &[String], pos: usize) -> Option<(u32, usize)> {
    let w = t.get(pos)?;
    if let Some(tens) = tensNumber(w) {
        if let Some(u) = t.get(pos + 1).and_then(|s| smallNumber(s)).filter(|u| *u <= 9) {
            return Some((tens + u, 2));
        }
        return Some((tens, 1));
    }
    smallNumber(w).map(|v| (v, 1))
}

fn hundreds(t: &[String], pos: usize) -> Option<(u32, usize)> {
    if t.get(pos)? != "hundred" {
        return None;
    }
    if t.get(pos + 1).is_some_and(|s| s == "and") && let Some((v, used)) = below100(t, pos + 2) {
        return Some((100 + v, 2 + used));
    }
    if let Some((v, used)) = below100(t, pos + 1) {
        return Some((100 + v, 1 + used));
    }
    Some((100, 1))
}

fn parseNumber(t: &[String], pos: usize) -> Option<(u32, usize)> {
    let w = t.get(pos)?;
    if w == "hundred" {
        return hundreds(t, pos);
    }
    if (w == "one" || isArticle(w)) && let Some((v, used)) = hundreds(t, pos + 1) {
        return Some((v, 1 + used));
    }
    if isArticle(w) {
        return isUnit(t.get(pos + 1)).then_some((1, 1));
    }
    below100(t, pos)
}

fn andAHalf(t: &[String], pos: usize) -> Option<usize> {
    if t.get(pos)? != "and" {
        return None;
    }
    match t.get(pos + 1).map(String::as_str) {
        Some("half") => Some(2),
        Some(a) if isArticle(a) && t.get(pos + 2).is_some_and(|s| s == "half") => Some(3),
        _ => None
    }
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
        if parts > 0 {
            if let Some(used) = andAHalf(t, pos) {
                if lastUnit == u32::MAX || lastUnit <= 1 {
                    return None;
                }
                total += (lastUnit / 2) as u64;
                pos += used;
                closed = true;
                continue;
            }
            if t[pos] == "and" {
                pos += 1;
                if pos >= t.len() {
                    return None;
                }
            }
        }
        let w = &t[pos];
        let halfAt = if w == "half" { Some(pos) } else if isArticle(w) && t.get(pos + 1).is_some_and(|s| s == "half") { Some(pos + 1) } else { None };
        if let Some(h) = halfAt {
            let mut j = h + 1;
            if t.get(j).is_some_and(|s| isArticle(s)) {
                j += 1;
            }
            let (unit, _) = unitOf(t.get(j)?)?;
            if unit >= lastUnit || unit < 60 {
                return None;
            }
            total += (unit / 2) as u64;
            lastUnit = unit;
            pos = j + 1;
            parts += 1;
            continue;
        }
        if let Some((n, used)) = parseNumber(t, pos) {
            pos += used;
            if let Some(half) = andAHalf(t, pos) {
                let (unit, _) = unitOf(t.get(pos + half)?)?;
                if unit >= lastUnit || unit < 60 {
                    return None;
                }
                total += n as u64 * unit as u64 + (unit / 2) as u64;
                lastUnit = unit;
                pos += half + 1;
                closed = true;
            } else if let Some((unit, _)) = t.get(pos).and_then(|s| unitOf(s)) {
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

fn startsQuantity(word: Option<&String>) -> bool {
    word.is_some_and(|w| w == "half" || w == "hundred" || unitOf(w).is_some() || smallNumber(w).is_some() || tensNumber(w).is_some())
}

const verblessMinSeconds: u32 = 5;
const leadingFillers: &[&str] = &["last", "past", "previous"];

pub(crate) fn parseBody(tokens: &[String]) -> Option<VoiceCommand> {
    if tokens.iter().any(|w| w == unkToken) {
        return None;
    }
    if let Some(q) = tokens.iter().position(|w| startsQuantity(Some(w)) || isArticle(w)) && tokens[q..].iter().any(|w| isIn(w, leadingFillers)) {
        return None;
    }
    let core: Vec<String> = tokens.iter().filter(|w| !isIn(w, fillerWords)).enumerate().map(|(i, w)| if i > 0 && w == "end" { "and".to_string() } else { w.clone() }).collect();
    let first = core.first()?;
    if isIn(first, startVerbs) || isIn(first, stopVerbs) {
        let rest: Vec<&String> = core[1..].iter().filter(|w| !isArticle(w) && *w != "the").collect();
        if rest.len() == 1 && isIn(rest[0], recordingNouns) {
            return Some(if isIn(first, startVerbs) { VoiceCommand::StartRecording } else { VoiceCommand::StopRecording });
        }
        return None;
    }
    let isClip = isIn(first, clipVerbs);
    let mut rest = if isClip { &core[1..] } else { &core[..] };
    while rest.first().is_some_and(|w| isArticle(w)) && !startsQuantity(rest.get(1)) {
        rest = &rest[1..];
    }
    if rest.is_empty() {
        return isClip.then_some(VoiceCommand::ClipDefault);
    }
    let seconds = parseDuration(rest)?;
    if !isClip && (seconds < verblessMinSeconds || rest.len() == 1 && !tokens.iter().any(|w| isIn(w, leadingFillers))) {
        return None;
    }
    Some(VoiceCommand::Clip { seconds })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::{VoiceLang, parseCommandIn};

    fn p(s: &str) -> Option<VoiceCommand> {
        let words: Vec<String> = s.split_whitespace().map(String::from).collect();
        parseCommandIn(VoiceLang::En, &words, &["jarvis".to_string()])
    }

    fn clip(seconds: u32) -> Option<VoiceCommand> {
        Some(VoiceCommand::Clip { seconds })
    }

    const units: [&str; 10] = ["", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"];
    const teens: [&str; 10] = ["ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"];
    const tens: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];

    fn below(m: u32, joiner: &str) -> String {
        if m < 10 {
            units[m as usize].to_string()
        } else if m < 20 {
            teens[(m - 10) as usize].to_string()
        } else if m.is_multiple_of(10) {
            tens[(m / 10) as usize].to_string()
        } else {
            format!("{}{joiner}{}", tens[(m / 10) as usize], units[(m % 10) as usize])
        }
    }

    fn spellings(n: u32) -> Vec<String> {
        if n < 100 {
            let mut v = vec![below(n, " ")];
            if n > 20 && !n.is_multiple_of(10) {
                v.push(below(n, "-"));
            }
            return v;
        }
        if n == 100 {
            return vec!["one hundred".into(), "a hundred".into(), "hundred".into()];
        }
        let r = n - 100;
        vec![format!("one hundred and {}", below(r, " ")), format!("a hundred {}", below(r, "-")), format!("one hundred {}", below(r, " "))]
    }

    #[test]
    fn bareVerbs() {
        for v in ["clip", "save", "capture", "grab", "record"] {
            assert_eq!(p(&format!("jarvis {v}")), Some(VoiceCommand::ClipDefault), "{v}");
        }
        assert_eq!(p("jarvis clip that"), Some(VoiceCommand::ClipDefault));
        assert_eq!(p("jarvis clip it"), Some(VoiceCommand::ClipDefault));
        assert_eq!(p("jarvis save this"), Some(VoiceCommand::ClipDefault));
        assert_eq!(p("jarvis clip that please"), Some(VoiceCommand::ClipDefault));
        assert_eq!(p("jarvis record that"), Some(VoiceCommand::ClipDefault));
        assert_eq!(p("jarvis clip that now"), Some(VoiceCommand::ClipDefault));
        assert_eq!(p("jarvis clip that's"), Some(VoiceCommand::ClipDefault));
    }

    #[test]
    fn wakeRequired() {
        assert_eq!(p("clip thirty seconds"), None);
        assert_eq!(p("the jarvis clip"), None);
        assert_eq!(p("jarvis"), None);
        assert_eq!(p("jarvis that"), None);
        assert_eq!(p(""), None);
        assert_eq!(p("[unk] [unk]"), None);
        assert_eq!(p("twenty [unk] ten one"), None);
    }

    #[test]
    fn unkHandling() {
        assert_eq!(p("[unk] jarvis clip"), Some(VoiceCommand::ClipDefault));
        assert_eq!(p("jarvis clip thirty seconds [unk]"), clip(30));
        assert_eq!(p("jarvis clip [unk] thirty seconds"), None);
        assert_eq!(p("jarvis jarvis clip"), Some(VoiceCommand::ClipDefault));
    }

    #[test]
    fn noAliasesMeansNoWakeCheck() {
        let words: Vec<String> = "clip two minutes".split_whitespace().map(String::from).collect();
        assert_eq!(parseCommandIn(VoiceLang::En, &words, &[]), clip(120));
    }

    #[test]
    fn lastN() {
        assert_eq!(p("jarvis clip the last five minutes"), clip(300));
        assert_eq!(p("jarvis the last two minutes"), clip(120));
        assert_eq!(p("jarvis clip the last two minutes"), clip(120));
        assert_eq!(p("jarvis clip the last minute"), clip(60));
        assert_eq!(p("jarvis save the last minute"), clip(60));
        assert_eq!(p("jarvis clip the last hour"), clip(3600));
        assert_eq!(p("jarvis clip the last minutes"), None);
        assert_eq!(p("jarvis clip two minutes ago"), clip(120));
        assert_eq!(p("jarvis save the past thirty seconds"), clip(30));
        assert_eq!(p("jarvis clip the last thirty seconds"), clip(30));
        assert_eq!(p("jarvis grab the previous ten seconds"), clip(10));
        assert_eq!(p("jarvis capture the last two hours"), clip(3600));
        assert_eq!(p("jarvis clip from two minutes ago"), clip(120));
        assert_eq!(p("jarvis clip that from two minutes back"), clip(120));
        assert_eq!(p("jarvis clip back to three minutes ago"), clip(180));
    }

    #[test]
    fn plainDurations() {
        assert_eq!(p("jarvis thirty seconds"), clip(30));
        assert_eq!(p("jarvis clip thirty seconds"), clip(30));
        assert_eq!(p("jarvis clip one minute"), clip(60));
        assert_eq!(p("jarvis clip a minute"), clip(60));
        assert_eq!(p("jarvis clip an hour"), clip(3600));
        assert_eq!(p("jarvis clip one hour"), clip(3600));
        assert_eq!(p("jarvis clip forty five seconds"), clip(45));
        assert_eq!(p("jarvis clip forty-five seconds"), clip(45));
        assert_eq!(p("jarvis clip ninety seconds"), clip(90));
        assert_eq!(p("jarvis clip a hundred seconds"), clip(100));
        assert_eq!(p("jarvis clip one hundred and twenty seconds"), clip(120));
        assert_eq!(p("jarvis clip a hundred twenty seconds"), clip(120));
        assert_eq!(p("jarvis clip hundred five seconds"), clip(105));
        assert_eq!(p("jarvis clip twenty five minutes"), clip(1500));
        assert_eq!(p("jarvis clip two hours"), clip(3600));
        assert_eq!(p("jarvis clip one hundred and twenty minutes"), clip(3600));
        assert_eq!(p("jarvis clip thirty secs"), clip(30));
        assert_eq!(p("jarvis clip five mins"), clip(300));
        assert_eq!(p("jarvis clip a min"), clip(60));
    }

    #[test]
    fn numbersExhaustive() {
        for n in 1..=199u32 {
            for s in spellings(n) {
                assert_eq!(p(&format!("jarvis clip {s} seconds")), clip(n), "{n} {s}");
                assert_eq!(p(&format!("jarvis {s} minutes")), clip((n * 60).min(3600)), "{n} {s}");
            }
        }
        assert_eq!(p("jarvis clip two hundred seconds"), None);
    }

    #[test]
    fn halves() {
        assert_eq!(p("jarvis a minute and a half"), clip(90));
        assert_eq!(p("jarvis clip a minute and a half"), clip(90));
        assert_eq!(p("jarvis clip one minute and a half"), clip(90));
        assert_eq!(p("jarvis clip one and a half minutes"), clip(90));
        assert_eq!(p("jarvis clip two minutes and a half"), clip(150));
        assert_eq!(p("jarvis clip half a minute"), clip(30));
        assert_eq!(p("jarvis clip half an hour"), clip(1800));
        assert_eq!(p("jarvis clip a half minute"), clip(30));
        assert_eq!(p("jarvis clip a half hour"), clip(1800));
        assert_eq!(p("jarvis clip an hour and a half"), clip(3600));
        assert_eq!(p("jarvis clip two and a half hours"), clip(3600));
        assert_eq!(p("jarvis clip two minutes and half"), clip(150));
        assert_eq!(p("jarvis clip half"), None);
        assert_eq!(p("jarvis clip half a second"), None);
        assert_eq!(p("jarvis clip ten seconds and a half"), None);
        assert_eq!(p("jarvis clip a minute and a half and ten seconds"), None);
        assert_eq!(p("jarvis clip one and a half seconds"), None);
        assert_eq!(p("jarvis clip one and a half"), None);
    }

    #[test]
    fn combos() {
        assert_eq!(p("jarvis clip two minutes and thirty seconds"), clip(150));
        assert_eq!(p("jarvis clip two minutes thirty seconds"), clip(150));
        assert_eq!(p("jarvis clip two minutes thirty"), clip(150));
        assert_eq!(p("jarvis clip two minutes and thirty"), clip(150));
        assert_eq!(p("jarvis clip one minute and fifteen seconds"), clip(75));
        assert_eq!(p("jarvis clip a minute and thirty five seconds"), clip(95));
        assert_eq!(p("jarvis clip half an hour and ten minutes"), clip(2400));
        assert_eq!(p("jarvis clip half a minute and ten seconds"), clip(40));
        assert_eq!(p("jarvis clip thirty seconds and two minutes"), None);
        assert_eq!(p("jarvis clip two minutes and two minutes"), None);
        assert_eq!(p("jarvis clip an hour and ten minutes"), clip(3600));
        assert_eq!(p("jarvis clip two minutes and"), None);
    }

    #[test]
    fn recording() {
        for s in ["jarvis start recording", "jarvis start a recording", "jarvis start the recording", "jarvis begin recording", "jarvis start to record", "jarvis start recording please"] {
            assert_eq!(p(s), Some(VoiceCommand::StartRecording), "{s}");
        }
        for s in ["jarvis stop recording", "jarvis stop the recording", "jarvis end recording", "jarvis finish recording please", "jarvis stop the record"] {
            assert_eq!(p(s), Some(VoiceCommand::StopRecording), "{s}");
        }
        assert_eq!(p("jarvis stop"), None);
        assert_eq!(p("jarvis start"), None);
        assert_eq!(p("jarvis start recording thirty seconds"), None);
        assert_eq!(p("jarvis recording"), None);
        assert_eq!(p("jarvis stop recording recording"), None);
    }

    #[test]
    fn rejectsGarbage() {
        assert_eq!(p("jarvis clip thirty"), None);
        assert_eq!(p("jarvis thirty"), None);
        assert_eq!(p("jarvis clip seconds"), None);
        assert_eq!(p("jarvis clip and"), None);
        assert_eq!(p("jarvis clip thirty seconds and"), None);
        assert_eq!(p("jarvis clip clip"), None);
        assert_eq!(p("jarvis seconds minutes"), None);
        assert_eq!(p("jarvis a the of"), None);
        assert_eq!(p("jarvis twenty ten"), None);
        assert_eq!(p("jarvis clip twenty ten seconds"), None);
        assert_eq!(p("jarvis clip five twenty seconds"), None);
        assert_eq!(p("jarvis clip a"), Some(VoiceCommand::ClipDefault));
        assert_eq!(p("jarvis a"), None);
        assert_eq!(p("jarvis clip a the"), Some(VoiceCommand::ClipDefault));
        assert_eq!(p("jarvis clip half and"), None);
    }

    #[test]
    fn multiWordAlias() {
        let words: Vec<String> = "hey jarvis clip".split_whitespace().map(String::from).collect();
        assert_eq!(parseCommandIn(VoiceLang::En, &words, &["hey jarvis".into(), "jarvis".into()]), Some(VoiceCommand::ClipDefault));
        let words: Vec<String> = "hey clip".split_whitespace().map(String::from).collect();
        assert_eq!(parseCommandIn(VoiceLang::En, &words, &["hey jarvis".into()]), None);
    }

    #[test]
    fn interjectionsAreNotCommands() {
        for s in ["jarvis one second", "jarvis just a second", "jarvis a second", "jarvis one sec", "jarvis hour", "jarvis minute", "jarvis ten seconds last", "jarvis clip ten seconds last", "jarvis two minutes past"] {
            assert_eq!(p(s), None, "{s}");
        }
        assert_eq!(p("jarvis the last hour"), clip(3600));
        assert_eq!(p("jarvis the last minute"), clip(60));
        assert_eq!(p("jarvis ten seconds"), clip(10));
        assert_eq!(p("jarvis clip one second"), clip(1));
        assert_eq!(p("jarvis clip a minute end a half"), clip(90));
        assert_eq!(p("jarvis end recording"), Some(VoiceCommand::StopRecording));
    }

    #[test]
    fn normalization() {
        assert_eq!(p("JARVIS, Clip Thirty Seconds."), clip(30));
        assert_eq!(p("Jarvis, clip Twenty-Five seconds!"), clip(25));
    }

    #[test]
    fn languagesDoNotMix() {
        let words: Vec<String> = "jarvis clipe trinta segundos".split_whitespace().map(String::from).collect();
        assert_eq!(parseCommandIn(VoiceLang::En, &words, &["jarvis".into()]), None);
        let words: Vec<String> = "jarbas clip thirty seconds".split_whitespace().map(String::from).collect();
        assert_eq!(parseCommandIn(VoiceLang::PtBr, &words, &["jarbas".into()]), None);
    }
}
