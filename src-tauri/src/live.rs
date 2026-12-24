//! Live transcription: Ivy reads the audio while the speaker is still talking, so the wait after the
//! hotkey is released covers only the last few seconds plus a check of a draft, not the whole recording.
//!
//! Three parts, none of which changes the model or what it writes:
//! 1. **Audio read during speech.** Qwen3-ASR's encoder works on independent 8 s windows (llama.cpp `qwen3a`,
//!    n_window_infer = 800 mel frames), and the prompt puts the audio before the text. Each finished 8 s window is
//!    encoded and fed into the model's memory (KV cache) right away, through the same per-chunk calls
//!    `transcribe` makes. Two things look at the whole recording: Ivy's quiet-microphone gain
//!    (`audio::normalize_gain`) and the encoder's loudness reference (the clip-wide log-mel maximum). Both are
//!    frozen when the first window is read and never cause a re-read: a louder voice later (shouting, laughing)
//!    only lowers the gain from the window where it starts, just enough not to clip (`window_gains`). Re-reading
//!    every window because the speaker got louder made a shouted minute slower than no live reading at all
//!    (Yash, 2026-11-03). `IVY_LIVE_TOL_MEL` still turns the old mel check back on for tests.
//! 2. **Draft while talking.** In a scratch copy of the memory (sequence 1), the model writes a draft of what it
//!    has heard so far.
//! 3. **Check the draft at the end.** After release, the model checks the draft several tokens per pass
//!    (batched, like reading the prompt) and keeps only the tokens that are its own top choice, writing normally
//!    from the first one it disagrees with. So the text is what greedy decoding writes, self-corrections included.
//!
//! Parts 2 and 3 are off by default (`draft_k`): only the test switch IVY_LIVE_K turns them on.
//!
//! The system prompt (instruction + dictionary) stays in memory between dictations (prefix cache).

use std::ffi::{c_char, CStr, CString};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use llama_cpp_sys_2 as sys;

use crate::audio;
use crate::lite::{format_prompt, LiteEngine, CHUNK_SECS};

const SR: usize = 16_000;
/// One Qwen3-ASR encoder window: 800 mel frames x 160-sample hop = 8 s.
const WINDOW_SAMPLES: usize = 800 * 160;
/// A window's last mel frame reaches 200 samples (half an FFT) past its end; 0.1 s more for safety.
const LOOKAHEAD_SAMPLES: usize = 200 + 1_600;
/// Proposed draft tokens per check (measured on an i7-13620H CPU: checking 8 costs ~2.9 single steps, 16 ~5.4).
pub(crate) const MAX_PROPOSE: usize = 10;
const N_BATCH: i32 = 1024;

/// Where the worker reads the recording so far (16 kHz mono). `None` = the live view can't be trusted.
pub type AudioSource = Box<dyn Fn() -> Option<Vec<f32>> + Send>;

/// What happened in one live dictation, for debug.log and the regression test.
#[derive(Clone, Debug, Default)]
pub struct LiveReport {
    /// 8 s windows read during speech and reused at the end.
    pub windows_reused: usize,
    /// Windows (or the partial last one) read after release.
    pub windows_at_end: usize,
    /// Times the windows were read again during speech because the loudness moved.
    pub restarts: usize,
    pub drafts: usize,
    pub draft_tokens: usize,
    /// Draft tokens offered / kept by the final check.
    pub proposed: usize,
    pub accepted: usize,
    /// Model passes used to write the final text, and its length in tokens.
    pub passes: usize,
    pub out_tokens: usize,
    /// Waiting for the background step that was running at release.
    pub wait_ms: u128,
    /// Reading the rest of the audio after release / writing the text.
    pub read_ms: u128,
    pub write_ms: u128,
    /// Why the windows read during speech were not used (empty = they were).
    pub note: String,
}

/// Largest change of the log-mel maximum (log10 units) that still reuses the windows. Default: any. The maximum
/// only sets the floor quiet bins are clamped to (max - 8), so a louder voice later barely matters to the model.
fn mel_tolerance() -> f64 {
    std::env::var("IVY_LIVE_TOL_MEL").ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(f64::INFINITY)
}

/// A window whose peak would pass this after the gain gets its own, lower gain (normalized to 0.7 like the rest).
const CLIP_GUARD: f32 = 0.95;

/// The quiet-microphone gain of every 8 s window in `samples`: the windows already read keep theirs (`fixed`);
/// the first is `normalize_gain` of the audio so far; each later one keeps the one before, unless the speaker got
/// so much louder that it would clip, then it gets 0.7 / its own peak. The gain never goes back up.
fn window_gains(samples: &[f32], fixed: &[Option<f32>]) -> Vec<Option<f32>> {
    let mode = gain_mode();
    let n = samples.len().div_ceil(WINDOW_SAMPLES).max(1);
    if mode == "none" {
        return vec![None; n];
    }
    let mut gains = fixed.to_vec();
    if gains.is_empty() {
        // "head": the first gain leaves room for a louder voice later (peak 0.5 instead of 0.7).
        let first = audio::normalize_gain(samples).map(|g| if mode == "head" { g * 0.5 / 0.7 } else { g });
        gains.push(first);
    }
    let steps = !matches!(mode.as_str(), "frozen" | "soft");
    while gains.len() < n {
        let k = gains.len();
        let next = gains[k - 1].map(|g| {
            let window = &samples[k * WINDOW_SAMPLES..((k + 1) * WINDOW_SAMPLES).min(samples.len())];
            let peak = window.iter().fold(0.0_f32, |m, &s| m.max(s.abs()));
            if steps && peak * g > CLIP_GUARD { 0.7 / peak } else { g }
        });
        gains.push(next);
    }
    gains
}

/// Test switch for the gain method (IVY_LIVE_GAIN): step-soft (default, won the 2026-11-03 shout test), step, frozen, soft, head, none.
fn gain_mode() -> String {
    std::env::var("IVY_LIVE_GAIN").unwrap_or_else(|_| "step-soft".into())
}

/// Soft limiter: unchanged up to 0.7, then bends smoothly toward 1.0 instead of clipping.
fn soft_limit(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.7 { x } else { x.signum() * (0.7 + 0.3 * ((a - 0.7) / 0.3).tanh()) }
}

/// `samples` with each window's gain (`window_gains`) applied, clamped like `audio::apply_gain`.
fn apply_window_gains(samples: &[f32], gains: &[Option<f32>]) -> Vec<f32> {
    let soft = matches!(gain_mode().as_str(), "soft" | "step-soft");
    samples
        .iter()
        .enumerate()
        .map(|(i, &s)| match gains[(i / WINDOW_SAMPLES).min(gains.len() - 1)] {
            None => s,
            Some(g) if soft => soft_limit(s * g),
            Some(g) => (s * g).clamp(-1.0, 1.0),
        })
        .collect()
}

fn mel_close(frozen: f64, actual: f64, tol: f64) -> bool {
    if tol == 0.0 {
        actual == frozen
    } else {
        (actual - frozen).abs() <= tol
    }
}

/// Number of complete 8 s windows in `n` samples whose encoding can't change as more audio arrives.
fn complete_windows(n: usize) -> usize {
    if n < LOOKAHEAD_SAMPLES {
        return 0;
    }
    (n - LOOKAHEAD_SAMPLES) / WINDOW_SAMPLES
}

struct Pin;
impl Pin {
    fn set(value: Option<f64>) -> Pin {
        unsafe { sys::mtmd_ivy_pin_mel_max(value.is_some(), value.unwrap_or(0.0)) };
        Pin
    }
}
impl Drop for Pin {
    fn drop(&mut self) {
        unsafe { sys::mtmd_ivy_pin_mel_max(false, 0.0) };
    }
}

/// mtmd's tokenized prompt: [system text, audio window 0, window 1, ..., closing text].
struct Chunks(*mut sys::mtmd_input_chunks);
impl Drop for Chunks {
    fn drop(&mut self) {
        unsafe { sys::mtmd_input_chunks_free(self.0) };
    }
}
impl Chunks {
    fn len(&self) -> usize {
        unsafe { sys::mtmd_input_chunks_size(self.0) }
    }
    fn get(&self, i: usize) -> *const sys::mtmd_input_chunk {
        unsafe { sys::mtmd_input_chunks_get(self.0, i) }
    }
    fn is_audio(&self, i: usize) -> bool {
        unsafe { sys::mtmd_input_chunk_get_type(self.get(i)) == sys::MTMD_INPUT_CHUNK_TYPE_AUDIO }
    }
    fn text_tokens(&self, i: usize) -> Vec<i32> {
        let mut n: usize = 0;
        let p = unsafe { sys::mtmd_input_chunk_get_tokens_text(self.get(i), &mut n) };
        if p.is_null() {
            return Vec::new();
        }
        unsafe { std::slice::from_raw_parts(p, n) }.to_vec()
    }
    /// Checks the layout this module relies on.
    fn audio_count(&self) -> Result<usize, String> {
        let n = self.len();
        if n < 3 || self.is_audio(0) || self.is_audio(n - 1) || !(1..n - 1).all(|i| self.is_audio(i)) {
            return Err(format!("unexpected prompt layout ({n} chunks)"));
        }
        Ok(n - 2)
    }
}

fn tokenize(eng: &LiteEngine, dictionary: &[String], samples: &[f32]) -> Result<Chunks, String> {
    let bitmap = unsafe { sys::mtmd_bitmap_init_from_audio(samples.len(), samples.as_ptr()) };
    if bitmap.is_null() {
        return Err("failed to create audio bitmap".into());
    }
    let marker = unsafe {
        let m = sys::mtmd_default_marker();
        if m.is_null() { "<__media__>".to_string() } else { CStr::from_ptr(m).to_str().unwrap_or("<__media__>").to_string() }
    };
    let prompt = CString::new(format_prompt(dictionary, &marker)).map_err(|e| e.to_string())?;
    let input = sys::mtmd_input_text { text: prompt.as_ptr(), text_len: prompt.as_bytes().len(), add_special: false, parse_special: true };
    let chunks = unsafe { sys::mtmd_input_chunks_init() };
    if chunks.is_null() {
        unsafe { sys::mtmd_bitmap_free(bitmap) };
        return Err("failed to init input chunks".into());
    }
    let chunks = Chunks(chunks);
    let mut bitmaps = [bitmap as *const sys::mtmd_bitmap];
    let res = unsafe { sys::mtmd_tokenize(eng.mtmd_ctx, chunks.0, &input, bitmaps.as_mut_ptr(), 1) };
    unsafe { sys::mtmd_bitmap_free(bitmap) };
    if res != 0 {
        return Err(format!("mtmd_tokenize failed with code {res}"));
    }
    Ok(chunks)
}

fn eval_chunk(eng: &LiteEngine, chunks: &Chunks, i: usize, n_past: i32, seq: i32, logits_last: bool) -> Result<i32, String> {
    let mut new_n_past: sys::llama_pos = n_past;
    let r = unsafe { sys::mtmd_helper_eval_chunk_single(eng.mtmd_ctx, eng.lctx, chunks.get(i), n_past, seq, N_BATCH, logits_last, &mut new_n_past) };
    if r != 0 {
        return Err(format!("eval of prompt part {i} failed ({r})"));
    }
    Ok(new_n_past)
}

fn mem(eng: &LiteEngine) -> sys::llama_memory_t {
    unsafe { sys::llama_get_memory(eng.lctx) }
}

fn seq_rm(eng: &LiteEngine, seq: i32, from: i32) {
    unsafe { sys::llama_memory_seq_rm(mem(eng), seq, from, -1) };
}

fn max_new_tokens(n_samples: usize) -> usize {
    (n_samples as f32 / 16000.0 * 6.0) as usize + 64
}

fn is_stop_token(vocab: *const sys::llama_vocab, id: i32) -> bool {
    (unsafe { sys::llama_vocab_is_eog(vocab, id) }) || id == 151645 || id == 151643
}

fn argmax(eng: &LiteEngine, n_vocab: usize, i: i32) -> Option<i32> {
    let logits = unsafe { sys::llama_get_logits_ith(eng.lctx, i) };
    if logits.is_null() {
        return None;
    }
    let s = unsafe { std::slice::from_raw_parts(logits, n_vocab) };
    // Same rule as `LiteEngine::greedy_decode`: strictly greater, so the first of equal logits wins.
    let mut best_id = 0;
    let mut best = f32::NEG_INFINITY;
    for (id, &l) in s.iter().enumerate() {
        if l > best {
            best = l;
            best_id = id as i32;
        }
    }
    Some(best_id)
}

pub(crate) fn tokens_to_text(eng: &LiteEngine, tokens: &[i32]) -> String {
    let vocab = eng.vocab();
    let mut bytes: Vec<u8> = Vec::new();
    for &t in tokens {
        let mut buf = [0u8; 128];
        let n = unsafe { sys::llama_token_to_piece(vocab, t, buf.as_mut_ptr() as *mut c_char, buf.len() as i32, 0, false) };
        if n > 0 {
            bytes.extend_from_slice(&buf[..n as usize]);
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Proposes the draft tokens that should follow `out`, keeping a cursor into the draft.
fn propose(out: &[i32], draft: &[i32], cursor: &mut usize, k: usize) -> Vec<i32> {
    if draft.is_empty() || k == 0 {
        return Vec::new();
    }
    let last = *out.last().unwrap();
    if *cursor < draft.len() && draft[*cursor] == last {
        *cursor += 1;
    } else {
        // Re-align: the longest recent run of what was written (up to 4 tokens) found in the draft,
        // the occurrence closest to where the cursor was.
        let mut found = None;
        for n in (1..=out.len().min(4)).rev() {
            let tail = &out[out.len() - n..];
            let mut best: Option<usize> = None;
            for j in 0..draft.len().saturating_sub(n - 1) {
                if &draft[j..j + n] == tail {
                    let end = j + n;
                    if best.map_or(true, |b: usize| end.abs_diff(*cursor) < b.abs_diff(*cursor)) {
                        best = Some(end);
                    }
                }
            }
            if best.is_some() {
                found = best;
                break;
            }
        }
        match found {
            Some(end) => *cursor = end,
            None => return Vec::new(),
        }
    }
    draft[*cursor..(*cursor + k).min(draft.len())].to_vec()
}

/// IVY_LIVE_K: most draft tokens checked per pass. 0 (default) = no drafts, plain greedy steps. Checking 10 at a time
/// changed 0.95% of the words against 0.13% without, at the same speed (2026-11-03), and every batch size makes the
/// graphics driver build another program on first use (a 9 s clip took 1.9 s instead of 0.4 s, 2026-12-24).
fn draft_k() -> usize {
    std::env::var("IVY_LIVE_K").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(0).min(MAX_PROPOSE)
}

struct Decoded {
    tokens: Vec<i32>,
    proposed: usize,
    accepted: usize,
    passes: usize,
    interrupted: bool,
}

/// Greedy decoding that checks draft tokens several at a time. The model's own choice decides every token, so
/// the text equals plain greedy decoding (up to batched-vs-single floating-point rounding, which the regression
/// test measures). Logits for the first token must be ready (last prompt part evaluated with logits_last).
fn decode_with_draft(
    eng: &LiteEngine,
    seq: i32,
    mut n_past: i32,
    draft: &[i32],
    max_tokens: usize,
    deadline: Instant,
    stop: Option<&AtomicBool>,
    yield_at: Option<Instant>,
) -> Result<Decoded, String> {
    let vocab = eng.vocab();
    let n_vocab = unsafe { sys::llama_n_vocab(vocab) } as usize;
    let mut d = Decoded { tokens: Vec::new(), proposed: 0, accepted: 0, passes: 0, interrupted: false };
    let Some(mut cur) = argmax(eng, n_vocab, -1) else { return Err("no output from the model (GPU lost?)".into()) };
    let batch = unsafe { sys::llama_batch_init((MAX_PROPOSE + 1) as i32, 0, 1) };
    let mut cursor = 0usize;
    let max_k = draft_k();
    let mut k = max_k;
    let result = (|| -> Result<(), String> {
        loop {
            if is_stop_token(vocab, cur) || d.tokens.len() >= max_tokens {
                return Ok(());
            }
            d.tokens.push(cur);
            if d.tokens.len() >= max_tokens {
                return Ok(());
            }
            if Instant::now() > deadline {
                return Err("Lite generation timed out".into());
            }
            if stop.is_some_and(|s| s.load(Ordering::Relaxed)) || yield_at.is_some_and(|t| Instant::now() > t) {
                d.interrupted = true;
                return Ok(());
            }
            let room = max_tokens - d.tokens.len();
            let props = propose(&d.tokens, draft, &mut cursor, k.min(room));
            let n = 1 + props.len();
            unsafe {
                for (i, &tok) in std::iter::once(&cur).chain(props.iter()).enumerate() {
                    *batch.token.add(i) = tok;
                    *batch.pos.add(i) = n_past + i as i32;
                    *batch.n_seq_id.add(i) = 1;
                    *(*batch.seq_id.add(i)).add(0) = seq;
                    *batch.logits.add(i) = 1;
                }
                let mut b = batch;
                b.n_tokens = n as i32;
                if sys::llama_decode(eng.lctx, b) != 0 {
                    return Err("llama_decode failed during generation".into());
                }
            }
            d.passes += 1;
            d.proposed += props.len();
            // The model's choice after `cur`, then after each kept draft token.
            let mut kept = 0;
            let mut next = argmax(eng, n_vocab, 0).ok_or("no logits")?;
            for (i, &p) in props.iter().enumerate() {
                if next != p {
                    break;
                }
                kept += 1;
                d.tokens.push(p);
                next = argmax(eng, n_vocab, (i + 1) as i32).ok_or("no logits")?;
                if d.tokens.len() >= max_tokens {
                    break;
                }
            }
            d.accepted += kept;
            n_past += 1 + kept as i32;
            if kept < props.len() {
                // Forget the rejected draft tokens' memory.
                seq_rm(eng, seq, n_past);
                cursor += kept;
                k = (kept + 2).clamp(2, max_k.max(2)).min(max_k);
            } else {
                cursor += kept;
                k = (k * 2).min(max_k);
            }
            if d.tokens.len() >= max_tokens {
                return Ok(());
            }
            cur = next;
        }
    })();
    unsafe { sys::llama_batch_free(batch) };
    result.map(|_| d)
}

/// An interrupted draft (fresher, but cut short) followed by the rest of the previous draft.
fn merge_draft(fresh: Vec<i32>, old: &[i32]) -> Vec<i32> {
    const N: usize = 3;
    if fresh.len() < N {
        return if old.len() > fresh.len() { old.to_vec() } else { fresh };
    }
    let tail = &fresh[fresh.len() - N..];
    let mut best: Option<usize> = None;
    for j in 0..old.len().saturating_sub(N - 1) {
        if &old[j..j + N] == tail && best.map_or(true, |b: usize| j.abs_diff(fresh.len()) < b.abs_diff(fresh.len())) {
            best = Some(j);
        }
    }
    let mut out = fresh;
    if let Some(j) = best {
        out.extend_from_slice(&old[j + N..]);
    }
    out
}

struct State {
    dictionary: Vec<String>,
    /// The engine's memory epoch this state's KV cache belongs to.
    epoch: u64,
    /// Position after the system prompt (0 = not read yet).
    prefix_n_past: i32,
    /// Position after the system prompt and the windows read so far.
    n_past: i32,
    committed: usize,
    /// Quiet-microphone gain of each window read so far (`window_gains`).
    gains: Vec<Option<f32>>,
    /// Frozen log-mel maximum (`None` = not measured yet).
    mel_max: Option<f64>,
    /// The audio the windows were read from (checked against the final recording).
    read_from: audio::Wiped,
    draft: Vec<i32>,
    last_draft_at: Option<Instant>,
    last_draft_samples: usize,
    last_draft_ms: u128,
    disabled: Option<String>,
    report: LiveReport,
}

impl State {
    fn reset_reading(&mut self) {
        self.n_past = self.prefix_n_past;
        self.committed = 0;
        self.gains.clear();
        self.mel_max = None;
        audio::zeroize_samples(&mut self.read_from.0);
        self.read_from.0.clear();
    }
}

/// Reads the system prompt into memory (or finds it there from the last dictation).
fn ensure_prefix(eng: &LiteEngine, st: &mut State, samples: &[f32]) -> Result<(), String> {
    if st.prefix_n_past > 0 && st.epoch == eng.epoch() {
        return Ok(());
    }
    let chunks = tokenize(eng, &st.dictionary, samples)?;
    chunks.audio_count()?;
    let tokens = chunks.text_tokens(0);
    if let Some(n) = eng.cached_prefix(&tokens) {
        seq_rm(eng, 0, n);
        seq_rm(eng, 1, -1);
        st.prefix_n_past = n;
    } else {
        eng.clear_memory();
        st.prefix_n_past = eval_chunk(eng, &chunks, 0, 0, 0, false)?;
        eng.set_cached_prefix(tokens, st.prefix_n_past);
    }
    st.epoch = eng.epoch();
    st.reset_reading();
    Ok(())
}

/// One unit of background work. Returns whether anything was done.
fn step(eng: &LiteEngine, st: &mut State, samples: &[f32], stop: &AtomicBool) -> Result<bool, String> {
    if st.disabled.is_some() || samples.len() < SR / 2 {
        return Ok(false);
    }
    if samples.len() + WINDOW_SAMPLES > CHUNK_SECS * SR {
        st.disabled = Some("recording too long for live reading".into());
        return Ok(false);
    }
    if st.prefix_n_past == 0 || st.epoch != eng.epoch() {
        ensure_prefix(eng, st, samples)?;
        return Ok(true);
    }
    if st.committed < complete_windows(samples.len()) {
        let gains = window_gains(samples, &st.gains);
        let scaled = audio::Wiped(apply_window_gains(samples, &gains));
        let _pin = Pin::set(st.mel_max);
        let chunks = tokenize(eng, &st.dictionary, &scaled.0)?;
        let actual = unsafe { sys::mtmd_ivy_last_mel_max() };
        let mel = *st.mel_max.get_or_insert(actual);
        if !mel_close(mel, actual, mel_tolerance()) {
            seq_rm(eng, 0, st.prefix_n_past);
            st.reset_reading();
            st.report.restarts += 1;
            return Ok(true);
        }
        let n_audio = chunks.audio_count()?;
        if st.committed >= n_audio {
            return Ok(false);
        }
        st.n_past = eval_chunk(eng, &chunks, 1 + st.committed, st.n_past, 0, false)?;
        st.gains.push(gains[st.committed]);
        st.committed += 1;
        audio::zeroize_samples(&mut st.read_from.0);
        st.read_from.0 = samples.to_vec();
        return Ok(true);
    }
    if draft_k() == 0 {
        return Ok(false);
    }
    let since = st.last_draft_at.map_or(Duration::MAX, |t| t.elapsed());
    let wait = Duration::from_millis((st.last_draft_ms * 3 / 2).max(2_500) as u64);
    if samples.len() >= 3 * SR && samples.len() >= st.last_draft_samples + 2 * SR && since >= wait {
        write_draft(eng, st, samples, stop)?;
        return Ok(true);
    }
    Ok(false)
}

/// Writes a draft of everything heard so far in a scratch copy of the memory (sequence 1).
fn write_draft(eng: &LiteEngine, st: &mut State, samples: &[f32], stop: &AtomicBool) -> Result<(), String> {
    let t = Instant::now();
    seq_rm(eng, 1, -1);
    unsafe { sys::llama_memory_seq_cp(mem(eng), 0, 1, -1, -1) };
    let scaled = audio::Wiped(apply_window_gains(samples, &window_gains(samples, &st.gains)));
    let result = (|| -> Result<(), String> {
        let _pin = Pin::set(st.mel_max);
        let chunks = tokenize(eng, &st.dictionary, &scaled.0)?;
        let n_audio = chunks.audio_count()?;
        let mut n_past = st.n_past;
        for i in 1 + st.committed..=n_audio {
            if stop.load(Ordering::Relaxed) {
                return Ok(());
            }
            n_past = eval_chunk(eng, &chunks, i, n_past, 1, false)?;
        }
        n_past = eval_chunk(eng, &chunks, n_audio + 1, n_past, 1, true)?;
        drop(_pin);
        // Give way when the next 8 s window is ready: reading it has priority over a fresher draft.
        let next_window_at = ((st.committed + 1) * WINDOW_SAMPLES + LOOKAHEAD_SAMPLES).saturating_sub(samples.len());
        let yield_at = Instant::now() + Duration::from_secs_f64(next_window_at as f64 / SR as f64);
        let d = decode_with_draft(eng, 1, n_past, &st.draft, max_new_tokens(samples.len()), Instant::now() + Duration::from_secs(60), Some(stop), Some(yield_at))?;
        st.draft = if d.interrupted { merge_draft(d.tokens, &st.draft) } else { d.tokens };
        st.report.drafts += 1;
        st.report.draft_tokens = st.draft.len();
        Ok(())
    })();
    seq_rm(eng, 1, -1);
    st.last_draft_at = Some(Instant::now());
    st.last_draft_samples = samples.len();
    st.last_draft_ms = t.elapsed().as_millis();
    result
}

struct Shared {
    stop: AtomicBool,
    state: Mutex<State>,
}

/// One dictation being read while the speaker talks. `finish` with the final recording; dropping it cancels.
pub struct LiveSession {
    engine: Arc<LiteEngine>,
    shared: Arc<Shared>,
    worker: Option<std::thread::JoinHandle<()>>,
}

/// Windows 11 runs a background tray app at "Efficiency mode" speed (EcoQoS: E-cores, lowest clock). Ivy is
/// in the background while it transcribes, so it opts out once, when the model loads (IVY_ECOQOS=1 keeps Windows'
/// default). GPU mode needs it too: the CPU hands the GPU every single token. Measured 2026-12-24 on an i7-13620H +
/// RTX 4060: 1.4x slower with EcoQoS, and with other work on the E-cores a 4 s clip wasn't done after 28 s (0.2 s
/// without EcoQoS).
pub(crate) fn opt_out_of_power_throttling() {
    {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            if std::env::var("IVY_ECOQOS").is_ok_and(|v| v == "1") {
                return;
            }
            use windows::Win32::System::Threading::{GetCurrentProcess, ProcessPowerThrottling, SetProcessInformation, PROCESS_POWER_THROTTLING_STATE};
            // Version 1; ControlMask = EXECUTION_SPEED; StateMask = 0 (that throttling off).
            let state = PROCESS_POWER_THROTTLING_STATE { Version: 1, ControlMask: 1, StateMask: 0 };
            let r = unsafe {
                SetProcessInformation(
                    GetCurrentProcess(),
                    ProcessPowerThrottling,
                    &state as *const _ as *const core::ffi::c_void,
                    std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
                )
            };
            if let Err(e) = r {
                log::warn!("Ivy: couldn't opt out of power throttling: {e}");
            }
        });
    }
}

/// The model's work on the graphics card waits for everything that is being drawn. The card rests at its lowest speed
/// while the user talks, so each 8 s window read then held up the overlay (25 pictures a second, for a fifth of a
/// second), and a game or video beside Ivy dropped from 144 to 96 a second. At idle priority neither happens. The model
/// is as fast as before on a free card; next to a busy program 29 s of speech takes 0.6-0.8 s instead of 0.4 s
/// (RTX 4060, 2026-12-24). Only for this process: WebView2 draws the overlay in its own. Does nothing where Windows'
/// "Hardware-accelerated GPU scheduling" is off.
pub(crate) fn let_the_screen_go_first() {
    #[link(name = "gdi32")]
    extern "system" {
        fn D3DKMTSetProcessSchedulingPriorityClass(process: windows::Win32::Foundation::HANDLE, class: i32) -> i32;
    }
    const IDLE: i32 = 0;
    let r = unsafe { D3DKMTSetProcessSchedulingPriorityClass(windows::Win32::System::Threading::GetCurrentProcess(), IDLE) };
    if r != 0 {
        log::warn!("Ivy: couldn't lower its graphics priority: {r:#x}");
    }
}

/// A practice dictation right after the model loads, so the first real one is fast. On a GPU it must be real speech
/// over 8 s, through both the normal and the live path: the graphics driver builds each GPU program on first use (first
/// start on a PC, or after a driver update), and silence stops before the model writes anything, so the user's first
/// dictation paid for it (8.9 s instead of 0.2 s for a 4 s clip, 2026-12-24). The CPU has nothing to build.
pub fn warm_up(engine: &Arc<LiteEngine>) -> Result<(), String> {
    let limit = Duration::from_secs(60);
    if engine.is_cpu_mode {
        return engine.transcribe(&vec![0.0; SR], &[], limit).map(|_| ());
    }
    const CLIP: &[u8] = include_bytes!("../tests/fixtures/sample.wav");
    let mut reader = hound::WavReader::new(std::io::Cursor::new(CLIP)).map_err(|e| e.to_string())?;
    let clip: Vec<f32> = reader.samples::<i16>().map(|s| s.unwrap_or(0) as f32 / i16::MAX as f32).collect();
    let speech = clip.repeat(3);
    engine.transcribe(&speech, &[], limit)?;
    // 8.6 s: a window plus a very short rest, which runs on GPU programs of its own.
    let short = &speech[..SR * 43 / 5];
    let live = short.to_vec();
    LiveSession::start(engine.clone(), Vec::new(), Box::new(move || Some(live.clone()))).finish(short, limit).map(|_| ())
}

impl LiveSession {
    pub fn start(engine: Arc<LiteEngine>, dictionary: Vec<String>, source: AudioSource) -> LiveSession {
        let shared = Arc::new(Shared {
            stop: AtomicBool::new(false),
            state: Mutex::new(State {
                dictionary,
                epoch: 0,
                prefix_n_past: 0,
                n_past: 0,
                committed: 0,
                gains: Vec::new(),
                mel_max: None,
                read_from: audio::Wiped(Vec::new()),
                draft: Vec::new(),
                last_draft_at: None,
                last_draft_samples: 0,
                last_draft_ms: 0,
                disabled: None,
                report: LiveReport::default(),
            }),
        });
        let (eng, sh) = (engine.clone(), shared.clone());
        let worker = std::thread::Builder::new()
            .name("ivy-live".into())
            .spawn(move || {
                while !sh.stop.load(Ordering::Relaxed) {
                    // Nothing more to read: the key was let go (the recorder wipes its buffer just before `finish` is
                    // called) or the live view failed. What was read so far still counts: `finish` checks it against
                    // the final audio. Throwing it away here lost the head start at random (2026-12-24).
                    let Some(samples) = source() else { break };
                    let samples = audio::Wiped(samples);
                    let did = {
                        let _g = eng.inference_lock.lock().unwrap_or_else(|e| e.into_inner());
                        let mut st = sh.state.lock().unwrap_or_else(|e| e.into_inner());
                        match step(&eng, &mut st, &samples.0, &sh.stop) {
                            Ok(d) => d,
                            Err(e) => {
                                log::warn!("Ivy: live reading stopped: {e}");
                                st.disabled = Some(e);
                                false
                            }
                        }
                    };
                    if !did {
                        std::thread::sleep(Duration::from_millis(150));
                    }
                }
            })
            .ok();
        LiveSession { engine, shared, worker }
    }

    fn stop_worker(&mut self) -> u128 {
        let t = Instant::now();
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
        t.elapsed().as_millis()
    }

    /// The text for the finished recording (16 kHz mono, before the quiet-microphone gain).
    /// Whether this session's engine runs on the CPU.
    pub fn is_cpu_mode(&self) -> bool {
        self.engine.is_cpu_mode
    }

    pub fn finish(mut self, final_samples: &[f32], timeout: Duration) -> Result<(String, LiveReport), String> {
        let wait_ms = self.stop_worker();
        let eng = self.engine.clone();
        let deadline = Instant::now() + timeout;
        let _g = eng.inference_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut st = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        let mut report = std::mem::take(&mut st.report);
        report.wait_ms = wait_ms;
        if final_samples.is_empty() {
            return Ok((String::new(), report));
        }
        if final_samples.len() > CHUNK_SECS * SR {
            drop(st);
            drop(_g);
            report.note = "longer than one model pass: normal path".into();
            let normalized = audio::Wiped(audio::normalize_audio(final_samples));
            let text = eng.transcribe(&normalized.0, &self.dictionary_copy(), timeout)?;
            return Ok((text, report));
        }
        let t_read = Instant::now();
        let gain_final = audio::normalize_gain(final_samples);
        let mut reuse = st.disabled.is_none() && st.epoch == eng.epoch() && st.prefix_n_past > 0 && st.committed > 0;
        if !reuse && report.note.is_empty() {
            report.note = st.disabled.clone().unwrap_or_else(|| "no window read during speech".into());
        }
        if reuse {
            let need = (st.committed * WINDOW_SAMPLES + LOOKAHEAD_SAMPLES).min(st.read_from.0.len());
            if final_samples.len() < need || final_samples[..need] != st.read_from.0[..need] {
                reuse = false;
                report.note = "final audio differs from the live audio".into();
            }
        }
        let read = (|| -> Result<(i32, Chunks, usize), String> {
            if reuse {
                let scaled = audio::Wiped(apply_window_gains(final_samples, &window_gains(final_samples, &st.gains)));
                let _pin = Pin::set(st.mel_max);
                let chunks = tokenize(&eng, &st.dictionary, &scaled.0)?;
                let actual = unsafe { sys::mtmd_ivy_last_mel_max() };
                if mel_close(st.mel_max.unwrap_or(actual), actual, mel_tolerance()) {
                    let n_audio = chunks.audio_count()?;
                    let mut n_past = st.n_past;
                    seq_rm(&eng, 1, -1);
                    seq_rm(&eng, 0, n_past);
                    for i in 1 + st.committed..=n_audio {
                        n_past = eval_chunk(&eng, &chunks, i, n_past, 0, false)?;
                    }
                    n_past = eval_chunk(&eng, &chunks, n_audio + 1, n_past, 0, true)?;
                    return Ok((n_past, chunks, n_audio - st.committed));
                }
            }
            Err(String::new())
        })();
        let (n_past, _chunks, at_end) = match read {
            Ok(r) => {
                report.windows_reused = st.committed;
                r
            }
            Err(e) => {
                if !e.is_empty() {
                    report.note = e;
                } else if reuse {
                    report.note = "loudness reference changed at the end".into();
                }
                // Read the whole recording the normal way (the draft still speeds up writing).
                let normalized = audio::Wiped(audio::apply_gain(final_samples, gain_final));
                let chunks = tokenize(&eng, &st.dictionary, &normalized.0)?;
                let n_audio = chunks.audio_count()?;
                let tokens = chunks.text_tokens(0);
                let mut n_past = match eng.cached_prefix(&tokens) {
                    Some(n) => {
                        seq_rm(&eng, 0, n);
                        seq_rm(&eng, 1, -1);
                        n
                    }
                    None => {
                        eng.clear_memory();
                        let n = eval_chunk(&eng, &chunks, 0, 0, 0, false)?;
                        eng.set_cached_prefix(tokens, n);
                        n
                    }
                };
                st.prefix_n_past = n_past;
                st.epoch = eng.epoch();
                for i in 1..=n_audio {
                    n_past = eval_chunk(&eng, &chunks, i, n_past, 0, false)?;
                }
                n_past = eval_chunk(&eng, &chunks, n_audio + 1, n_past, 0, true)?;
                (n_past, chunks, n_audio)
            }
        };
        report.windows_at_end = at_end;
        report.read_ms = t_read.elapsed().as_millis();
        let t_write = Instant::now();
        let d = decode_with_draft(&eng, 0, n_past, &st.draft, max_new_tokens(final_samples.len()), deadline, None, None);
        // Keep only the system prompt in memory for the next dictation.
        seq_rm(&eng, 0, st.prefix_n_past);
        seq_rm(&eng, 1, -1);
        let d = d?;
        report.write_ms = t_write.elapsed().as_millis();
        report.proposed = d.proposed;
        report.accepted = d.accepted;
        report.passes = d.passes;
        report.out_tokens = d.tokens.len();
        let text = tokens_to_text(&eng, &d.tokens);
        let text = text.trim().trim_end_matches("<|im_end|>").trim_end_matches("<|endoftext|>").trim().to_string();
        Ok((text, report))
    }

    fn dictionary_copy(&self) -> Vec<String> {
        self.shared.state.lock().map(|s| s.dictionary.clone()).unwrap_or_default()
    }
}

impl Drop for LiveSession {
    fn drop(&mut self) {
        self.stop_worker();
    }
}

#[cfg(test)]
#[path = "live_tests.rs"]
mod tests;
