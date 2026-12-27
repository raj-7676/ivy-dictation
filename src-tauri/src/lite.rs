use std::ffi::{c_char, CString};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, RwLock, RwLockWriteGuard};
use std::time::{Duration, Instant};

use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::LlamaModel;

use crate::helper::Helper;

static GLOBAL_BACKEND: OnceLock<Arc<LlamaBackend>> = OnceLock::new();

pub(crate) fn get_or_init_backend() -> Result<Arc<LlamaBackend>, String> {
    if let Some(backend) = GLOBAL_BACKEND.get() {
        return Ok(backend.clone());
    }
    share_the_card();
    let backend = Arc::new(LlamaBackend::init().map_err(|e| format!("llama backend init failed: {e}"))?);
    let _ = GLOBAL_BACKEND.set(backend.clone());
    Ok(GLOBAL_BACKEND.get().unwrap().clone())
}

/// llama.cpp asks for graphics memory in blocks of 1 GB. With the speech and the rewrite model both loaded, the driver
/// put one of those blocks in ordinary memory although the card had 1.2 GB free, and every rewrite took 2.5 s instead
/// of 0.27 s (RTX 4060 8 GB, 2026-12-24). And while a block is being taken the whole screen stands still: 60 to 270 ms
/// for each 256 MB, one late picture or none with 16 MB.
/// The other two settings let other programs onto a slow card in between (`ggml_vk_pace` in ggml-vulkan.cpp): at most two
/// pieces of work waiting there, and one at a time in passes over 20 ms. A page beside Ivy on an Intel UHD chip went from
/// 77 to 125 pictures a second, its longest stop from 195 to 36 ms; Ivy alone takes 7% longer there and no longer on an
/// RTX 4060 (2026-12-25).
/// And memory the processor can't see is taken, given back and filled faster: a 2.7 GB model was ready in 1.5 s instead
/// of 3.1 s.
/// llama.cpp reads settings with the C runtime's `getenv`, which doesn't see `std::env::set_var`.
fn share_the_card() {
    extern "C" {
        fn _putenv_s(name: *const c_char, value: *const c_char) -> i32;
    }
    for (name, value) in [
        (c"GGML_VK_SUBALLOCATION_BLOCK_SIZE", c"16777216"),
        (c"GGML_VK_MAX_IN_FLIGHT", c"2"),
        (c"GGML_VK_MAX_BUSY_MS", c"20"),
        (c"GGML_VK_DISABLE_HOST_VISIBLE_VIDMEM", c"1"),
    ] {
        if std::env::var_os(name.to_str().unwrap()).is_none() {
            unsafe { _putenv_s(name.as_ptr(), value.as_ptr()) };
        }
    }
}

/// What the speech model takes on a graphics card.
pub(crate) const SPEECH_MB: u64 = 3450;

const LITE_DIR: &str = "ivy-lite";
const MODEL_NAME: &str = "ivy-lite-Q8_0.gguf";
const MMPROJ_NAME: &str = "mmproj-ivy-lite-f16.gguf";
const HELPER_NAME: &str = "ivy-helper-Q4_K_M.gguf";

pub struct LiteEngine {
    _backend: Arc<LlamaBackend>,
    model: LlamaModel,
    pub(crate) mtmd_ctx: *mut llama_cpp_sys_2::mtmd_context,
    pub(crate) lctx: *mut llama_cpp_sys_2::llama_context,
    /// Guesses words for the model to check. `None`: no file, no room, or no gain on this PC. Then it's one word per pass.
    helper: Mutex<Option<Helper>>,
    pub is_cpu_mode: bool,
    pub(crate) inference_lock: Mutex<()>,
    /// Bumped whenever the model's memory (KV cache) is cleared, so live reading (live.rs) knows its memory is gone.
    epoch: AtomicU64,
    /// The system prompt kept in memory between live dictations: its tokens, its end position, and the epoch.
    prefix_cache: Mutex<Option<(Vec<i32>, i32, u64)>>,
}

unsafe impl Send for LiteEngine {}
unsafe impl Sync for LiteEngine {}

impl Drop for LiteEngine {
    fn drop(&mut self) {
        *self.helper() = None; // it works on `lctx`
        unsafe {
            if !self.lctx.is_null() {
                llama_cpp_sys_2::llama_free(self.lctx);
                self.lctx = std::ptr::null_mut();
            }
            if !self.mtmd_ctx.is_null() {
                llama_cpp_sys_2::mtmd_free(self.mtmd_ctx);
                self.mtmd_ctx = std::ptr::null_mut();
            }
        }
    }
}

/// Processor threads for a model: one per core, at most 8. IVY_THREADS overrides it, to try Ivy as a weaker PC would run it.
pub(crate) fn threads() -> i32 {
    let asked = std::env::var("IVY_THREADS").ok().and_then(|v| v.parse::<i32>().ok()).filter(|&t| t > 0);
    asked.unwrap_or_else(|| std::thread::available_parallelism().map_or(4, |n| n.get() as i32).min(8))
}

/// Whether loading the helper can pay on this PC.
fn helper_pays(is_cpu_mode: bool) -> bool {
    extern "C" {
        fn ggml_ivy_vnni() -> i32; // vendor/llama-cpp-sys-2/llama.cpp/ggml/src/ggml-cpu/arch/x86/repack.cpp
    }
    // Checking several words at once is cheap on a processor only with VNNI instructions (Intel since 2021, AMD since Zen 4).
    !is_cpu_mode || unsafe { ggml_ivy_vnni() } != 0
}

/// How often the helper was tried on the card, or on the processor, and was no use there. Once, another program may have been in
/// the way. After the second time engines are loaded without it.
static NO_HELPER: [AtomicU8; 2] = [AtomicU8::new(0), AtomicU8::new(0)];

/// What `keep_helper_if_good` in live.rs found out. A helper that changed the text is never tried again.
pub(crate) fn helper_paid(is_cpu_mode: bool, paid: bool, same_text: bool) {
    let times = &NO_HELPER[is_cpu_mode as usize];
    times.store(if paid { 0 } else if same_text { times.load(Ordering::Relaxed) + 1 } else { 2 }, Ordering::Relaxed);
}

type CachedEngine = (bool, Arc<LiteEngine>);
static ENGINE: RwLock<Option<CachedEngine>> = RwLock::new(None);

/// Also after a crash while a model was loading: a lock that stays "poisoned" would end every dictation until Ivy restarts.
fn engine_lock() -> RwLockWriteGuard<'static, Option<CachedEngine>> {
    ENGINE.write().unwrap_or_else(|e| e.into_inner())
}

pub fn unload_engine() {
    if engine_lock().take().is_some() {
        log::info!("Ivy: Unloading Lite engine from memory");
    }
}

/// Takes the engine out of memory and returns when its memory is free. Whoever still works with it lets go first.
pub fn make_way() {
    let Some((_, old)) = engine_lock().take() else { return };
    let t = Instant::now();
    while Arc::strong_count(&old) > 1 && t.elapsed() < Duration::from_secs(4) {
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Whether llama.cpp found graphics it can work with: a card or a chip inside the processor, of any brand.
pub fn has_card() -> bool {
    static CARD: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if crate::pretend::pc().is_some_and(|pc| pc.card == 0.0) {
        return false;
    }
    *CARD.get_or_init(|| {
        use llama_cpp_2::LlamaBackendDeviceType::{Gpu, IntegratedGpu};
        get_or_init_backend().is_ok() && llama_cpp_2::list_llama_ggml_backend_devices().iter().any(|d| matches!(d.device_type, Gpu | IntegratedGpu))
    })
}

/// The engine in use, whichever device it is on. Waits while one is loading.
pub fn loaded() -> Option<Arc<LiteEngine>> {
    ENGINE.read().unwrap_or_else(|e| e.into_inner()).as_ref().map(|(_, e)| e.clone())
}

/// Whether one is ready, without waiting for one that is loading.
pub fn is_there() -> bool {
    ENGINE.try_read().is_ok_and(|e| e.is_some())
}

/// Moves to the device `cpu` asks for (charger out or in, or the switch in Settings). The engine in use stays in use until
/// the new one is loaded and `ready` has run: a dictation in those 3 to 4 seconds doesn't wait. Only where memory is short
/// the old one goes first. Returns the new engine, or `None` if there was nothing to do.
pub fn move_engine(models_dir: &Path, cpu: impl Fn() -> bool, ready: impl Fn(&Arc<LiteEngine>)) -> Result<Option<Arc<LiteEngine>>, String> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        let is_cpu_mode = cpu();
        if loaded().is_some_and(|e| e.is_cpu_mode == is_cpu_mode) {
            return Ok(None);
        }
        if free_memory_gb() < 6.0 {
            unload_engine();
        }
        let new = Arc::new(LiteEngine::load(models_dir, is_cpu_mode)?);
        ready(&new);
        // The charger may have moved again meanwhile.
        if cpu() == is_cpu_mode {
            let old = engine_lock().replace((is_cpu_mode, new.clone()));
            // Freeing it takes 0.35 s, which would fall on the dictation that still uses it if that one let go last.
            std::thread::spawn(move || {
                while old.as_ref().is_some_and(|(_, e)| Arc::strong_count(e) > 1) {
                    std::thread::sleep(Duration::from_millis(100));
                }
            });
            return Ok(Some(new));
        }
    }
}

const GB: f64 = (1u64 << 30) as f64;

/// The PC's memory in GB: free right now, and all there is.
fn memory_gb() -> (f64, f64) {
    if let Some(pc) = crate::pretend::pc() {
        return ((pc.ram - pc.ram_others - own_gb()).max(0.0), pc.ram);
    }
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    match unsafe { GlobalMemoryStatusEx(&mut m) } {
        Ok(()) => (m.ullAvailPhys as f64 / GB, m.ullTotalPhys as f64 / GB),
        Err(_) => (0.0, 0.0),
    }
}

/// Memory of the PC that is free right now. A second engine needs about 3 GB, or 4 on a graphics chip that shares it.
pub(crate) fn free_memory_gb() -> f64 {
    memory_gb().0
}

/// Ivy's own part of the PC's memory in GB, without its window.
fn own_gb() -> f64 {
    use windows::Win32::System::{ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS}, Threading::GetCurrentProcess};
    let mut own = PROCESS_MEMORY_COUNTERS { cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32, ..Default::default() };
    let _ = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut own, own.cb) };
    own.WorkingSetSize as f64 / GB
}

/// The PC's memory in GB: what other programs use, and all there is.
pub(crate) fn ram_use_gb() -> (f64, f64) {
    let (free, all) = memory_gb();
    ((all - free - own_gb()).max(0.0), all)
}

pub fn engine(models_dir: &Path, is_cpu_mode: bool) -> Result<Arc<LiteEngine>, String> {
    if let Some(e) = loaded().filter(|e| e.is_cpu_mode == is_cpu_mode) {
        return Ok(e);
    }
    let mut lock = engine_lock();
    if let Some((_, e)) = lock.as_ref().filter(|(cpu, _)| *cpu == is_cpu_mode) {
        return Ok(e.clone());
    }
    let new = Arc::new(LiteEngine::load(models_dir, is_cpu_mode)?);
    *lock = Some((is_cpu_mode, new.clone()));
    Ok(new)
}

fn clear_kv_cache(lctx: *mut llama_cpp_sys_2::llama_context) {
    unsafe {
        let mem = llama_cpp_sys_2::llama_get_memory(lctx);
        llama_cpp_sys_2::llama_memory_clear(mem, true);
    }
}

/// Letters of the user's own words that the model is told about, the newest words first. With more, the prompt and two minutes of
/// speech don't fit into its memory together, and nothing was written at all. Ivy itself corrects by the whole list afterwards.
const TOLD_LETTERS: usize = 3000;

pub fn instruction(dictionary: &[String]) -> String {
    let mut letters = 0;
    let told = dictionary.iter().rev().take_while(|w| { letters += w.len() + 2; letters <= TOLD_LETTERS }).count();
    let dictionary = &dictionary[dictionary.len() - told..];
    let base = "Write what the speaker means, ready to paste: apply their own corrections, keep every other word.";
    if dictionary.is_empty() {
        base.to_string()
    } else {
        format!("{base} Words that may appear: {}.", dictionary.join(", "))
    }
}

pub fn format_prompt(dictionary: &[String], marker: &str) -> String {
    let inst = instruction(dictionary);
    format!("<|im_start|>system\n{inst}<|im_end|>\n<|im_start|>user\n{marker}<|im_end|>\n<|im_start|>assistant\nlanguage English<asr_text>")
}

/// The user's own words are in every prompt. With many of them (over 1,500 letters), the model gets its former, larger memory:
/// 4,096 words and pieces instead of 3,072, for 112 MB more. 120 s of speech with its text needs about 2,400.
pub static BIG_DICTIONARY: AtomicBool = AtomicBool::new(false);

impl LiteEngine {
    pub fn load(models_dir: &Path, is_cpu_mode: bool) -> Result<Self, String> {
        let lite_path = models_dir.join(LITE_DIR);
        let model_path = lite_path.join(MODEL_NAME);
        let mmproj_path = lite_path.join(MMPROJ_NAME);

        if !model_path.exists() {
            return Err(format!("Lite base model not found: {}", model_path.display()));
        }
        if !mmproj_path.exists() {
            return Err(format!("Lite mmproj not found: {}", mmproj_path.display()));
        }

        crate::live::opt_out_of_power_throttling();
        crate::live::let_the_screen_go_first();
        let backend = get_or_init_backend()?;
        let mparams = LlamaModelParams::default().with_n_gpu_layers(if is_cpu_mode { 0 } else { 99 });
        // With no layers on it, llama.cpp still sent the prompt's large operations to the graphics card
        // (op_offload) and kept a 645 MB compute buffer there in CPU mode (after the GPU-busy switch Task Manager
        // still showed Ivy on the GPU, 2026-11-01). An empty
        // device list keeps CPU mode off the graphics card, as Settings says.
        // The processor works with its own copy of the weights, laid out for it. A mapped file would stay in memory beside that
        // copy: 1.8 GB for nothing here, 2.4 GB in rewrite.rs (2026-12-27).
        let mparams = if is_cpu_mode { mparams.with_devices(&[]).map_err(|e| e.to_string())?.with_use_mmap(false) } else { mparams };
        let model = LlamaModel::load_from_file(&backend, &model_path, &mparams)
            .map_err(|e| format!("Lite model load failed: {e}"))?;

        let raw_model: *mut llama_cpp_sys_2::llama_model = unsafe { std::mem::transmute_copy(&model) };

        let mmproj_cstr = CString::new(mmproj_path.to_str().ok_or("invalid mmproj path")?)
            .map_err(|e| e.to_string())?;

        let threads = threads();
        let mut mtmd_params = unsafe { llama_cpp_sys_2::mtmd_context_params_default() };
        mtmd_params.use_gpu = !is_cpu_mode;
        mtmd_params.print_timings = false;
        mtmd_params.n_threads = threads;
        // The practice run would take work space for 30 s of audio at once (554 MB on a graphics card). Ivy reads 8 s at a
        // time, which needs 148 MB, and without that run the space is measured by the first real piece.
        mtmd_params.warmup = false;

        let mtmd_ctx = unsafe {
            llama_cpp_sys_2::mtmd_init_from_file(mmproj_cstr.as_ptr(), raw_model, mtmd_params)
        };
        if mtmd_ctx.is_null() {
            return Err("failed to initialize mtmd context for Lite".into());
        }

        let mut cparams = unsafe { llama_cpp_sys_2::llama_context_default_params() };
        cparams.n_ctx = if BIG_DICTIONARY.load(Ordering::Relaxed) { 4096 } else { 3072 };
        cparams.n_batch = 1024;
        cparams.n_ubatch = 512;
        // Room for the outputs live.rs reads. The default keeps room for 512 (hundreds of MB of graphics memory), and
        // then the rewrite model doesn't fit beside this one on an 8 GB card.
        cparams.n_outputs_max = (crate::live::MAX_PROPOSE + 1) as u32;
        cparams.n_threads = threads;
        cparams.n_threads_batch = threads;
        // Live reading (live.rs) writes its draft in a second sequence that shares the audio's memory cells.
        // IVY_LEGACY_CTX=1 keeps the released app's single-sequence context (regression baseline).
        if std::env::var("IVY_LEGACY_CTX").map_or(true, |v| v != "1") {
            cparams.n_seq_max = 2;
            cparams.kv_unified = true;
        }

        let lctx = unsafe { llama_cpp_sys_2::llama_new_context_with_model(raw_model, cparams) };
        if lctx.is_null() {
            unsafe { llama_cpp_sys_2::mtmd_free(mtmd_ctx); }
            return Err("failed to initialize llama context for Lite".into());
        }

        // IVY_HELPER: another helper file for tests, or 0 for none.
        let helper = match std::env::var("IVY_HELPER") {
            Ok(v) if v == "0" => None,
            Ok(v) => Some(v.into()),
            Err(_) => Some(lite_path.join(HELPER_NAME)).filter(|p| p.exists()),
        }
        .filter(|_| helper_pays(is_cpu_mode) && NO_HELPER[is_cpu_mode as usize].load(Ordering::Relaxed) < 2)
        .and_then(|p| Helper::load(lctx, &p, threads));

        log::info!(
            "Ivy: Lite engine loaded (is_cpu_mode={}, threads={}, helper={})",
            is_cpu_mode,
            threads,
            helper.is_some()
        );

        Ok(Self {
            _backend: backend,
            model,
            mtmd_ctx,
            lctx,
            helper: Mutex::new(helper),
            is_cpu_mode,
            epoch: AtomicU64::new(1),
            prefix_cache: Mutex::new(None),
            inference_lock: Mutex::new(()),
        })
    }

    pub(crate) fn helper(&self) -> MutexGuard<'_, Option<Helper>> {
        self.helper.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn epoch(&self) -> u64 {
        self.epoch.load(Ordering::SeqCst)
    }

    /// Clears the model's memory (KV cache); live reading and the kept system prompt start over.
    pub(crate) fn clear_memory(&self) {
        clear_kv_cache(self.lctx);
        if let Some(h) = self.helper().as_ref() {
            h.forget();
        }
        self.epoch.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut c) = self.prefix_cache.lock() {
            *c = None;
        }
    }

    /// End position of the system prompt if exactly these tokens are still in memory from earlier.
    pub(crate) fn cached_prefix(&self, tokens: &[i32]) -> Option<i32> {
        let c = self.prefix_cache.lock().ok()?;
        match c.as_ref() {
            Some((t, n, e)) if t.as_slice() == tokens && *e == self.epoch() => Some(*n),
            _ => None,
        }
    }

    pub(crate) fn set_cached_prefix(&self, tokens: Vec<i32>, n_past: i32) {
        if let Ok(mut c) = self.prefix_cache.lock() {
            *c = Some((tokens, n_past, self.epoch()));
        }
    }

    pub(crate) fn vocab(&self) -> *const llama_cpp_sys_2::llama_vocab {
        let raw_model: *mut llama_cpp_sys_2::llama_model = unsafe { std::mem::transmute_copy(&self.model) };
        unsafe { llama_cpp_sys_2::llama_model_get_vocab(raw_model) }
    }

    /// Transcribe 16 kHz mono f32 audio with self-corrections resolved via fine-tuned merged weights.
    pub fn transcribe(
        &self,
        samples_16k_mono: &[f32],
        dictionary: &[String],
        timeout: Duration,
    ) -> Result<String, String> {
        let deadline = Instant::now() + timeout;
        let _guard = self.inference_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut parts = Vec::new();
        let chunks = split_long_audio(samples_16k_mono);
        let several = chunks.len() > 1;
        for chunk in chunks {
            if several && !crate::live::anyone_speaks(chunk, samples_16k_mono) {
                continue;
            }
            let text = match crate::live::transcribe_chunk(self, chunk, dictionary, deadline) {
                // Words in a script that takes many tokens can still be too many; better written without them than not at all.
                // Not for other errors: a graphics card that is gone must not be asked again.
                Err(e) if e == crate::live::NO_ROOM && !dictionary.is_empty() => crate::live::transcribe_chunk(self, chunk, &[], deadline)?,
                text => text?,
            };
            if !text.is_empty() {
                parts.push(text);
            }
        }
        Ok(parts.join(" "))
    }
}

/// Longest piece sent to the model in one pass. 120 s of audio is ~1,560 audio tokens plus up to ~784 output
/// tokens, well inside the 4,096-token context. Ivy allows dictations up to 300 s.
pub const CHUNK_SECS: usize = 120;

/// Where to cut before `limit`: in the middle of this pause, the longest of the 20 s before it and most likely the end of a
/// sentence. Without a real pause, the quietest 100 ms, so that no word is cut.
pub(crate) fn pause_before(samples: &[f32], limit: usize) -> std::ops::Range<usize> {
    const SR: usize = 16_000;
    const WIN: usize = SR / 10;
    let from = limit - 20 * SR;
    if let Some(p) = crate::rulebooks::hallucinations::longest_pause(&samples[from..limit], SR as u32) {
        return from + p.start..from + p.end;
    }
    let loud = |i: usize| samples[i..i + WIN].iter().map(|s| s * s).sum::<f32>();
    let quietest = (from..=limit - WIN).step_by(WIN / 2).map(|i| (loud(i), i)).min_by(|a, b| a.0.total_cmp(&b.0));
    quietest.map_or(limit..limit, |(_, i)| i..i + WIN)
}

pub(crate) fn middle(pause: &std::ops::Range<usize>) -> usize {
    pause.start + pause.len() / 2
}

/// Splits audio longer than `CHUNK_SECS` into pieces, each cut in a pause.
pub fn split_long_audio(samples: &[f32]) -> Vec<&[f32]> {
    let limit = CHUNK_SECS * 16_000;
    let mut out = Vec::new();
    let mut rest = samples;
    while rest.len() > limit {
        let (piece, more) = rest.split_at(middle(&pause_before(rest, limit)));
        out.push(piece);
        rest = more;
    }
    out.push(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::{BufRead, BufReader};
    use std::path::PathBuf;
    use serde::Deserialize;

    #[test]
    fn long_audio_is_cut_in_the_pause() {
        let mut speech = vec![0.3; 130 * 16_000];
        speech[110 * 16_000..111 * 16_000].fill(0.0);
        let parts = split_long_audio(&speech);
        assert_eq!(parts.len(), 2);
        assert!((110 * 16_000..111 * 16_000).contains(&parts[0].len()));
        assert_eq!(parts[0].len() + parts[1].len(), speech.len());
        // The end of a sentence, not the short stop after a word, although that is just as quiet.
        speech[104 * 16_000..104 * 16_000 + 6_000].fill(0.0);
        assert!((110 * 16_000..111 * 16_000).contains(&split_long_audio(&speech)[0].len()));
    }

    /// `IVY_MODELS_DIR=<folder> cargo test --lib --release long_dictionary -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn a_long_dictionary_leaves_room_for_the_speech() {
        let words: Vec<String> = (0..5000).map(|i| format!("Kalvorin{i}")).collect(); // as many as Settings lets in
        let engine = LiteEngine::load(&PathBuf::from(std::env::var("IVY_MODELS_DIR").unwrap()), true).unwrap();
        let sample = read_wav(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sample.wav"));
        let text = engine.transcribe(&sample, &words, Duration::from_secs(60)).unwrap();
        println!("{text}");
        assert_eq!(text, REFERENCE_SAMPLE);
    }

    #[test]
    fn only_the_newest_words_when_there_are_too_many() {
        let words: Vec<String> = (0..5000).map(|i| format!("word{i}")).collect();
        let told = instruction(&words);
        assert!(told.ends_with("word4998, word4999.") && !told.contains("word1000,") && told.len() < TOLD_LETTERS + 200);
    }

    #[test]
    fn instruction_matches_training_prompt_exactly() {
        assert_eq!(
            instruction(&[]),
            "Write what the speaker means, ready to paste: apply their own corrections, keep every other word."
        );
        assert_eq!(
            instruction(&["Ivy".into(), "Tauri".into()]),
            "Write what the speaker means, ready to paste: apply their own corrections, keep every other word. Words that may appear: Ivy, Tauri."
        );
        let prompt = format_prompt(&[], "<__media__>");
        assert_eq!(
            prompt,
            "<|im_start|>system\nWrite what the speaker means, ready to paste: apply their own corrections, keep every other word.<|im_end|>\n<|im_start|>user\n<__media__><|im_end|>\n<|im_start|>assistant\nlanguage English<asr_text>"
        );
    }

    fn read_wav(path: &Path) -> Vec<f32> {
        let mut reader = hound::WavReader::open(path).unwrap_or_else(|e| panic!("failed to open {}: {e}", path.display()));
        let spec = reader.spec();
        assert_eq!(spec.sample_rate, 16000, "expected 16kHz audio: {}", path.display());
        assert_eq!(spec.channels, 1, "expected mono audio: {}", path.display());
        reader.samples::<i16>().map(|s| s.unwrap() as f32 / i16::MAX as f32).collect()
    }

    // What the Windows build (Vulkan and CPU alike) writes for tests/fixtures/sample.wav and real_speech_sample.wav.
    const REFERENCE_SAMPLE: &str = "The quick brown fox jumps over the lazy dog.";
    const REFERENCE_REAL_SPEECH: &str = "Delete requirements.rs, we don't need it anymore.";

    #[derive(Deserialize)]
    struct GoldenItem {
        audio: String,
        expected: String,
        #[allow(dead_code)]
        kind: Option<String>,
        #[allow(dead_code)]
        human_gold: Option<Vec<String>>,
    }

    #[test]
    fn test_lite_golden_set_gpu() {
        let models_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("models");
        let lite_dir = models_dir.join(LITE_DIR);
        let golden_path = lite_dir.join("golden.jsonl");
        if !golden_path.exists() {
            eprintln!("skipping: golden.jsonl not found at {}", golden_path.display());
            return;
        }

        let eng = engine(&models_dir, false).expect("lite engine loads on GPU");
        let file = File::open(&golden_path).expect("open golden.jsonl");
        let reader = BufReader::new(file);

        let mut total = 0;
        let mut matches = 0;
        let mut diffs = Vec::new();

        println!("\n=== RUNNING LITE GOLDEN SET ON GPU ===");
        let t_start = Instant::now();

        for (idx, line) in reader.lines().enumerate() {
            let line = line.expect("read line");
            if line.trim().is_empty() {
                continue;
            }
            let item: GoldenItem = serde_json::from_str(&line).expect("parse json");
            let wav_path = lite_dir.join(&item.audio);
            if !wav_path.exists() {
                eprintln!("skipping clip {}: not found at {}", idx, wav_path.display());
                continue;
            }
            let samples = read_wav(&wav_path);
            let t_clip = Instant::now();
            let result = eng.transcribe(&samples, &[], Duration::from_secs(30)).expect("transcribe");
            let clip_ms = t_clip.elapsed().as_millis();

            total += 1;
            let result_clean = result.trim();
            let expected_clean = item.expected.trim();
            if result_clean == expected_clean {
                matches += 1;
                println!("[{:02}/60] MATCH ({clip_ms}ms): {}", idx + 1, result_clean);
            } else {
                println!("[{:02}/60] DIFF ({clip_ms}ms):\n  GOT:      {}\n  EXPECTED: {}", idx + 1, result_clean, expected_clean);
                diffs.push((idx + 1, result_clean.to_string(), expected_clean.to_string()));
            }
        }

        let total_ms = t_start.elapsed().as_millis();
        println!("============================================================");
        println!("LITE GOLDEN RESULTS: {matches}/{total} matches in {total_ms}ms ({:.1}s)", total_ms as f64 / 1000.0);
        if !diffs.is_empty() {
            println!("Differences ({}):", diffs.len());
            for (idx, got, exp) in &diffs {
                println!("  Clip {idx}:\n    Got:      {got}\n    Expected: {exp}");
            }
        }
        println!("============================================================\n");

        assert!(matches >= 57, "Expected at least 57/60 matches, got {matches}/{total}");
    }

    /// The same speech gives the same text on both backends Ivy ships, Vulkan and CPU (IVY.md §19; a backend can hear differently, as llama.cpp's Voxtral pooling once did). The expected text
    /// is the Windows build's output. Needs the model files:
    /// `IVY_MODELS_DIR=<folder holding ivy-lite/> cargo test --lib model_matches_reference -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn model_matches_reference() {
        let models_dir = std::env::var("IVY_MODELS_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("models"));
        assert!(models_dir.join(LITE_DIR).join(MODEL_NAME).exists(), "no model under {}", models_dir.display());
        let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures");
        let cases = [("sample.wav", REFERENCE_SAMPLE), ("real_speech_sample.wav", REFERENCE_REAL_SPEECH)];
        let devices = llama_cpp_2::list_llama_ggml_backend_devices();
        for d in &devices {
            println!("device: {} {} ({:?}, {} MB)", d.backend, d.description, d.device_type, d.memory_total >> 20);
        }
        // No GPU at all: only the CPU can be checked.
        let has_gpu = devices
            .iter()
            .any(|d| matches!(d.device_type, llama_cpp_2::LlamaBackendDeviceType::Gpu | llama_cpp_2::LlamaBackendDeviceType::IntegratedGpu));
        for cpu in [false, true] {
            if !cpu && !has_gpu {
                println!("No GPU here: only the CPU is checked");
                continue;
            }
            unload_engine();
            let t = Instant::now();
            let eng = engine(&models_dir, cpu).expect("the model loads");
            let backend = if cpu { "CPU" } else { "Vulkan" };
            println!("{backend}: model loaded in {} ms", t.elapsed().as_millis());
            for (file, expected) in cases {
                let samples = read_wav(&fixtures.join(file));
                let t = Instant::now();
                let text = eng.transcribe(&samples, &[], Duration::from_secs(120)).expect("transcribes");
                println!("{backend} {file}: {text:?} in {} ms", t.elapsed().as_millis());
                assert_eq!(text.trim(), expected, "{backend} heard {file} differently");
            }
        }
        unload_engine();
    }

    #[test]
    fn test_task7_quiet_microphones() {
        let quiet_dir = Path::new(r"C:\Users\YASH\Downloads\IVY_decision_lab\para_test\quiet_repro");
        if !quiet_dir.exists() {
            eprintln!("skipping: quiet_repro not found");
            return;
        }
        let models_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("models");
        let eng = engine(&models_dir, false).expect("lite engine loads on GPU");

        println!("\n=== TASK 7: QUIET MICROPHONES TEST (ENGINE = LITE) ===");
        println!("{:<8} {:<12} {:<12} {:<15} {}", "Clip", "Peak Before", "Peak After", "Voiced Secs", "Transcribed Text");
        println!("{:-<80}", "");

        for clip_name in ["q1.wav", "q2.wav", "q3.wav", "q4.wav", "q5.wav"] {
            let wav_path = quiet_dir.join(clip_name);
            if !wav_path.exists() {
                continue;
            }
            let raw_samples = read_wav(&wav_path);
            let peak_before = raw_samples.iter().fold(0.0_f32, |m, &s| m.max(s.abs()));

            // Live pipeline AGC
            let normalized = crate::audio::normalize_audio(&raw_samples);
            let stt_samples = if normalized.is_empty() { &raw_samples } else { &normalized };
            let peak_after = stt_samples.iter().fold(0.0_f32, |m, &s| m.max(s.abs()));

            let (_voiced, voice) = crate::rulebooks::hallucinations::prepare_audio(stt_samples, 16000);
            let raw = eng.transcribe(stt_samples, &[], Duration::from_secs(30)).unwrap_or_default();
            let text = crate::rulebooks::hallucinations::clean_asr_text(&raw, voice);
            println!("{:<8} {:<12.4} {:<12.4} {:<15.2} {}", clip_name, peak_before, peak_after, voice.voiced_secs, text);
            // q2 and q5 may stay empty (the lab gets nothing for them either); q1, q3 and q4 must not
            if ["q1.wav", "q3.wav", "q4.wav"].contains(&clip_name) {
                assert!(!text.is_empty(), "{clip_name} came out empty on a quiet microphone");
            }
        }
        println!("======================================================\n");
    }

    #[test]
    fn test_lite_benchmark_measurements() {
        let models_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("models");
        let lite_dir = models_dir.join(LITE_DIR);
        if !lite_dir.join(MODEL_NAME).exists() || !lite_dir.join(MMPROJ_NAME).exists() {
            eprintln!("skipping: Lite models not present");
            return;
        }

        // any 16 kHz mono speech clip: IVY_BENCH_WAV, else a golden clip (skipped if neither exists)
        let audio_path = std::env::var("IVY_BENCH_WAV").map(PathBuf::from)
            .unwrap_or_else(|_| lite_dir.join("golden/session-1790795120901.wav"));
        if !audio_path.exists() {
            eprintln!("skipping: no benchmark clip (set IVY_BENCH_WAV)");
            return;
        }
        let base_samples = read_wav(&audio_path);

        let make_clip = |secs: usize| -> Vec<f32> {
            let target = secs * 16_000;
            let mut out = Vec::with_capacity(target);
            while out.len() < target {
                let take = (target - out.len()).min(base_samples.len());
                out.extend_from_slice(&base_samples[..take]);
            }
            out
        };

        let clip_5s = make_clip(5);
        let clip_15s = make_clip(15);
        let clip_30s = make_clip(30);

        fn get_mem_mb() -> (u64, u64) {
            {
                use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
                use windows::Win32::System::Threading::GetCurrentProcess;
                unsafe {
                    let mut pmc = PROCESS_MEMORY_COUNTERS::default();
                    pmc.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
                    if GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc, pmc.cb).is_ok() {
                        let cur_mb = (pmc.WorkingSetSize as u64) / (1024 * 1024);
                        let peak_mb = (pmc.PeakWorkingSetSize as u64) / (1024 * 1024);
                        return (cur_mb, peak_mb);
                    }
                }
            }
            (0, 0)
        }

        fn median_ms(mut vals: Vec<u128>) -> u128 {
            vals.sort();
            vals[vals.len() / 2]
        }

        // 1. Lite GPU
        println!("\n>>> Benchmarking Lite GPU (Vulkan)...");
        unload_engine();
        let (_, ram_baseline) = get_mem_mb();
        let vram_baseline = crate::gpu_monitor::own_vram_mb();

        let t0 = Instant::now();
        let lite_gpu = engine(&models_dir, false).expect("load Lite GPU");
        let cold_load_gpu = t0.elapsed().as_millis();
        let vram_post_load = crate::gpu_monitor::own_vram_mb();
        let (_, ram_post_load) = get_mem_mb();
        let lite_gpu_vram = vram_post_load.saturating_sub(vram_baseline);
        let lite_gpu_ram = ram_post_load.saturating_sub(ram_baseline);

        // Warm up
        let _ = lite_gpu.transcribe(&clip_5s, &[], Duration::from_secs(30));

        let mut times_5s = Vec::new();
        for _ in 0..3 {
            let t = Instant::now();
            let _ = lite_gpu.transcribe(&clip_5s, &[], Duration::from_secs(30)).unwrap();
            times_5s.push(t.elapsed().as_millis());
        }
        let med_5s_gpu = median_ms(times_5s);

        let mut times_15s = Vec::new();
        for _ in 0..3 {
            let t = Instant::now();
            let _ = lite_gpu.transcribe(&clip_15s, &[], Duration::from_secs(30)).unwrap();
            times_15s.push(t.elapsed().as_millis());
        }
        let med_15s_gpu = median_ms(times_15s);

        let mut times_30s = Vec::new();
        for _ in 0..3 {
            let t = Instant::now();
            let _ = lite_gpu.transcribe(&clip_30s, &[], Duration::from_secs(30)).unwrap();
            times_30s.push(t.elapsed().as_millis());
        }
        let med_30s_gpu = median_ms(times_30s);

        drop(lite_gpu);
        unload_engine();

        // 2. Lite CPU
        println!("\n>>> Benchmarking Lite CPU...");
        let (_, ram_baseline_cpu) = get_mem_mb();
        let t0 = Instant::now();
        let lite_cpu = engine(&models_dir, true).expect("load Lite CPU");
        let cold_load_cpu = t0.elapsed().as_millis();
        let (_, ram_post_load_cpu) = get_mem_mb();
        let lite_cpu_ram = ram_post_load_cpu.saturating_sub(ram_baseline_cpu);

        // Warm up
        let _ = lite_cpu.transcribe(&clip_5s, &[], Duration::from_secs(30));

        let mut times_5s_cpu = Vec::new();
        for _ in 0..3 {
            let t = Instant::now();
            let _ = lite_cpu.transcribe(&clip_5s, &[], Duration::from_secs(30)).unwrap();
            times_5s_cpu.push(t.elapsed().as_millis());
        }
        let med_5s_cpu = median_ms(times_5s_cpu);

        let mut times_15s_cpu = Vec::new();
        for _ in 0..3 {
            let t = Instant::now();
            let _ = lite_cpu.transcribe(&clip_15s, &[], Duration::from_secs(60)).unwrap();
            times_15s_cpu.push(t.elapsed().as_millis());
        }
        let med_15s_cpu = median_ms(times_15s_cpu);

        let mut times_30s_cpu = Vec::new();
        for _ in 0..3 {
            let t = Instant::now();
            let _ = lite_cpu.transcribe(&clip_30s, &[], Duration::from_secs(90)).unwrap();
            times_30s_cpu.push(t.elapsed().as_millis());
        }
        let med_30s_cpu = median_ms(times_30s_cpu);

        drop(lite_cpu);
        unload_engine();

        println!("\n==================================== LITE BENCHMARK RESULTS ====================================");
        println!("{:<16} {:<14} {:<12} {:<12} {:<12} {:<10} {:<10} {:<10}",
            "Engine", "Backend", "Cold Load", "Peak VRAM", "Peak RAM", "5s med", "15s med", "30s med");
        println!("{:-<96}", "");
        println!("{:<16} {:<14} {:<12} {:<12} {:<12} {:<10.2} {:<10.2} {:<10.2}",
            "Lite (Qwen3)", "GPU (Vulkan)", format!("{} ms", cold_load_gpu), format!("{} MB", lite_gpu_vram), format!("{} MB", lite_gpu_ram),
            med_5s_gpu as f64 / 1000.0, med_15s_gpu as f64 / 1000.0, med_30s_gpu as f64 / 1000.0);
        println!("{:<16} {:<14} {:<12} {:<12} {:<12} {:<10.2} {:<10.2} {:<10.2}",
            "Lite (Qwen3)", "CPU", format!("{} ms", cold_load_cpu), "0 MB", format!("{} MB", lite_cpu_ram),
            med_5s_cpu as f64 / 1000.0, med_15s_cpu as f64 / 1000.0, med_30s_cpu as f64 / 1000.0);
        println!("================================================================================================\n");
    }
}
