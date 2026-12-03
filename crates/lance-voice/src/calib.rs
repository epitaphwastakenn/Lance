use crate::detect::{Word, commandGrammar, phraseParts, resultWords, vocabPhrase};
use crate::parse::{VoiceLang, normalizeWord};
use crate::vosk::{Model, Recognizer};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

const substitutions: &[(&str, &str)] = &[
    ("v", "b"), ("b", "v"), ("w", "v"), ("w", "u"), ("y", "i"), ("k", "c"), ("k", "qu"), ("ph", "f"), ("th", "t"), ("sh", "x"),
    ("sh", "ch"), ("ch", "x"), ("x", "ch"), ("j", "g"), ("g", "j"), ("z", "s"), ("s", "z"), ("ss", "s"), ("s", "ss"), ("i", "e"),
    ("e", "i"), ("o", "u"), ("u", "o"), ("rr", "r"), ("r", "rr"), ("ll", "l"), ("nn", "n"), ("tt", "t"), ("ck", "c"), ("q", "c"),
    ("c", "k"), ("ce", "se"), ("ci", "si"), ("ge", "je"), ("gi", "ji"), ("ar", "a"), ("er", "e"), ("ir", "i"), ("or", "o"), ("h", ""),
    ("ei", "e"), ("ai", "a"), ("ou", "o"), ("an", "am"), ("en", "em"), ("on", "om"), ("l", "u"), ("m", "n"), ("n", "m"), ("d", "t"),
    ("t", "d"), ("p", "b"), ("f", "v"), ("x", "cs"), ("x", "s"), ("x", "z"), ("x", "quis"), ("ay", "ei"), ("ai", "ei"), ("ey", "ei"),
    ("oo", "u"), ("ee", "i"), ("y", "e"), ("w", "o"), ("c", "s"), ("s", "c"), ("qu", "k"), ("g", "gu"), ("gu", "g")
];

const maxDepth: usize = 3;
const maxCandidates: usize = 60000;

fn variantsOf(w: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (from, to) in substitutions {
        let mut start = 0;
        while let Some(i) = w[start..].find(from) {
            let at = start + i;
            let mut s = String::with_capacity(w.len() + 2);
            s.push_str(&w[..at]);
            s.push_str(to);
            s.push_str(&w[at + from.len()..]);
            if !s.is_empty() {
                out.push(s);
            }
            start = at + from.len();
            if start >= w.len() {
                break;
            }
        }
    }
    if let Some(stripped) = w.strip_suffix('s') {
        if !stripped.is_empty() {
            out.push(stripped.to_string());
        }
    } else {
        out.push(format!("{w}s"));
    }
    if let Some(stem) = w.strip_suffix("is") {
        out.push(format!("{stem}es"));
        out.push(format!("{stem}as"));
        out.push(format!("{stem}e"));
    }
    if w.ends_with(|c: char| !"aeiou".contains(c)) {
        out.push(format!("{w}e"));
        out.push(format!("{w}i"));
        out.push(format!("{w}o"));
    }
    out
}

fn accentForms(w: &str) -> Vec<String> {
    let mut out = vec![w.to_string()];
    let chars: Vec<char> = w.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        let options: &[char] = match c {
            'a' => &['á', 'â', 'ã'],
            'e' => &['é', 'ê'],
            'i' => &['í'],
            'o' => &['ó', 'ô', 'õ'],
            'u' => &['ú'],
            'c' => &['ç'],
            _ => &[]
        };
        for o in options {
            let mut v = chars.clone();
            v[i] = *o;
            out.push(v.into_iter().collect());
        }
    }
    out
}

pub(crate) fn respellings(word: &str) -> Vec<(String, usize)> {
    let base = normalizeWord(word);
    if base.is_empty() || phraseParts(word).len() != 1 {
        return Vec::new();
    }
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<(String, usize)> = vec![(base.clone(), 0)];
    seen.insert(base.clone());
    let mut frontier = vec![base];
    for depth in 1..=maxDepth {
        let mut next = Vec::new();
        for w in &frontier {
            for v in variantsOf(w) {
                if v.len() >= 2 && seen.insert(v.clone()) {
                    out.push((v.clone(), depth));
                    next.push(v);
                    if out.len() >= maxCandidates {
                        return out;
                    }
                }
            }
        }
        frontier = next;
    }
    out
}

fn candidatePhrases(model: &Model, parts: &[&str]) -> Vec<String> {
    let options: Vec<Vec<String>> = parts.iter().map(|p| candidateWords(model, p).into_iter().take(2).collect()).collect();
    if options.iter().any(|o| o.is_empty()) {
        return Vec::new();
    }
    let best: Vec<String> = options.iter().map(|o| o[0].clone()).collect();
    let mut out = vec![best.join(" ")];
    for (i, o) in options.iter().enumerate() {
        if let Some(second) = o.get(1).filter(|_| vocabPhrase(model, parts[i]).is_none()) {
            let mut alt = best.clone();
            alt[i] = second.clone();
            out.push(alt.join(" "));
        }
    }
    out
}

pub(crate) fn candidateWords(model: &Model, word: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let trimmed = word.trim().to_lowercase();
    let parts = phraseParts(&trimmed);
    if parts.len() > 1 {
        return candidatePhrases(model, &parts);
    }
    if let Some(v) = vocabPhrase(model, &trimmed) {
        found.push(v);
    }
    for (w, _) in respellings(&trimmed) {
        for f in accentForms(&w) {
            if model.findWord(&f) && !found.contains(&f) {
                found.push(f);
            }
        }
    }
    found
}

pub(crate) struct SampleHeard {
    pub freeTexts: Vec<String>,
    pub audio: Vec<i16>
}

pub(crate) fn freeAlternatives(json: &str) -> Vec<String> {
    let Ok(v) = serde_json::from_str::<Value>(json) else { return Vec::new() };
    if let Some(alts) = v.get("alternatives").and_then(|a| a.as_array()) {
        return alts.iter().filter_map(|a| a.get("text").and_then(|t| t.as_str())).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    }
    v.get("text").and_then(|t| t.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).into_iter().collect()
}

const maxCalibrationCandidates: usize = 12;

fn phraseTokens(phrase: &str) -> Vec<String> {
    phrase.split_whitespace().map(normalizeWord).filter(|w| !w.is_empty()).collect()
}

fn pushUnique(out: &mut Vec<String>, w: String) {
    let n = phraseTokens(&w);
    if !out.iter().any(|x| phraseTokens(x) == n) {
        out.push(w);
    }
}

pub(crate) fn calibrationCandidates(model: &Model, word: &str, samples: &[SampleHeard]) -> (Vec<String>, usize) {
    let mut out = Vec::new();
    for w in candidateWords(model, word) {
        if out.len() >= maxCalibrationCandidates / 2 {
            break;
        }
        pushUnique(&mut out, w);
    }
    let derived = out.len();
    let parts = phraseParts(word).len().max(1);
    let mut freeScore: HashMap<String, u32> = HashMap::new();
    for s in samples {
        for (i, t) in s.freeTexts.iter().enumerate() {
            let words: Vec<&str> = t.split_whitespace().collect();
            let chars: usize = words.iter().map(|w| w.chars().count()).sum();
            if words.len() == parts && chars >= 3 && words.iter().all(|w| model.findWord(w)) {
                *freeScore.entry(words.join(" ")).or_default() += if i == 0 { 2 } else { 1 };
            }
        }
    }
    let mut free: Vec<(String, u32)> = freeScore.into_iter().collect();
    free.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    for (w, _) in free {
        if out.len() >= maxCalibrationCandidates {
            break;
        }
        pushUnique(&mut out, w);
    }
    (out, derived)
}

#[derive(Debug, Clone)]
pub(crate) struct CandidateScore {
    pub word: String,
    pub derived: bool,
    pub wins: u32,
    pub hits: u32,
    pub meanConf: f32
}

fn phraseConf(words: &[Word], target: &[String]) -> Option<f32> {
    if target.is_empty() || words.len() < target.len() {
        return None;
    }
    let toks: Vec<String> = words.iter().map(|w| normalizeWord(&w.text)).collect();
    (0..=toks.len() - target.len()).filter(|&i| toks[i..i + target.len()] == target[..]).map(|i| words[i..i + target.len()].iter().map(|w| w.conf).fold(1.0f32, f32::min)).max_by(|a, b| a.total_cmp(b))
}

fn decode(rec: &mut Recognizer, audio: &[i16]) -> Vec<Word> {
    let mut words = Vec::new();
    for chunk in audio.chunks(8000) {
        if rec.accept(chunk) {
            resultWords(&rec.result(), &mut words);
        }
    }
    resultWords(&rec.finalResult(), &mut words);
    rec.reset();
    words
}

pub(crate) fn scoreCandidates(model: &Arc<Model>, candidates: &[String], derived: usize, samples: &[SampleHeard], minConf: f32, lang: VoiceLang) -> Vec<CandidateScore> {
    let mut scores: Vec<CandidateScore> = candidates.iter().enumerate().map(|(i, w)| CandidateScore { word: w.clone(), derived: i < derived, wins: 0, hits: 0, meanConf: 0.0 }).collect();
    let targets: Vec<Vec<String>> = candidates.iter().map(|c| phraseTokens(c)).collect();
    if let Ok(mut rec) = Recognizer::newGrammar(model, 16000.0, &commandGrammar(model, candidates, lang)) {
        for s in samples {
            let words = decode(&mut rec, &s.audio);
            let best = targets.iter().enumerate().filter_map(|(i, t)| phraseConf(&words, t).map(|c| (i, c))).max_by(|a, b| a.1.total_cmp(&b.1).then(targets[a.0].len().cmp(&targets[b.0].len())));
            if let Some((i, _)) = best {
                scores[i].wins += 1;
            }
        }
    }
    for sc in scores.iter_mut().filter(|s| s.wins > 0) {
        let Ok(mut rec) = Recognizer::newGrammar(model, 16000.0, &commandGrammar(model, std::slice::from_ref(&sc.word), lang)) else { continue };
        let target = phraseTokens(&sc.word);
        let mut sum = 0.0f32;
        for s in samples {
            let best = phraseConf(&decode(&mut rec, &s.audio), &target).unwrap_or(0.0);
            sum += best;
            if best >= minConf {
                sc.hits += 1;
            }
        }
        sc.meanConf = if samples.is_empty() { 0.0 } else { sum / samples.len() as f32 };
    }
    scores.sort_by(|a, b| b.wins.cmp(&a.wins).then(b.derived.cmp(&a.derived)).then(b.hits.cmp(&a.hits)).then(b.meanConf.partial_cmp(&a.meanConf).unwrap_or(std::cmp::Ordering::Equal)));
    scores
}

pub(crate) fn chooseAliases(scores: &[CandidateScore], samples: usize) -> Vec<String> {
    let n = samples as u32;
    let minWins = n.div_ceil(3).max(1);
    let minHits = n.div_ceil(2).max(1);
    scores.iter().filter(|s| s.wins >= minWins && s.hits >= minHits).take(3).map(|s| s.word.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respellsJarvis() {
        let r: Vec<String> = respellings("Jarvis").into_iter().map(|(w, _)| w).collect();
        assert!(r.contains(&"jarvis".to_string()));
        assert!(r.contains(&"jarbis".to_string()));
        assert!(r.contains(&"jarbes".to_string()));
        assert!(r.contains(&"jarbas".to_string()));
        assert!(r.len() < maxCandidates);
    }

    #[test]
    fn respellingsAreForSingleWords() {
        assert!(respellings("ei jarvis").is_empty());
        assert!(respellings("sexta-feira").is_empty());
        assert!(!respellings("feira").is_empty());
    }

    #[test]
    fn phrasesMatchAsTokenSequences() {
        let words = [Word::new("e", 0.7), Word::new("sexta", 0.9), Word::new("feira", 0.8), Word::new("clipe", 1.0)];
        assert_eq!(phraseConf(&words, &phraseTokens("sexta feira")), Some(0.8));
        assert_eq!(phraseConf(&words, &phraseTokens("Sexta Feira")), Some(0.8));
        assert_eq!(phraseConf(&words, &phraseTokens("feira sexta")), None);
        assert_eq!(phraseConf(&words, &phraseTokens("feira")), Some(0.8));
        let mut out = vec!["sexta feira".to_string()];
        pushUnique(&mut out, "Sexta Feira".into());
        pushUnique(&mut out, "sextafeira".into());
        assert_eq!(out, vec!["sexta feira".to_string(), "sextafeira".to_string()]);
    }

    #[test]
    fn parsesAlternatives() {
        let j = r#"{"alternatives":[{"confidence":200.0,"text":"jarbas"},{"confidence":190.0,"text":"já vez"}]}"#;
        assert_eq!(freeAlternatives(j), vec!["jarbas".to_string(), "já vez".to_string()]);
        assert_eq!(freeAlternatives(r#"{"text":"oi"}"#), vec!["oi".to_string()]);
    }
}

#[cfg(test)]
pub(crate) mod timingTests {
    use super::*;

    #[test]
    #[ignore]
    fn candidateTiming() {
        let root = std::path::PathBuf::from(std::env::var("LANCE_ROOT").unwrap());
        let model = Model::load(&root.join("third_party/vosk"), &root.join("third_party/vosk-model")).unwrap();
        for w in ["Jarvis", "Alexa", "Computador", "Sexta-feira", "Friday"] {
            let t = std::time::Instant::now();
            let n = respellings(w).len();
            let c = candidateWords(&model, w);
            println!("{w}: {n} respellings, {} in vocab {:?} in {:.0} ms", c.len(), c.iter().take(10).collect::<Vec<_>>(), t.elapsed().as_secs_f64() * 1000.0);
        }
    }

    pub(crate) fn aliasesIn(model: &Model, word: &str, lang: VoiceLang) -> Vec<String> {
        let mut config = lance_ipc::VoiceConfig::default();
        config.wakeWords.truncate(1);
        config.wakeWords[0].word = word.into();
        config.wakeWords[0].aliases.clear();
        config.wakeWords[0].aliasesEn.clear();
        crate::detect::resolveAliases(model, &config, lang)
    }

    fn aliasesFor(model: &Model, word: &str) -> Vec<String> {
        aliasesIn(model, word, VoiceLang::PtBr)
    }

    #[test]
    #[ignore]
    fn multiWordWakeWords() {
        let root = std::path::PathBuf::from(std::env::var("LANCE_ROOT").unwrap());
        let model = Model::load(&root.join("third_party/vosk"), &root.join("third_party/vosk-model")).unwrap();
        assert_eq!(aliasesFor(&model, "Sexta-feira"), vec!["sexta feira".to_string()]);
        assert_eq!(aliasesFor(&model, "sexta feira"), vec!["sexta feira".to_string()]);
        let ei = aliasesFor(&model, "Ei Jarvis");
        assert_eq!(ei.first().map(String::as_str), Some("ei jarbas"), "{ei:?}");
        assert!(ei.iter().all(|a| a.split_whitespace().count() == 2), "{ei:?}");
        let hey = aliasesFor(&model, "Hey Jarvis");
        println!("hey {hey:?}");
        assert!(!hey.is_empty() && hey.iter().all(|a| a.split_whitespace().count() == 2), "{hey:?}");
        assert_eq!(aliasesFor(&model, "Jarvis"), vec!["jarbas".to_string(), "javé".to_string()]);
        assert_eq!(candidateWords(&model, "Ei Jarvis").first().map(String::as_str), Some("ei jarbas"));
        let free = |t: &str| SampleHeard { freeTexts: vec![t.to_string()], audio: Vec::new() };
        let (cands, derived) = calibrationCandidates(&model, "Ei Jarvis", &[free("e árvores"), free("árvores"), free("e árvores")]);
        assert!(cands.contains(&"e árvores".to_string()) && !cands.contains(&"árvores".to_string()), "{cands:?}");
        assert!(cands[..derived].iter().all(|c| c.split_whitespace().count() == 2), "{cands:?}");
        let (cands, _) = calibrationCandidates(&model, "Sexta-feira", &[free("sexta feira"), free("feira")]);
        assert!(cands.contains(&"sexta feira".to_string()) && !cands.contains(&"feira".to_string()), "{cands:?}");
    }
}
