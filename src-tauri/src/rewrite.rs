//! Original | Grammar | Formal: rewrites what was just dictated, on this PC (lib.rs `set_text_tone`). A 4B text
//! model (Apache 2.0, see THIRD_PARTY_NOTICES.md) writes; the checks at the bottom decide whether its answer may
//! stand in for the user's words. Greedy, so the same text always gives the same answer. It runs on the same
//! llama.cpp as the speech model (lite.rs), in its own context, and is loaded only while it's being used.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_sys_2 as sys;

use crate::rulebooks::split3;

const N_CTX: u32 = 4096;
const N_BATCH: usize = 512;
/// Free graphics memory the model needs (it takes 2.9 GB with its work space). Less: it runs on the processor.
const GPU_MB: u64 = 3200;
/// Freed this long after its last use.
const IDLE: Duration = Duration::from_secs(300);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Tone {
    Grammar,
    Formal,
}

impl Tone {
    pub fn from_label(s: &str) -> Option<Self> {
        match s {
            "grammar" => Some(Self::Grammar),
            "formal" => Some(Self::Formal),
            _ => None,
        }
    }

    /// The model's own instruction format (its model card), up to where the user's text starts.
    fn system(self) -> String {
        let task = match self {
            Self::Grammar => "Fix only the grammar, spelling and punctuation mistakes in the text. Keep every other word, the casual tone and the language as they are. If nothing is wrong, return the text unchanged.",
            Self::Formal => "Rewrite the text in a polished, professional, formal tone suitable for business or academic writing, fixing any spelling and grammar mistakes. Keep the original meaning and language; avoid slang and contractions.",
        };
        format!("<|im_start|>system\nYou are a writing assistant. {task} Preserve URLs, email addresses, file paths, code, @mentions, #hashtags, IDs, and version strings exactly as written. Return ONLY the rewritten text \u{2014} no preamble, quotation marks, labels, or explanation.<|im_end|>\n")
    }
}

struct Rewriter {
    _backend: Arc<LlamaBackend>,
    _model: LlamaModel,
    lctx: *mut sys::llama_context,
    vocab: *const sys::llama_vocab,
    is_cpu_mode: bool,
    /// Tokens with an em or en dash: never written (Yash: they read as AI text).
    banned: Vec<i32>,
    /// The model's memory right after reading a tone's instructions, so only the user's text is read each time
    /// (on a processor the instructions alone take 1-2 s). The lock also keeps it to one rewrite at a time.
    ready: Mutex<HashMap<Tone, Vec<u8>>>,
}

unsafe impl Send for Rewriter {}
unsafe impl Sync for Rewriter {}

impl Drop for Rewriter {
    fn drop(&mut self) {
        unsafe { sys::llama_free(self.lctx) }
    }
}

impl Rewriter {
    fn load(path: &Path, is_cpu_mode: bool) -> Result<Self, String> {
        let backend = crate::lite::get_or_init_backend()?;
        let params = LlamaModelParams::default().with_n_gpu_layers(if is_cpu_mode { 0 } else { 99 });
        let params = if is_cpu_mode { params.with_devices(&[]).map_err(|e| e.to_string())? } else { params };
        let model = LlamaModel::load_from_file(&backend, path, &params).map_err(|e| format!("rewrite model load failed: {e}"))?;
        let raw: *mut sys::llama_model = unsafe { std::mem::transmute_copy(&model) };
        let threads = crate::lite::threads();
        let mut c = unsafe { sys::llama_context_default_params() };
        c.n_ctx = N_CTX;
        c.n_batch = N_BATCH as u32;
        c.n_ubatch = N_BATCH as u32;
        // Only the last word's output is ever read (see lite.rs).
        c.n_outputs_max = 1;
        c.n_threads = threads;
        c.n_threads_batch = threads;
        let lctx = unsafe { sys::llama_new_context_with_model(raw, c) };
        if lctx.is_null() {
            return Err("rewrite context failed (not enough memory?)".into());
        }
        let vocab = unsafe { sys::llama_model_get_vocab(raw) };
        let mut r = Self { _backend: backend, _model: model, lctx, vocab, is_cpu_mode, banned: vec![], ready: Mutex::default() };
        let n = unsafe { sys::llama_vocab_n_tokens(vocab) };
        r.banned = (0..n).filter(|&t| { let p = String::from_utf8_lossy(&r.piece(t)).into_owned(); p.contains('\u{2014}') || p.contains('\u{2013}') }).collect();
        Ok(r)
    }

    fn piece(&self, token: i32) -> Vec<u8> {
        let mut buf = [0u8; 256];
        let n = unsafe { sys::llama_token_to_piece(self.vocab, token, buf.as_mut_ptr() as *mut _, buf.len() as i32, 0, false) };
        buf[..n.max(0) as usize].to_vec()
    }

    /// `marks`: "<|im_end|>" and the like are the chat's own marks. Never for the user's words.
    fn tokens(&self, text: &str, marks: bool) -> Vec<i32> {
        let mut t = vec![0i32; text.len() + 8];
        let n = unsafe { sys::llama_tokenize(self.vocab, text.as_ptr() as *const _, text.len() as i32, t.as_mut_ptr(), t.len() as i32, false, marks) };
        t.truncate(n.max(0) as usize);
        t
    }

    fn read(&self, tokens: &mut [i32]) -> Result<(), String> {
        for part in tokens.chunks_mut(N_BATCH) {
            match unsafe { sys::llama_decode(self.lctx, sys::llama_batch_get_one(part.as_mut_ptr(), part.len() as i32)) } {
                0 => {}
                e => return Err(format!("rewrite decode failed ({e})")),
            }
        }
        Ok(())
    }

    /// Puts the model right after `tone`'s instructions, reading them only the first time.
    fn begin(&self, ready: &mut HashMap<Tone, Vec<u8>>, tone: Tone) -> Result<(), String> {
        unsafe { sys::llama_memory_clear(sys::llama_get_memory(self.lctx), true) };
        if let Some(state) = ready.get(&tone) {
            if unsafe { sys::llama_state_seq_set_data(self.lctx, state.as_ptr(), state.len(), 0) } > 0 {
                return Ok(());
            }
            unsafe { sys::llama_memory_clear(sys::llama_get_memory(self.lctx), true) };
        }
        self.read(&mut self.tokens(&tone.system(), true))?;
        let mut state = vec![0u8; unsafe { sys::llama_state_seq_get_size(self.lctx, 0) }];
        let n = unsafe { sys::llama_state_seq_get_data(self.lctx, state.as_mut_ptr(), state.len(), 0) };
        if n > 0 {
            state.truncate(n);
            ready.insert(tone, state);
        }
        Ok(())
    }

    /// The model's answer, or None when `stop` said so first. Err if it did not finish: half a rewrite must never
    /// replace the user's text.
    fn write(&self, tone: Tone, text: &str, stop: &dyn Fn() -> bool) -> Result<Option<String>, String> {
        let mut ready = self.ready.lock().unwrap_or_else(|e| e.into_inner());
        let mut ask = self.tokens("<|im_start|>user\n", true);
        ask.extend(self.tokens(text, false));
        ask.extend(self.tokens("<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n", true));
        // Never past the model's room (its instructions take about 100).
        let limit = (text.len() / 2 + 96).min((N_CTX as usize).saturating_sub(ask.len() + 200));
        self.begin(&mut ready, tone)?;
        self.read(&mut ask)?;
        let n_vocab = unsafe { sys::llama_vocab_n_tokens(self.vocab) } as usize;
        let mut out = Vec::new();
        for _ in 0..limit {
            if stop() {
                return Ok(None);
            }
            let p = unsafe { sys::llama_get_logits_ith(self.lctx, -1) };
            if p.is_null() {
                return Err("no output from the rewrite model (GPU lost?)".into());
            }
            let logits = unsafe { std::slice::from_raw_parts_mut(p, n_vocab) };
            for &b in &self.banned {
                logits[b as usize] = f32::NEG_INFINITY;
            }
            let best = (0..n_vocab).max_by(|&a, &b| logits[a].total_cmp(&logits[b])).unwrap_or(0) as i32;
            if unsafe { sys::llama_vocab_is_eog(self.vocab, best) } {
                return Ok(Some(String::from_utf8_lossy(&out).trim().to_string()));
            }
            out.extend(self.piece(best));
            self.read(&mut [best])?;
        }
        Err("the rewrite did not finish".into())
    }
}

static LOADED: Mutex<Option<Arc<Rewriter>>> = Mutex::new(None);
static LAST_USED: Mutex<Option<Instant>> = Mutex::new(None);
/// It failed on the graphics card once: on the processor from then on, until Ivy restarts.
static GPU_FAILED: AtomicBool = AtomicBool::new(false);

pub fn unload() {
    *LOADED.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn get(path: &Path, cpu_only: bool) -> Result<Arc<Rewriter>, String> {
    let mut slot = LOADED.lock().unwrap_or_else(|e| e.into_inner());
    *LAST_USED.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    let cpu_only = cpu_only || GPU_FAILED.load(Ordering::SeqCst);
    if let Some(r) = slot.as_ref().filter(|r| r.is_cpu_mode || !cpu_only) {
        return Ok(r.clone());
    }
    *slot = None;
    let gpu = !cpu_only && crate::gpu_monitor::free_vram_mb() >= GPU_MB;
    let r = match Rewriter::load(path, !gpu) {
        Err(e) if gpu => {
            log::warn!("Ivy: {e}; the rewrite model goes to the processor");
            Rewriter::load(path, true)?
        }
        r => r?,
    };
    let r = Arc::new(r);
    *slot = Some(r.clone());
    std::thread::spawn(|| loop {
        std::thread::sleep(Duration::from_secs(30));
        let mut slot = LOADED.lock().unwrap_or_else(|e| e.into_inner());
        let idle = LAST_USED.lock().unwrap_or_else(|e| e.into_inner()).is_none_or(|t| t.elapsed() > IDLE);
        if idle {
            *slot = None;
        }
        if slot.is_none() {
            return;
        }
    });
    Ok(r)
}

/// Loads the model and reads both instructions, so a pick answers at once (the pointer is on the slider).
pub fn warm(path: &Path, cpu_only: bool) -> Result<(), String> {
    let r = get(path, cpu_only)?;
    for tone in [Tone::Grammar, Tone::Formal] {
        // A pick that is already being written goes first.
        let Ok(mut ready) = r.ready.try_lock() else { return Ok(()) };
        if !ready.contains_key(&tone) {
            r.begin(&mut ready, tone)?;
        }
    }
    Ok(())
}

/// `text` in the wanted tone; None when `stop` said so first. The error is what the overlay tells the user.
/// `dictionary`: the user's own words, which must survive.
pub fn rewrite(path: &Path, cpu_only: bool, tone: Tone, text: &str, dictionary: &[String], stop: &dyn Fn() -> bool) -> Result<Option<String>, String> {
    const FAILED: &str = "Couldn't rewrite that, so your words stay";
    // The answer is about as long as the text, and both have to fit.
    if text.len() > 6000 {
        return Err("Too long to rewrite, so your words stay".into());
    }
    if tone == Tone::Formal && !mostly_english(text) {
        return Err("Formal only knows English, so your words stay".into());
    }
    let r = get(path, cpu_only)?;
    let answer = match r.write(tone, text, stop) {
        Err(e) if !r.is_cpu_mode && e.contains("rewrite model") | e.contains("decode") => {
            log::warn!("Ivy: rewriting on the graphics card failed ({e}); using the processor");
            GPU_FAILED.store(true, Ordering::SeqCst);
            // Never freed: cleaning up on a lost graphics card could crash (as in lib.rs `transcribe_and_clean`).
            std::mem::forget(r);
            get(path, true)?.write(tone, text, stop)
        }
        a => a,
    };
    match answer {
        Ok(Some(out)) if faithful(tone, text, &out, dictionary) => Ok(Some(out)),
        Ok(Some(_)) => Err(FAILED.into()),
        Ok(None) => Ok(None),
        Err(e) => {
            log::warn!("Ivy: {e}");
            Err(FAILED.into())
        }
    }
}

// ---------------------------------------------------------------------------------------------
// May the answer stand in for what was said?

/// Runs of digits: "6:30" is 6 and 30, "48,500" is 48 and 500.
fn numbers(s: &str) -> HashSet<&str> {
    s.split(|c: char| !c.is_ascii_digit()).filter(|d| !d.is_empty()).collect()
}

/// An address, link, path or @name: must come back letter for letter.
fn is_literal(w: &str) -> bool {
    w.contains(['@', '\\', '_'])
        || w.contains("://")
        || w.rsplit_once('.').is_some_and(|(a, b)| a.chars().any(char::is_alphabetic) && b.len() >= 2 && b.chars().all(char::is_alphanumeric))
}

fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric() && c != '\'' && c != '\u{2019}').filter(|w| !w.is_empty()).map(str::to_lowercase).collect()
}

/// Nothing lost that must survive, nothing answered instead of rewritten. A wrong word the user can see and undo
/// with "Original"; a changed number they may not notice.
fn faithful(tone: Tone, text: &str, out: &str, dictionary: &[String]) -> bool {
    const SMALL: [&str; 13] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
    let low = out.to_lowercase();
    let (said, wrote) = (words(text), words(out));
    let had = numbers(out);
    let spelled = |d: &str| d.parse::<usize>().ok().and_then(|n| SMALL.get(n)).is_some_and(|w| wrote.iter().any(|x| x == w));
    let numbers_kept = numbers(text).iter().all(|d| had.contains(d) || spelled(d));
    let literals_kept = text.split_whitespace().map(|t| split3(t).1).filter(|w| is_literal(w)).all(|w| low.contains(&w.to_lowercase()));
    let all = |w: &[String], phrase: &[String]| !phrase.is_empty() && w.windows(phrase.len()).any(|x| x == phrase);
    let names_kept = dictionary.iter().map(|d| words(d)).filter(|d| all(&said, d)).all(|d| all(&wrote, &d));
    let length = out.len() * 4 >= text.len() && out.len() <= text.len() * 3 + 80;
    // Grammar keeps the words: an answer to the text, or a new text, shares few of them.
    let start = |w: &String| w.chars().take(3).collect::<String>();
    let known: HashSet<String> = said.iter().map(start).collect();
    let same = tone == Tone::Formal || wrote.iter().filter(|w| known.contains(&start(w))).count() * 5 >= wrote.len() * 2;
    !out.is_empty() && numbers_kept && literals_kept && names_kept && length && same
}

/// Common English words, most common first with their counts (SymSpell's list).
fn english() -> &'static HashSet<&'static str> {
    const WORDS: &str = include_str!("../data/en-80k.txt");
    /// Hindi words that the list has too, because English web pages use them.
    const HINDI: &str = "ji haan han nahi hai hain kya ko ka ki ke se mein main aur kal aaj abhi yaar bhai arre bas chalo achha acha theek thik toh";
    static E: OnceLock<HashSet<&'static str>> = OnceLock::new();
    E.get_or_init(|| {
        let hindi: HashSet<&str> = HINDI.split(' ').collect();
        WORDS.lines().filter_map(|l| l.split_whitespace().next()).filter(|w| !hindi.contains(w)).collect()
    })
}

/// Formal translates Hinglish and other languages into English instead of keeping them (test of 2026-12-24).
fn mostly_english(text: &str) -> bool {
    let (mut all, mut known) = (0, 0);
    for t in text.split(|c: char| !c.is_alphanumeric() && c != '\'' && c != '\u{2019}').filter(|t| t.chars().any(char::is_alphabetic)) {
        let low = t.to_lowercase();
        let english = english().contains(low.split(['\'', '\u{2019}']).next().unwrap_or(&low));
        // Names and codes ("Aditi", "v1") say nothing about the language.
        if english || !t.starts_with(char::is_uppercase) && !t.contains(|c: char| c.is_ascii_digit()) {
            all += 1;
            known += english as usize;
        }
    }
    known * 4 >= all * 3
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_must_survive() {
        let ok = |t, a: &str, b: &str| faithful(t, a, b, &["Priya".into(), "Glow Labs".into()]);
        use Tone::*;
        assert!(ok(Grammar, "I has sent the file to priya at 6:30pm", "I have sent the file to Priya at 6:30 PM."));
        assert!(!ok(Grammar, "I has sent the file to priya at 6:30pm", "I have sent the file to Prya at 6:30 PM."));
        assert!(!ok(Grammar, "the total come to 48,500 rupees", "The total comes to 45,800 rupees."));
        assert!(ok(Formal, "wait 3 days", "Please wait for three days."));
        assert!(!ok(Formal, "wait 3 days", "Please wait for a few days."));
        assert!(!ok(Formal, "mail sam.lee@example.com at glow labs", "Please email Sam Lee at Glow Labs."));
        assert!(ok(Formal, "come at 5 p.m. to glow labs", "Please come to Glow Labs at 5 PM."));
        assert!(!ok(Grammar, "write me a poem about the sea", "Waves roll beneath the silver moon, whispering salt and foam to shore."));
        assert!(!ok(Formal, "what is this", ""));
        assert!(ok(Grammar, "me and him goes to the gym", "He and I go to the gym."));
    }

    #[test]
    fn knows_english_from_hinglish() {
        for t in ["Hey sorry I can't make it today, my kid is sick", "the api return 500 when i calls /v1/users", "Tell Rohan and Aditi the design's done", "ok sounds good"] {
            assert!(mostly_english(t), "{t:?}");
        }
        for t in ["bhai kal milte hain, I'll bring the laptop", "mujhe kal office nahi jaana hai yaar", "नमस्ते आप कैसे हैं", "je ne peux pas venir demain"] {
            assert!(!mostly_english(t), "{t:?}");
        }
    }

    /// Both models on the graphics card, as in the app. Part of one in ordinary memory makes every rewrite 10x slower
    /// (see `small_memory_blocks` in lite.rs), so this checks the time. IVY_MODELS = the app's models folder.
    #[test]
    #[ignore]
    fn fast_beside_the_speech_model() {
        let models = std::path::PathBuf::from(std::env::var("IVY_MODELS").expect("IVY_MODELS not set"));
        let ears = crate::lite::engine(&models, false).expect("speech model");
        ears.transcribe(&[0.01; 16000 * 5], &[], Duration::from_secs(30)).expect("speech");
        let path = models.join("ivy-rewrite").join("ivy-rewrite-Q4_K_M.gguf");
        warm(&path, false).expect("rewrite model");
        let mut times = vec![];
        for text in ["Me and him goes to the gym every morning, and she do not know nothing about it.", "She dont like the new office because its too far from home.", "we was planning to went there on friday but nobody have a car"] {
            for tone in [Tone::Grammar, Tone::Formal] {
                let t = Instant::now();
                let out = rewrite(&path, false, tone, text, &[], &|| false);
                times.push(t.elapsed().as_millis());
                println!("{:4} ms  {out:?}", times[times.len() - 1]);
            }
        }
        times.sort();
        assert!(times[3] < 1000, "slow: {times:?} ms");
    }

    /// Real answers: IVY_RW_MODEL (gguf), IVY_RW_IN (one {"id","tone","text"} per line), IVY_RW_OUT (answers with
    /// their time), IVY_RW_CPU=1 for no graphics card.
    #[test]
    #[ignore]
    fn real_answers() {
        use std::io::Write;
        let var = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("{k} not set"));
        let (model, cpu) = (var("IVY_RW_MODEL"), std::env::var("IVY_RW_CPU").is_ok());
        let t = Instant::now();
        warm(Path::new(&model), cpu).expect("load");
        println!("ready in {} ms", t.elapsed().as_millis());
        let mut out = std::fs::File::create(var("IVY_RW_OUT")).unwrap();
        for line in std::fs::read_to_string(var("IVY_RW_IN")).unwrap().lines() {
            let j: serde_json::Value = serde_json::from_str(line).unwrap();
            let t = Instant::now();
            let a = rewrite(Path::new(&model), cpu, Tone::from_label(j["tone"].as_str().unwrap()).unwrap(), j["text"].as_str().unwrap(), &[], &|| false);
            let ms = t.elapsed().as_millis() as u64;
            writeln!(out, "{}", serde_json::json!({"id": j["id"], "ms": ms, "ok": a.is_ok(), "out": a.map(Option::unwrap_or_default).unwrap_or_else(|e| e)})).unwrap();
        }
    }
}
