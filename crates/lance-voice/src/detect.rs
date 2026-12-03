use crate::parse::{VoiceCommand, VoiceLang, aliasTokens, grammarVocabulary, matchAlias, normalizeWord, parseCommandIn, splitWake, stripAccents, unkToken};
use crate::vosk::{Model, Recognizer};
use anyhow::Result;
use lance_ipc::{VoiceConfig, VoiceHeard};
use serde_json::Value;
use std::collections::{HashSet, VecDeque};
use std::sync::Arc;
use webrtc_vad::{SampleRate, Vad, VadMode};

pub(crate) const frameLen: usize = 320;
const prerollFrames: usize = 15;
const onsetWindow: u32 = 5;
const onsetVoiced: u32 = 3;
pub(crate) const endSilenceFrames: u32 = 30;
pub(crate) const maxUtteranceFrames: u32 = 300;
const minVoicedFrames: u32 = 8;
const abortCheckEvery: u32 = 15;
const armWindowFrames: u64 = 125;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SegEvent { Idle, Start, Speech, End { valid: bool } }

pub(crate) struct Segmenter {
    vad: Vad,
    preroll: VecDeque<i16>,
    history: u32,
    inSpeech: bool,
    silenceRun: u32,
    frames: u32,
    voiced: u32,
    onset: u32,
    clock: u64
}

impl Segmenter {
    pub fn new() -> Segmenter {
        Segmenter {
            vad: Vad::new_with_rate_and_mode(SampleRate::Rate16kHz, VadMode::VeryAggressive),
            preroll: VecDeque::with_capacity(prerollFrames * frameLen + frameLen),
            history: 0,
            inSpeech: false,
            silenceRun: 0,
            frames: 0,
            voiced: 0,
            onset: 0,
            clock: 0
        }
    }

    pub fn reset(&mut self) {
        self.preroll.clear();
        self.history = 0;
        self.inSpeech = false;
        self.silenceRun = 0;
        self.frames = 0;
        self.voiced = 0;
        self.onset = 0;
    }

    pub fn clock(&self) -> u64 {
        self.clock
    }

    pub fn onsetFrame(&self) -> u32 {
        self.onset
    }

    pub fn inSpeech(&self) -> bool {
        self.inSpeech
    }

    pub fn preroll(&self) -> (&[i16], &[i16]) {
        self.preroll.as_slices()
    }

    pub fn push(&mut self, frame: &[i16]) -> SegEvent {
        let isVoice = self.vad.is_voice_segment(frame).unwrap_or(false);
        self.clock += 1;
        if !self.inSpeech {
            if self.preroll.len() >= prerollFrames * frameLen {
                self.preroll.drain(..frameLen);
            }
            self.preroll.extend(frame.iter().copied());
            self.history = ((self.history << 1) | isVoice as u32) & ((1 << onsetWindow) - 1);
            if self.history.count_ones() >= onsetVoiced {
                self.inSpeech = true;
                self.frames = (self.preroll.len() / frameLen) as u32;
                self.voiced = self.history.count_ones();
                self.onset = (self.frames + self.history.leading_zeros()).saturating_sub(32);
                self.silenceRun = 0;
                return SegEvent::Start;
            }
            return SegEvent::Idle;
        }
        self.frames += 1;
        if isVoice {
            self.voiced += 1;
            self.silenceRun = 0;
        } else {
            self.silenceRun += 1;
        }
        if self.silenceRun >= endSilenceFrames || self.frames >= maxUtteranceFrames {
            let valid = self.voiced >= minVoicedFrames;
            self.reset();
            return SegEvent::End { valid };
        }
        SegEvent::Speech
    }
}

fn vocabForm(model: &Model, word: &str) -> Option<String> {
    let lower = word.trim().to_lowercase();
    if lower.is_empty() {
        return None;
    }
    if model.findWord(&lower) {
        return Some(lower);
    }
    let plain = stripAccents(&lower);
    if plain != lower && model.findWord(&plain) {
        return Some(plain);
    }
    None
}

pub(crate) fn phraseParts(phrase: &str) -> Vec<&str> {
    phrase.split(|c: char| c.is_whitespace() || c == '-').filter(|w| !w.is_empty()).collect()
}

pub(crate) fn vocabPhrase(model: &Model, phrase: &str) -> Option<String> {
    let parts: Vec<String> = phraseParts(phrase).into_iter().map(|w| vocabForm(model, w)).collect::<Option<Vec<_>>>()?;
    if parts.is_empty() { None } else { Some(parts.join(" ")) }
}

pub(crate) fn resolveAliases(model: &Model, config: &VoiceConfig, lang: VoiceLang) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for ww in &config.wakeWords {
        let mut list: Vec<String> = ww.aliasesFor(lang.tag()).iter().filter(|a| !a.trim().is_empty()).cloned().collect();
        if list.is_empty() {
            list.push(ww.word.clone());
        }
        let mut kept = 0;
        for a in &list {
            match vocabPhrase(model, a) {
                Some(v) => {
                    kept += 1;
                    if !out.contains(&v) {
                        out.push(v);
                    }
                }
                None => log::warn!("voice: wake word '{a}' is not in the {} model vocabulary, ignored", lang.tag())
            }
        }
        if kept == 0 && !ww.word.trim().is_empty() {
            let auto: Vec<String> = crate::calib::candidateWords(model, &ww.word).into_iter().take(2).collect();
            log::warn!("voice: no usable alias for '{}' in {}, using automatic respellings {:?}", ww.word, lang.tag(), auto);
            for v in auto {
                if !out.contains(&v) {
                    out.push(v);
                }
            }
        }
    }
    out
}

pub(crate) fn grammarWords(model: &Model, aliases: &[String], lang: VoiceLang) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    for a in aliases {
        for w in a.split_whitespace() {
            if !words.iter().any(|x| x == w) {
                words.push(w.to_string());
            }
        }
    }
    for w in grammarVocabulary(lang) {
        match vocabForm(model, w) {
            Some(v) => {
                if !words.contains(&v) {
                    words.push(v);
                }
            }
            None => log::info!("voice: command word '{w}' is not in the {} model vocabulary, removed from the grammar", lang.tag())
        }
    }
    words
}

fn grammarJson(mut words: Vec<String>) -> String {
    words.push(unkToken.to_string());
    serde_json::to_string(&words).unwrap_or_else(|_| "[\"[unk]\"]".into())
}

pub(crate) fn commandGrammar(model: &Model, aliases: &[String], lang: VoiceLang) -> String {
    grammarJson(grammarWords(model, aliases, lang))
}

const reasonTexts: &[(&str, &str)] = &[
    ("voice.reason.nothing", "nothing recognized"),
    ("voice.reason.unrecognized", "speech not recognized"),
    ("voice.reason.noWake", "no wake word"),
    ("voice.reason.lowWake", "low confidence in the wake word ({0} < {1})"),
    ("voice.reason.unknownCommand", "command not recognized"),
    ("voice.reason.midSentence", "wake word in the middle of a sentence"),
    ("voice.reason.soundAlike", "word that sounds like the wake word ({0})"),
    ("voice.reason.notCommand", "sentence doesn't look like a command ({0})"),
    ("voice.reason.beyondCommand", "speech beyond the command ({0})"),
    ("voice.reason.armed", "wake word heard, waiting for the command"),
    ("voice.reason.testMode", "test mode"),
    ("voice.reason.cooldown", "waiting for the interval between commands")
];

pub fn reasonText(code: &str, args: &[String]) -> String {
    let template = reasonTexts.iter().find(|(c, _)| *c == code).map(|(_, t)| *t).unwrap_or(code);
    let mut out = template.to_string();
    for (i, a) in args.iter().enumerate() {
        out = out.replace(&format!("{{{i}}}"), a);
    }
    out
}

pub fn setReason(heard: &mut VoiceHeard, code: &str, args: Vec<String>) {
    heard.reason = Some(reasonText(code, &args));
    heard.reasonCode = Some(code.to_string());
    heard.reasonArgs = args;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Reason {
    pub code: &'static str,
    pub args: Vec<String>
}

impl Reason {
    pub fn new(code: &'static str) -> Reason {
        Reason { code, args: Vec::new() }
    }

    pub fn with(code: &'static str, arg: impl ToString) -> Reason {
        Reason { code, args: vec![arg.to_string()] }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Word {
    pub text: String,
    pub conf: f32,
    pub start: f64,
    pub end: f64
}

impl Word {
    pub fn new(text: &str, conf: f32) -> Word {
        Word { text: text.to_string(), conf, start: 0.0, end: 0.0 }
    }

    pub fn timed(text: &str, conf: f32, start: f64, end: f64) -> Word {
        Word { text: text.to_string(), conf, start, end }
    }

    fn isUnk(&self) -> bool {
        self.text == unkToken
    }
}

pub(crate) fn resultWords(json: &str, out: &mut Vec<Word>) {
    let Ok(v) = serde_json::from_str::<Value>(json) else { return };
    if let Some(list) = v.get("result").and_then(|r| r.as_array()) {
        for w in list {
            let num = |k: &str| w.get(k).and_then(|x| x.as_f64()).unwrap_or(0.0);
            let word = w.get("word").and_then(|x| x.as_str()).unwrap_or_default();
            if !word.is_empty() {
                out.push(Word::timed(word, num("conf") as f32, num("start"), num("end")));
            }
        }
    } else if let Some(text) = v.get("text").and_then(|t| t.as_str()) {
        for w in text.split_whitespace() {
            out.push(Word::new(w, 1.0));
        }
    }
}

pub(crate) fn partialText(json: &str) -> String {
    serde_json::from_str::<Value>(json).ok().and_then(|v| v.get("partial").and_then(|p| p.as_str()).map(String::from)).unwrap_or_default()
}

pub(crate) struct Outcome {
    pub heard: VoiceHeard,
    pub command: Option<VoiceCommand>,
    pub wake: bool,
    pub wakeSpan: Option<(f64, f64)>
}

impl Outcome {
    fn reject(&mut self, reason: Reason) {
        self.command = None;
        self.heard.accepted = false;
        setReason(&mut self.heard, reason.code, reason.args);
    }
}

pub(crate) fn evaluate(words: &[Word], aliases: &[String], sensitivity: f32, lang: VoiceLang) -> Outcome {
    let text = words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
    let tokens: Vec<String> = words.iter().map(|w| normalizeWord(&w.text)).collect();
    let real: Vec<f32> = words.iter().filter(|w| !w.isUnk()).map(|w| w.conf).collect();
    let mean = if real.is_empty() { 0.0 } else { real.iter().sum::<f32>() / real.len() as f32 };
    let mut heard = VoiceHeard { text, confidence: mean, ..Default::default() };
    let raw: Vec<String> = words.iter().map(|w| w.text.clone()).collect();
    if real.is_empty() {
        setReason(&mut heard, if words.is_empty() { "voice.reason.nothing" } else { "voice.reason.unrecognized" }, Vec::new());
        return Outcome { heard, command: None, wake: false, wakeSpan: None };
    }
    let aliasToks = aliasTokens(aliases);
    let Some((start, len)) = splitWake(&tokens, &aliasToks) else {
        setReason(&mut heard, "voice.reason.noWake", Vec::new());
        if let Some(cmd) = parseCommandIn(lang, &raw, &[]) {
            heard.command = Some(cmd.label());
        }
        return Outcome { heard, command: None, wake: false, wakeSpan: None };
    };
    let wakeSpan = Some((words[start].start, words[start + len - 1].end));
    let wakeConf = words[start..start + len].iter().map(|w| w.conf).fold(1.0f32, f32::min);
    heard.confidence = wakeConf;
    let cmd = parseCommandIn(lang, &raw, aliases);
    heard.command = cmd.map(|c| c.label());
    if wakeConf < sensitivity {
        setReason(&mut heard, "voice.reason.lowWake", vec![format!("{wakeConf:.2}"), format!("{sensitivity:.2}")]);
        return Outcome { heard, command: None, wake: true, wakeSpan };
    }
    let Some(cmd) = cmd else {
        setReason(&mut heard, "voice.reason.unknownCommand", Vec::new());
        return Outcome { heard, command: None, wake: true, wakeSpan };
    };
    heard.accepted = true;
    Outcome { heard, command: Some(cmd), wake: true, wakeSpan }
}

const lateWakeSec: f64 = 0.3;
const beforeSlackSec: f64 = 0.02;
const afterSlackSec: f64 = 0.1;
const beforeMinConf: f32 = 0.5;
const beforeMinChars: usize = 2;
const maxForeignWords: usize = 1;
const homophoneConf: f32 = 0.9;
const uncoveredConf: f32 = 0.9;
const extraCommandFormsPt: &[&str] = &["clipa", "clipar", "clipes", "clips", "salvar", "cortar", "pra", "agora", "tá", "mano", "rapaz", "cara", "velho", "véi", "galera", "irmão", "pô"];
const extraCommandFormsEn: &[&str] = &["clips", "clipping", "clipped", "saving", "saved", "now", "right", "real", "quick", "bro", "dude", "man", "guys", "yo", "okay", "ok", "hey", "please"];
const midSentenceReason: &str = "voice.reason.midSentence";

fn extraCommandForms(lang: VoiceLang) -> &'static [&'static str] {
    match lang {
        VoiceLang::PtBr => extraCommandFormsPt,
        VoiceLang::En => extraCommandFormsEn
    }
}

pub(crate) fn knownWords(aliases: &[String], lang: VoiceLang) -> HashSet<String> {
    let mut known: HashSet<String> = grammarVocabulary(lang).iter().chain(extraCommandForms(lang)).map(|w| normalizeWord(w)).collect();
    known.extend(aliasTokens(aliases).into_iter().flatten());
    known
}

fn soundsLikeAlias(word: &str, aliasToks: &[Vec<String>]) -> bool {
    let w = normalizeWord(word);
    let head: String = w.chars().take(3).collect();
    if head.chars().count() < 3 || aliasToks.iter().any(|a| a.contains(&w)) {
        return false;
    }
    aliasToks.iter().filter_map(|a| a.first()).any(|first| first.chars().take(3).collect::<String>() == head)
}

pub(crate) fn freeVeto(free: &[Word], grammar: &[(f64, f64)], wakeStart: f64, wakeEnd: f64, known: &HashSet<String>, aliasToks: &[Vec<String>]) -> Option<Reason> {
    let inWake = |w: &&Word| w.end > wakeStart + afterSlackSec && w.start < wakeEnd - afterSlackSec;
    if let Some(w) = free.iter().filter(inWake).find(|w| w.conf >= homophoneConf && soundsLikeAlias(&w.text, aliasToks)) {
        return Some(Reason::with("voice.reason.soundAlike", &w.text));
    }
    let before: usize = free.iter().filter(|w| !w.isUnk() && w.end <= wakeStart + beforeSlackSec && w.conf >= beforeMinConf).map(|w| w.text.chars().count()).sum();
    if before >= beforeMinChars {
        return Some(Reason::new(midSentenceReason));
    }
    let foreign: Vec<&str> = free.iter().filter(|w| !w.isUnk() && w.start >= wakeEnd - afterSlackSec && !known.contains(&normalizeWord(&w.text))).map(|w| w.text.as_str()).collect();
    if foreign.len() > maxForeignWords {
        return Some(Reason::with("voice.reason.notCommand", foreign.join(" ")));
    }
    let covered = |w: &Word| {
        let mid = (w.start + w.end) / 2.0;
        grammar.iter().any(|(a, b)| mid >= *a && mid <= *b)
    };
    let after = free.iter().filter(|w| !w.isUnk() && w.start >= wakeEnd - afterSlackSec);
    if let Some(w) = after.filter(|w| w.conf >= uncoveredConf && !known.contains(&normalizeWord(&w.text))).find(|w| !covered(w)) {
        return Some(Reason::with("voice.reason.beyondCommand", &w.text));
    }
    None
}

const sampleRate: f64 = 16000.0;
const maxAudioSamples: usize = (maxUtteranceFrames as usize + prerollFrames + 1) * frameLen;

pub(crate) struct Listener {
    model: Arc<Model>,
    rec: Recognizer,
    free: Option<Recognizer>,
    aliases: Vec<String>,
    aliasToks: Vec<Vec<String>>,
    known: HashSet<String>,
    sensitivity: f32,
    lang: VoiceLang,
    words: Vec<Word>,
    audio: Vec<i16>,
    fed: u32,
    recSamples: u64,
    freeSamples: u64,
    freeActive: bool,
    freeBase: f64,
    freeHeard: Vec<Word>,
    utterStart: f64,
    onset: f64,
    aborted: bool,
    startClock: u64,
    armed: Option<(Vec<Word>, u64)>,
    pub allowAbort: bool
}

impl Listener {
    pub fn new(model: &Arc<Model>, aliases: Vec<String>, sensitivity: f32, lang: VoiceLang) -> Result<Listener> {
        let grammar = commandGrammar(model, &aliases, lang);
        let rec = Recognizer::newGrammar(model, sampleRate as f32, &grammar)?;
        let aliasToks = aliasTokens(&aliases);
        let known = knownWords(&aliases, lang);
        Ok(Listener {
            model: model.clone(),
            rec,
            free: None,
            aliases,
            aliasToks,
            known,
            sensitivity,
            lang,
            words: Vec::with_capacity(32),
            audio: Vec::with_capacity(maxAudioSamples),
            fed: 0,
            recSamples: 0,
            freeSamples: 0,
            freeActive: false,
            freeBase: 0.0,
            freeHeard: Vec::new(),
            utterStart: 0.0,
            onset: 0.0,
            aborted: false,
            startClock: 0,
            armed: None,
            allowAbort: true
        })
    }

    pub fn aliases(&self) -> &[String] {
        &self.aliases
    }

    pub fn begin(&mut self, clock: u64, onsetFrame: u32) {
        self.startClock = clock;
        if let Some((_, at)) = self.armed.as_ref() && clock.saturating_sub(*at) > armWindowFrames {
            self.armed = None;
        }
        self.words.clear();
        self.audio.clear();
        self.stopFree();
        self.fed = 0;
        self.aborted = false;
        self.utterStart = self.recSamples as f64 / sampleRate;
        self.onset = (onsetFrame as usize * frameLen) as f64 / sampleRate;
    }

    pub fn aborted(&self) -> bool {
        self.aborted
    }

    pub fn feed(&mut self, samples: &[i16]) {
        if self.aborted || samples.is_empty() {
            return;
        }
        if self.rec.accept(samples) {
            let r = self.rec.result();
            resultWords(&r, &mut self.words);
        }
        self.recSamples += samples.len() as u64;
        let room = maxAudioSamples.saturating_sub(self.audio.len()).min(samples.len());
        self.audio.extend_from_slice(&samples[..room]);
        self.fed += (samples.len() / frameLen) as u32;
        if self.freeActive {
            self.feedFree(samples);
        }
    }

    pub fn feedFrame(&mut self, frame: &[i16]) {
        self.feed(frame);
        if self.aborted || !self.fed.is_multiple_of(abortCheckEvery) {
            return;
        }
        let mayAbort = self.allowAbort && self.armed.is_none() && self.fed >= 4 * abortCheckEvery;
        let mayVerify = !self.freeActive;
        if mayAbort || mayVerify {
            self.checkPartial(mayAbort);
        }
    }

    fn checkPartial(&mut self, mayAbort: bool) {
        let partial = partialText(&self.rec.partial());
        let toks: Vec<String> = self.words.iter().map(|w| normalizeWord(&w.text)).chain(partial.split_whitespace().map(normalizeWord)).filter(|w| w != unkToken).collect();
        let startsWithWake = matchAlias(&toks, 0, &self.aliasToks).is_some();
        if startsWithWake && !self.freeActive {
            self.startFree();
        }
        let maxAlias = self.aliasToks.iter().map(|a| a.len()).max().unwrap_or(1);
        if mayAbort && !startsWithWake && toks.len() > maxAlias + 1 {
            self.aborted = true;
            self.rec.clear();
            self.stopFree();
            self.words.extend(partial.split_whitespace().map(|w| Word::new(w, 0.0)));
        }
    }

    fn startFree(&mut self) {
        if self.free.is_none() {
            match Recognizer::newFree(&self.model, sampleRate as f32, 0) {
                Ok(mut r) => {
                    r.setWords(true);
                    self.free = Some(r);
                    self.freeSamples = 0;
                }
                Err(e) => log::warn!("voice: phrase verification unavailable: {e:#}")
            }
        }
        let Some(free) = self.free.as_mut() else { return };
        self.freeBase = self.freeSamples as f64 / sampleRate;
        self.freeHeard.clear();
        for chunk in self.audio.chunks(3200) {
            if free.accept(chunk) {
                resultWords(&free.result(), &mut self.freeHeard);
            }
        }
        self.freeSamples += self.audio.len() as u64;
        self.freeActive = true;
    }

    fn feedFree(&mut self, samples: &[i16]) {
        let Some(free) = self.free.as_mut() else { return };
        if free.accept(samples) {
            resultWords(&free.result(), &mut self.freeHeard);
        }
        self.freeSamples += samples.len() as u64;
    }

    fn stopFree(&mut self) {
        self.free = None;
        self.freeActive = false;
        self.freeHeard.clear();
    }

    fn audioSeconds(&self) -> f64 {
        self.audio.len() as f64 / sampleRate
    }

    fn freeWords(&mut self) -> Option<Vec<Word>> {
        if !self.freeActive {
            self.startFree();
        }
        let mut free = self.free.take()?;
        let mut words = std::mem::take(&mut self.freeHeard);
        resultWords(&free.finalResult(), &mut words);
        self.freeActive = false;
        for w in words.iter_mut() {
            w.start -= self.freeBase;
            w.end -= self.freeBase;
        }
        Some(words)
    }

    fn verify(&mut self, wakeStart: f64, wakeEnd: f64) -> Option<Reason> {
        let words = self.freeWords()?;
        let grammar: Vec<(f64, f64)> = self.words.iter().filter(|w| !w.isUnk()).map(|w| (w.start - self.utterStart, w.end - self.utterStart)).collect();
        let veto = freeVeto(&words, &grammar, wakeStart, wakeEnd, &self.known, &self.aliasToks);
        log::debug!("voice: free verification '{}' -> {:?}", words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "), veto);
        veto
    }

    fn wakeOnly(&self) -> bool {
        let toks: Vec<String> = self.words.iter().map(|w| normalizeWord(&w.text)).filter(|w| w != unkToken).collect();
        matchAlias(&toks, 0, &self.aliasToks).is_some_and(|len| toks.len() == len)
    }

    pub fn finish(&mut self, clock: u64) -> Outcome {
        if !self.aborted {
            let r = self.rec.finalResult();
            resultWords(&r, &mut self.words);
        }
        self.rec.reset();
        let tokens: Vec<String> = self.words.iter().map(|w| normalizeWord(&w.text)).collect();
        let startsWithWake = splitWake(&tokens, &self.aliasToks).is_some();
        let mut joined = false;
        if let Some((wake, at)) = self.armed.take() && !startsWithWake && self.startClock.saturating_sub(at) <= armWindowFrames && tokens.iter().any(|t| t != unkToken) {
            let mut all = wake;
            all.append(&mut self.words);
            self.words = all;
            joined = true;
        }
        let mut out = evaluate(&self.words, &self.aliases, self.sensitivity, self.lang);
        let span = if joined { Some((f64::NEG_INFINITY, f64::NEG_INFINITY)) } else { out.wakeSpan.map(|(a, b)| (a - self.utterStart, b - self.utterStart)) };
        let mut vetoed = false;
        if let Some((wakeStart, _)) = span.filter(|_| out.wake && !joined) && wakeStart - self.onset > lateWakeSec && wakeStart <= self.audioSeconds() {
            out.reject(Reason::new(midSentenceReason));
            vetoed = true;
        }
        let wakeOnly = !vetoed && !joined && out.wake && out.command.is_none() && out.heard.confidence >= self.sensitivity && self.wakeOnly();
        if !vetoed && (out.command.is_some() || wakeOnly) && let Some((wakeStart, wakeEnd)) = span && let Some(reason) = self.verify(wakeStart, wakeEnd) {
            out.reject(reason);
            vetoed = true;
        }
        if wakeOnly && !vetoed {
            let wake: Vec<Word> = self.words.iter().filter(|w| !w.isUnk()).cloned().collect();
            self.armed = Some((wake, clock));
            setReason(&mut out.heard, "voice.reason.armed", Vec::new());
        }
        self.words.clear();
        self.audio.clear();
        self.stopFree();
        out
    }

    pub fn disarm(&mut self) {
        self.armed = None;
    }

    pub fn discard(&mut self) {
        self.rec.clear();
        self.words.clear();
        self.audio.clear();
        self.stopFree();
        self.aborted = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(text: &str, conf: f32, start: f64, end: f64) -> Word {
        Word::timed(text, conf, start, end)
    }

    fn vetoIn(lang: VoiceLang, alias: &str, free: &[Word], grammar: &[(f64, f64)], wake: (f64, f64)) -> Option<Reason> {
        let aliases = vec![alias.to_string()];
        freeVeto(free, grammar, wake.0, wake.1, &knownWords(&aliases, lang), &aliasTokens(&aliases))
    }

    fn veto(free: &[Word], grammar: &[(f64, f64)], wake: (f64, f64)) -> Option<Reason> {
        vetoIn(VoiceLang::PtBr, "jarbas", free, grammar, wake)
    }

    fn vetoed(r: Option<Reason>, code: &str, arg: &str) {
        let r = r.unwrap_or_else(|| panic!("expected {code}"));
        assert_eq!(r.code, code, "{r:?}");
        assert!(r.args.join(" ").contains(arg), "{r:?}");
    }

    #[test]
    fn freeVetoKeepsRealCommands() {
        let p01 = [w("já", 0.60, 0.30, 0.51), w("árvores", 0.72, 0.51, 1.05), w("felipe", 0.56, 1.32, 1.77), w("os", 0.94, 1.77, 1.95), w("últimos", 0.99, 1.95, 2.70), w("cinco", 1.0, 2.70, 3.03), w("minutos", 1.0, 3.03, 3.84)];
        let g01 = [(0.30, 1.05), (1.38, 1.74), (1.74, 1.95), (1.95, 2.49), (2.54, 3.03), (3.03, 3.84)];
        assert_eq!(veto(&p01, &g01, (0.30, 1.05)), None);
        let p10 = [w("aves", 0.55, 0.33, 0.84), w("para", 1.0, 0.99, 1.20), w("a", 0.99, 1.20, 1.23), w("gravação", 1.0, 1.23, 1.77)];
        assert_eq!(veto(&p10, &[(0.33, 0.84), (0.99, 1.23), (1.23, 1.77)], (0.33, 0.84)), None);
        assert_eq!(veto(&[w("árvores", 0.8, 0.3, 0.9)], &[(0.3, 0.9)], (0.3, 0.9)), None);
        assert_eq!(veto(&[w("jarbas", 1.0, 0.3, 0.9), w("tudo", 0.6, 1.0, 1.4)], &[(0.3, 0.9)], (0.3, 0.9)), None);
    }

    #[test]
    fn freeVetoRejectsSentences() {
        let b06 = [w("já", 0.72, 0.30, 0.51), w("árvores", 0.76, 0.51, 1.05), w("grava", 0.86, 1.29, 1.86), w("e", 0.72, 1.86, 1.98), w("o", 0.99, 1.98, 2.07), w("meu", 1.0, 2.07, 2.31), w("nome", 1.0, 2.31, 2.70), w("no", 1.0, 2.70, 2.82), w("placar", 0.99, 2.82, 3.63)];
        let g06 = [(0.30, 1.05), (1.29, 1.86), (2.07, 2.31), (2.56, 2.90)];
        vetoed(veto(&b06, &g06, (0.30, 1.05)), "voice.reason.notCommand", "meu nome no placar");
        let b01 = [w("o", 0.67, 0.60, 0.69), w("desejar", 0.37, 0.69, 1.08), w("vida", 0.44, 1.09, 1.29), w("do", 1.0, 1.32, 1.53), w("homem", 1.0, 1.53, 1.83), w("de", 1.0, 1.83, 2.01), w("ferro", 0.99, 2.01, 2.46)];
        vetoed(veto(&b01, &[(0.72, 1.29), (2.61, 3.09)], (0.72, 1.29)), "voice.reason.notCommand", "homem");
        let d01 = [w("eu", 0.9, 0.30, 0.42), w("vi", 0.8, 0.42, 0.60), w("o", 0.9, 0.60, 0.66), w("árvores", 0.7, 0.70, 1.20), w("salva", 0.9, 1.30, 1.70)];
        assert_eq!(veto(&d01, &[(0.70, 1.20), (1.30, 1.70)], (0.70, 1.20)), Some(Reason::new(midSentenceReason)));
        let click = [w("é", 0.8, 0.30, 0.36), w("árvores", 0.7, 0.40, 1.00), w("clipe", 0.9, 1.10, 1.50)];
        assert_eq!(veto(&click, &[(0.40, 1.00), (1.10, 1.50)], (0.40, 1.00)), None);
        let b03 = [w("vezes", 0.28, 1.08, 1.32), w("grava", 0.90, 1.35, 1.83), w("tudo", 1.0, 1.83, 2.34)];
        vetoed(veto(&b03, &[(0.72, 1.29), (1.35, 1.83)], (0.72, 1.29)), "voice.reason.beyondCommand", "tudo");
        let e01 = [w("jarbas", 1.0, 0.3, 1.1), w("me", 0.99, 1.4, 1.5), w("passa", 0.99, 1.5, 2.0), w("a", 0.8, 2.0, 2.1), w("munição", 1.0, 2.1, 2.8)];
        assert!(veto(&e01, &[(0.3, 1.1)], (0.3, 1.1)).is_some());
    }

    #[test]
    fn freeVetoRejectsSoundAlikes() {
        let c02 = [w("jardim", 0.99, 0.30, 0.99), w("trinta", 1.0, 1.29, 1.83), w("segundos", 1.0, 1.83, 2.79)];
        vetoed(veto(&c02, &[(0.33, 0.75), (1.29, 1.83), (1.83, 2.79)], (0.33, 0.75)), "voice.reason.soundAlike", "jardim");
        let c07 = [w("jarra", 0.96, 0.30, 0.87), w("grava", 0.92, 1.11, 1.62), w("isso", 1.0, 1.62, 2.10)];
        vetoed(veto(&c07, &[(0.30, 0.87), (1.11, 1.62), (1.62, 2.10)], (0.30, 0.87)), "voice.reason.soundAlike", "jarra");
        let lowConf = [w("jardim", 0.22, 0.30, 0.6), w("grava", 0.92, 1.11, 1.62)];
        assert_eq!(veto(&lowConf, &[(0.30, 0.6), (1.11, 1.62)], (0.30, 0.6)), None);
    }

    #[test]
    fn freeVetoAfterArmedWakeChecksTheWholeUtterance() {
        let ninf = f64::NEG_INFINITY;
        let n06 = [w("clipe", 0.9, 0.3, 0.7), w("os", 1.0, 0.7, 0.8), w("últimos", 1.0, 0.8, 1.3), w("trinta", 1.0, 1.3, 1.7), w("segundos", 1.0, 1.7, 2.4)];
        assert_eq!(veto(&n06, &[(0.3, 0.7), (0.8, 1.3), (1.3, 1.7), (1.7, 2.4)], (ninf, ninf)), None);
        let talk = [w("que", 1.0, 0.3, 0.5), w("já", 1.0, 0.5, 0.7), w("deu", 1.0, 0.7, 1.0)];
        assert!(veto(&talk, &[(0.3, 1.0)], (ninf, ninf)).is_some());
    }

    fn timedWords(text: &str, conf: f32) -> Vec<Word> {
        text.split_whitespace().enumerate().map(|(i, t)| w(t, conf, 0.3 + i as f64 * 0.4, 0.65 + i as f64 * 0.4)).collect()
    }

    fn spans(words: &[Word]) -> Vec<(f64, f64)> {
        words.iter().map(|x| (x.start, x.end)).collect()
    }

    #[test]
    fn englishCommandsAndVetoes() {
        let en = VoiceLang::En;
        let aliases = vec!["jarvis".to_string()];
        let cmd = timedWords("jarvis clip the last thirty seconds", 0.95);
        let out = evaluate(&cmd, &aliases, 0.6, en);
        assert!(out.heard.accepted && out.heard.reason.is_none(), "{:?}", out.heard);
        assert_eq!(out.command, Some(VoiceCommand::Clip { seconds: 30 }));
        assert_eq!(vetoIn(en, "jarvis", &cmd, &spans(&cmd), (cmd[0].start, cmd[0].end)), None);
        let polite = timedWords("jarvis okay clip that please", 0.95);
        assert_eq!(vetoIn(en, "jarvis", &polite, &spans(&polite[..1]), (polite[0].start, polite[0].end)), None);
        let ammo = timedWords("jarvis i need ammo over here", 0.95);
        vetoed(vetoIn(en, "jarvis", &ammo, &spans(&ammo[..1]), (ammo[0].start, ammo[0].end)), "voice.reason.notCommand", "need ammo over here");
        let hey = timedWords("hey jarvis clip", 0.95);
        assert_eq!(vetoIn(en, "jarvis", &hey, &spans(&hey[1..]), (hey[1].start, hey[1].end)), Some(Reason::new(midSentenceReason)));
        let stray = timedWords("clip the last thirty seconds", 0.95);
        let out = evaluate(&stray, &aliases, 0.6, en);
        assert!(!out.heard.accepted && out.command.is_none());
        assert_eq!(out.heard.reasonCode.as_deref(), Some("voice.reason.noWake"));
        assert_eq!(out.heard.command.as_deref(), Some("clip:30"));
        let pt = evaluate(&timedWords("jarvis clipe trinta segundos", 0.95), &aliases, 0.6, en);
        assert_eq!(pt.heard.reasonCode.as_deref(), Some("voice.reason.unknownCommand"));
    }

    #[test]
    fn reasonsCarryCodesAndEnglishText() {
        let aliases = vec!["jarvis".to_string()];
        let low = evaluate(&timedWords("jarvis clip", 0.4), &aliases, 0.6, VoiceLang::En);
        assert_eq!(low.heard.reasonCode.as_deref(), Some("voice.reason.lowWake"));
        assert_eq!(low.heard.reasonArgs, vec!["0.40".to_string(), "0.60".to_string()]);
        assert_eq!(low.heard.reason.as_deref(), Some("low confidence in the wake word (0.40 < 0.60)"));
        let none = evaluate(&[], &aliases, 0.6, VoiceLang::PtBr);
        assert_eq!(none.heard.reason.as_deref(), Some("nothing recognized"));
        assert_eq!(none.heard.reasonCode.as_deref(), Some("voice.reason.nothing"));
        for (code, _) in reasonTexts {
            assert!(code.starts_with("voice.reason."));
            assert!(!reasonText(code, &["x".into(), "y".into()]).contains('{'), "{code}");
        }
        assert_eq!(reasonText("voice.reason.unknownThing", &[]), "voice.reason.unknownThing");
    }

    #[test]
    fn resultWordsKeepsTimes() {
        let mut out = Vec::new();
        resultWords(r#"{"result":[{"conf":0.5,"end":1.25,"start":0.5,"word":"jarbas"}],"text":"jarbas"}"#, &mut out);
        assert_eq!(out, vec![w("jarbas", 0.5, 0.5, 1.25)]);
        out.clear();
        resultWords(r#"{"text":"clipe isso"}"#, &mut out);
        assert_eq!(out, vec![Word::new("clipe", 1.0), Word::new("isso", 1.0)]);
    }

    #[test]
    fn onsetPointsAtTheFirstVoicedFrame() {
        let mut seg = Segmenter::new();
        let silence = vec![0i16; frameLen];
        let tone: Vec<i16> = (0..frameLen).map(|i| ((i as f32 * 0.35).sin() * 12000.0 + (i as f32 * 0.9).sin() * 6000.0) as i16).collect();
        for _ in 0..20 {
            assert_eq!(seg.push(&silence), SegEvent::Idle);
        }
        let mut started = None;
        for i in 0..10 {
            if seg.push(&tone) == SegEvent::Start {
                started = Some(i);
                break;
            }
        }
        let Some(i) = started else { panic!("o VAD não detectou a fala") };
        let frames = seg.preroll().0.len() / frameLen + seg.preroll().1.len() / frameLen;
        assert_eq!(seg.onsetFrame() as usize, frames - 1 - i);
    }
}
