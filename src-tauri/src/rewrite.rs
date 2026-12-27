//! Original | Grammar | Formal: rewrites what was just dictated, on this PC (lib.rs `set_text_tone`). A 4B text
//! model (Apache 2.0, see THIRD_PARTY_NOTICES.md) writes; the checks at the bottom decide whether its answer may
//! stand in for the user's words. Greedy, so the same text always gives the same answer. It runs on the same
//! llama.cpp as the speech model (lite.rs), in its own context, and is loaded only while it's being used.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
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
/// Free graphics memory the model needs (it takes 3.0 GB with its work space).
const GPU_MB: u64 = 3200;
/// Words of the user's text the model checks along with each word it writes. A rewrite is mostly the user's own words, and
/// checking 3 more costs a processor or a graphics card only 40% more time than writing one. With 7, wrong guesses cost
/// more than right ones saved (2026-12-26). The words that come out are the same either way.
const GUESS: usize = 3;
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
    /// Where `begin` keeps its work for the next start (processor only: a graphics card reads faster than the disk).
    kept: Option<PathBuf>,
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
        // Not mapped on the processor: see lite.rs.
        let params = if is_cpu_mode { params.with_devices(&[]).map_err(|e| e.to_string())?.with_use_mmap(false) } else { params };
        let model = LlamaModel::load_from_file(&backend, path, &params).map_err(|e| format!("rewrite model load failed: {e}"))?;
        let raw: *mut sys::llama_model = unsafe { std::mem::transmute_copy(&model) };
        let threads = crate::lite::threads();
        let mut c = unsafe { sys::llama_context_default_params() };
        c.n_ctx = N_CTX;
        c.n_batch = N_BATCH as u32;
        c.n_ubatch = N_BATCH as u32;
        // Only the last word's output is ever read (see lite.rs), and those of the guesses.
        c.n_outputs_max = 1 + GUESS as u32;
        c.n_rs_seq = GUESS as u32; // so wrong guesses can be forgotten
        c.n_threads = threads;
        c.n_threads_batch = threads;
        let lctx = unsafe { sys::llama_new_context_with_model(raw, c) };
        if lctx.is_null() {
            return Err("rewrite context failed (not enough memory?)".into());
        }
        let vocab = unsafe { sys::llama_model_get_vocab(raw) };
        let mut r = Self { _backend: backend, _model: model, lctx, vocab, is_cpu_mode, kept: is_cpu_mode.then(|| path.to_path_buf()), banned: vec![], ready: Mutex::default() };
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
        // Ends with Ivy's version: another one's llama.cpp may lay it out differently.
        const MADE_BY: &[u8] = env!("CARGO_PKG_VERSION").as_bytes();
        let file = self.kept.as_ref().map(|p| p.with_file_name(format!("{tone:?}.state").to_lowercase()));
        if let (false, Some(mut state)) = (ready.contains_key(&tone), file.as_ref().and_then(|f| std::fs::read(f).ok())) {
            if state.ends_with(MADE_BY) {
                state.truncate(state.len() - MADE_BY.len());
                ready.insert(tone, state);
            }
        }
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
            if let Some(file) = file {
                // Written aside first, so a half-written one is never read. Not saved: read again next time.
                let part = file.with_extension("part");
                let _ = std::fs::write(&part, [&state[..], MADE_BY].concat()).and_then(|_| crate::replace_file(&part, &file));
            }
            ready.insert(tone, state);
        }
        Ok(())
    }

    /// The model's choice after word `i` of what it read last.
    fn pick(&self, i: i32) -> Result<i32, String> {
        let p = unsafe { sys::llama_get_logits_ith(self.lctx, i) };
        if p.is_null() {
            return Err("no output from the rewrite model (GPU lost?)".into());
        }
        let n_vocab = unsafe { sys::llama_vocab_n_tokens(self.vocab) } as usize;
        let logits = unsafe { std::slice::from_raw_parts_mut(p, n_vocab) };
        for &b in &self.banned {
            logits[b as usize] = f32::NEG_INFINITY;
        }
        Ok((0..n_vocab).max_by(|&a, &b| logits[a].total_cmp(&logits[b])).unwrap_or(0) as i32)
    }

    /// Reads `word` and the guesses after it, from position `at` on, with an output for each.
    fn step(&self, at: i32, word: i32, guesses: &[i32]) -> Result<(), String> {
        unsafe {
            let mut batch = sys::llama_batch_init(1 + guesses.len() as i32, 0, 1);
            for (i, &t) in std::iter::once(&word).chain(guesses).enumerate() {
                *batch.token.add(i) = t;
                *batch.pos.add(i) = at + i as i32;
                *batch.n_seq_id.add(i) = 1;
                **batch.seq_id.add(i) = 0;
                *batch.logits.add(i) = 1;
            }
            batch.n_tokens = 1 + guesses.len() as i32;
            let e = sys::llama_decode(self.lctx, batch);
            sys::llama_batch_free(batch);
            if e == 0 { Ok(()) } else { Err(format!("rewrite decode failed ({e})")) }
        }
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
        // In parts, so a pick of the other tone doesn't wait for a whole long text.
        for part in ask.chunks_mut(64) {
            if stop() {
                return Ok(None);
            }
            self.read(part)?;
        }
        let mem = unsafe { sys::llama_get_memory(self.lctx) };
        let mut at = unsafe { sys::llama_memory_seq_pos_max(mem, 0) } + 1;
        let own = self.tokens(text, false);
        let (mut out, mut cursor) = (vec![], 0);
        let mut next = self.pick(-1)?;
        while out.len() < limit {
            if unsafe { sys::llama_vocab_is_eog(self.vocab, next) } {
                let bytes: Vec<u8> = out.iter().flat_map(|&t| self.piece(t)).collect();
                return Ok(Some(String::from_utf8_lossy(&bytes).trim().to_string()));
            }
            if stop() {
                return Ok(None);
            }
            out.push(next);
            cursor = follow(&own, cursor, &out, |t| !String::from_utf8_lossy(&self.piece(t)).contains(char::is_alphanumeric));
            let guesses = &own[cursor..(cursor + GUESS).min(own.len())];
            self.step(at, next, guesses)?;
            next = self.pick(0)?;
            let mut right = 0;
            while right < guesses.len() && guesses[right] == next {
                out.push(next);
                right += 1;
                next = self.pick(right as i32)?;
            }
            at += 1 + right as i32;
            cursor += right;
            if right < guesses.len() && !unsafe { sys::llama_memory_seq_rm(mem, 0, at, -1) } {
                return Err("rewrite decode could not go back".into());
            }
        }
        Err("the rewrite did not finish".into())
    }
}

/// Where the rewrite is in the user's `own` words after writing `out`, when it was at `at`: it copied the last word, left
/// some out, added a comma or full stop, or changed one. After a longer change it finds its way back by the last three
/// words together, wherever they stand, or the last two not too far away.
fn follow(own: &[i32], at: usize, out: &[i32], is_mark: impl Fn(i32) -> bool) -> usize {
    let word = out[out.len() - 1];
    if own.get(at) == Some(&word) {
        return at + 1;
    }
    for (n, far) in [(3, usize::MAX), (2, 25)] {
        let Some(last) = out.len().checked_sub(n).map(|from| &out[from..]) else { continue };
        let found = own.windows(n).enumerate().filter(|(_, w)| *w == last).map(|(i, _)| i + n).min_by_key(|i| i.abs_diff(at + 1));
        if let Some(i) = found.filter(|i| i.abs_diff(at + 1) <= far) {
            return i;
        }
    }
    let near = (at..own.len().min(at + 6)).chain((at.saturating_sub(3)..at).rev()).find(|&i| own[i] == word);
    match near {
        Some(i) => i + 1,
        None if is_mark(word) && own.get(at).is_some_and(|&w| !is_mark(w)) => at,
        None => (at + 1).min(own.len()),
    }
}

static LOADED: Mutex<Option<Arc<Rewriter>>> = Mutex::new(None);
static LAST_USED: Mutex<Option<Instant>> = Mutex::new(None);
/// It failed on the graphics card once: on the processor from then on, until Ivy restarts.
static GPU_FAILED: AtomicBool = AtomicBool::new(false);

pub fn unload() {
    *LOADED.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Leaves the card to the speech model and returns when the memory is free. A text that is being written was told to stop.
pub fn make_way() {
    let Some(old) = LOADED.lock().unwrap_or_else(|e| e.into_inner()).take_if(|r| !r.is_cpu_mode) else { return };
    let t = Instant::now();
    while Arc::strong_count(&old) > 1 && t.elapsed() < Duration::from_secs(4) {
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// How long ago the model was last asked for.
pub fn idle() -> Duration {
    LAST_USED.lock().unwrap_or_else(|e| e.into_inner()).map_or(Duration::MAX, |t| t.elapsed())
}

/// How full the card may get with this model on it, in percent. Alone it leaves a quarter to other programs (Yash,
/// 2026-12-25: "it should reach like 5 or 6 [GB of 8], including Ivy"). Beside the speech model it may take nearly all: that is
/// "Graphics card", where the user wants all of Ivy there. It gives way when others need the room (gpu_monitor.rs).
const ALONE_FULL: u64 = 75;
pub const BOTH_FULL: u64 = 97;

/// The speech model has left the card for this one (lib.rs, `clear_card`), which is smaller: it fits wherever that one did.
pub static IN_TURN: AtomicBool = AtomicBool::new(false);

/// Whether there is room on the card right now. If not, the model runs on the processor, in normal memory.
pub fn fits_card() -> bool {
    let beside_speech = crate::lite::loaded().is_some_and(|e| !e.is_cpu_mode);
    let in_turn = !beside_speech && IN_TURN.load(Ordering::SeqCst);
    let most = if in_turn { crate::gpu_monitor::FULL } else if beside_speech { BOTH_FULL } else { ALONE_FULL };
    (in_turn || card_is_large_enough(beside_speech)) && crate::gpu_monitor::free_vram_mb() >= GPU_MB && !crate::gpu_monitor::card_full_with(GPU_MB, most)
}

/// Whether the card is large enough at all, with some room for Windows and other programs: 6 GB, or 8 GB beside the speech model.
/// Measured with `both_on_the_card` on an RTX 4060 with 8 GB (2026-12-27): both take 6.2 GB and are as fast as alone, a minute of
/// speech 1.06 s. (Two days before they took 7.2 GB with everything else, and speech 4.7 s.) On smaller cards they take turns
/// (lib.rs, `takes_turns`).
pub fn card_is_large_enough(beside_speech: bool) -> bool {
    large_enough(crate::gpu_monitor::card_total_mb(), beside_speech)
}

pub fn large_enough(total_mb: u64, beside_speech: bool) -> bool {
    if beside_speech { total_mb >= crate::lite::SPEECH_MB + GPU_MB + 700 } else { total_mb * ALONE_FULL / 100 >= GPU_MB + 1000 }
}

/// Whether the model is on the card now. Waits for one that is on its way there.
pub fn is_on_card() -> bool {
    LOADED.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|r| !r.is_cpu_mode)
}

/// Whether the next pick would bring the model onto the card, if there is room: it isn't in memory yet, and hasn't failed there.
pub fn wants_card() -> bool {
    LOADED.lock().unwrap_or_else(|e| e.into_inner()).is_none() && !GPU_FAILED.load(Ordering::SeqCst)
}

fn get(path: &Path, cpu_only: bool) -> Result<Arc<Rewriter>, String> {
    let mut slot = LOADED.lock().unwrap_or_else(|e| e.into_inner());
    *LAST_USED.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    let cpu_only = cpu_only || GPU_FAILED.load(Ordering::SeqCst);
    if let Some(r) = slot.as_ref().filter(|r| r.is_cpu_mode || !cpu_only) {
        return Ok(r.clone());
    }
    *slot = None;
    let gpu = !cpu_only && fits_card();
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
            let fresh = ready.is_empty();
            r.begin(&mut ready, tone)?;
            if fresh {
                // The first words read after a load take longer, and the kept instructions read none.
                r.read(&mut r.tokens("One, two, three.", false))?;
            }
        }
    }
    Ok(())
}

/// For pc_test.rs: ms from the click to the text for one minute of talk, (with the model in memory, not there yet). None: `stop`
/// said so, or there is no room on the card right now.
pub fn measure(path: &Path, on_card: bool, stop: &dyn Fn() -> bool) -> Result<Option<(u32, u32)>, String> {
    const TALK: &str = "So I talked to the people from the print shop this morning and they said the posters is ready on Thursday, not Wednesday like they told us before. That mean we have to move the setup to Friday morning, which is fine for me but I am not sure if Anna can make it because she have a dentist appointment at ten. Can you ask her please? Also the room we booked is a bit too small, there is only forty chairs in it and we already have fifty two people on the list. I called the front desk and they can give us the big hall for the same price, but only if we confirm it until tomorrow at noon. I think we should just take it. Let me know what you think and then I will send them a mail.";
    unload();
    if !on_card && crate::lite::free_memory_gb() < 4.0 {
        return Ok(None);
    }
    if on_card {
        if !fits_card() {
            return Ok(None);
        }
        // The first time after an update of Ivy or of the driver, the driver has to build its programs for this, and the first
        // long text took 11 s instead of 2. So this also saves the user from that.
        let r = Rewriter::load(path, false)?;
        for sentences in [1, 4, 12] {
            if r.write(Tone::Grammar, &"So we planned to show it on Friday, but nobody has finished their part. ".repeat(sentences), stop)?.is_none() {
                return Ok(None);
            }
        }
    }
    let t = Instant::now();
    let r = Rewriter::load(path, !on_card)?;
    let mut took = [0; 3];
    for (i, tone) in [Tone::Grammar, Tone::Grammar, Tone::Formal].into_iter().enumerate() {
        let t = if i == 0 { t } else { Instant::now() };
        if r.write(tone, TALK, stop)?.is_none() {
            return Ok(None);
        }
        took[i] = t.elapsed().as_millis() as u32;
    }
    Ok(Some(((took[1] + took[2]) / 2, took[0])))
}

/// Why this text can't be rewritten, whatever the model would say.
pub fn refusal(tone: Tone, text: &str) -> Option<&'static str> {
    // The answer is about as long as the text, and both have to fit.
    if text.len() > 6000 {
        Some("Too long to rewrite, so your words stay")
    } else if tone == Tone::Formal && !mostly_english(text) {
        Some("Formal only knows English, so your words stay")
    } else {
        None
    }
}

/// `text` in the wanted tone; None when `stop` said so first. The error is what the overlay tells the user.
/// `dictionary`: the user's own words, which must survive.
pub fn rewrite(path: &Path, cpu_only: bool, tone: Tone, text: &str, dictionary: &[String], stop: &dyn Fn() -> bool) -> Result<Option<String>, String> {
    const FAILED: &str = "Couldn't rewrite that, so your words stay";
    if let Some(no) = refusal(tone, text) {
        return Err(no.into());
    }
    if stop() {
        return Ok(None); // before the model is loaded for nothing, in the way of a new dictation
    }
    let r = get(path, cpu_only).map_err(|e| {
        log::warn!("Ivy: {e}");
        FAILED.to_string()
    })?;
    let answer = match r.write(tone, text, stop) {
        Err(e) if !r.is_cpu_mode && e.contains("rewrite model") | e.contains("decode") => {
            log::warn!("Ivy: rewriting on the graphics card failed ({e}); using the processor");
            GPU_FAILED.store(true, Ordering::SeqCst);
            // Never freed: cleaning up on a lost graphics card could crash (as in lib.rs `transcribe_and_clean`).
            std::mem::forget(r);
            get(path, true).and_then(|r| r.write(tone, text, stop))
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

/// Common English words and their places, the commonest is 1 (SymSpell's list).
pub(crate) fn english() -> &'static HashMap<&'static str, usize> {
    const WORDS: &str = include_str!("../data/en-80k.txt");
    static E: OnceLock<HashMap<&'static str, usize>> = OnceLock::new();
    E.get_or_init(|| WORDS.lines().filter_map(|l| l.split_whitespace().next()).zip(1..).collect())
}

/// Formal translates Hinglish and other languages into English instead of keeping them (test of 2026-12-24).
fn mostly_english(text: &str) -> bool {
    /// Hindi words that the list has too, because English web pages use them.
    const HINDI: &str = "ji haan han nahi hai hain kya ko ka ki ke se mein main aur kal aaj abhi yaar bhai arre bas chalo achha acha theek thik toh";
    let (mut all, mut known) = (0, 0);
    for t in text.split(|c: char| !c.is_alphanumeric() && c != '\'' && c != '\u{2019}').filter(|t| t.chars().any(char::is_alphabetic)) {
        let low = t.to_lowercase();
        let word = low.split(['\'', '\u{2019}']).next().unwrap_or(&low);
        let english = english().contains_key(word) && !HINDI.split(' ').any(|h| h == word);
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
    fn keeps_its_place_in_the_users_words() {
        // 100 and up are marks. "a b c d e f": copied, left out, comma added, comma for a full stop, changed, past the end.
        let (own, mark) = ([1, 2, 3, 101, 4, 5, 6], |t| t > 100);
        let at = |from, word| follow(&own, from, &[word], mark);
        assert_eq!((at(0, 1), at(0, 3), at(1, 102), at(3, 102), at(1, 9), at(7, 9)), (1, 3, 1, 4, 2, 7));
        // After a longer change: lost at the start, and back where the last words are.
        let long: Vec<i32> = (1..60).collect();
        assert_eq!((follow(&long, 2, &[70, 50, 51, 52], mark), follow(&long, 2, &[70, 20, 21], mark), follow(&long, 2, &[70, 50, 51], mark)), (52, 21, 3));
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
    /// (see `share_the_card` in lite.rs), so this checks the time. IVY_MODELS = the app's models folder.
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

    #[test]
    fn which_cards_hold_what() {
        // As Windows reports them, in MB: 4, 6, 8 (RTX 4060 Laptop) and 12 GB.
        assert_eq!([3964, 5996, 7956, 12_044].map(|mb| (large_enough(mb, false), large_enough(mb, true))), [(false, false), (true, false), (true, true), (true, true)]);
    }

    /// Whether the card holds both models at full speed beside everything else that is open: one minute of speech and 130 words of
    /// Grammar, first speech alone, then in turn with both loaded. IVY_MODELS = the app's models folder.
    #[test]
    #[ignore]
    fn both_on_the_card() {
        let models = std::path::PathBuf::from(std::env::var("IVY_MODELS").expect("IVY_MODELS not set"));
        let mut wav = hound::WavReader::new(std::io::Cursor::new(include_bytes!("../assets/one-minute.wav"))).unwrap();
        let minute: Vec<f32> = wav.samples::<i16>().map(|s| s.unwrap() as f32 / 32768.0).collect();
        let talk = "So I talked to the people from the print shop this morning and they said the posters is ready on Thursday, not Wednesday like they told us before. That mean we have to move the setup to Friday morning, which is fine for me but I am not sure if Anna can make it because she have a dentist appointment at ten. ".repeat(2);
        let used = || crate::gpu_monitor::card_use_gb().map(|(others, all)| format!("others {others:.2} GB, Ivy {:.2} GB, all {all:.2} GB", crate::gpu_monitor::own_vram_mb() as f64 / 1024.0));
        println!("before: {:?}", used());
        let ears = crate::lite::engine(&models, false).expect("speech model");
        crate::live::warm_up(&ears).expect("practice");
        let hear = || { let t = Instant::now(); ears.transcribe(&minute, &[], Duration::from_secs(90)).expect("speech"); t.elapsed().as_millis() };
        println!("speech alone: {:?} ms | {:?}", [hear(), hear(), hear()], used());
        let r = Rewriter::load(&models.join("ivy-rewrite").join("ivy-rewrite-Q4_K_M.gguf"), false).expect("rewrite model");
        let write = |tone| { let t = Instant::now(); r.write(tone, &talk, &|| false).expect("text"); t.elapsed().as_millis() };
        for i in 0..6 {
            println!("both loaded, round {i}: speech {} ms, Grammar {} ms | {:?}", hear(), write(Tone::Grammar), used());
        }
        println!("resting 6 s, then again");
        std::thread::sleep(Duration::from_secs(6));
        println!("both loaded, after a rest: speech {} ms, Grammar {} ms", hear(), write(Tone::Grammar));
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
