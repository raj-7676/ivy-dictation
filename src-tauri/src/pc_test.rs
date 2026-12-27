//! What Ivy's work takes on this very PC: one minute of speech is written on the processor and on the graphics card, then
//! a text is rewritten on both. Settings and the setup show these seconds, and Ivy's advice where to run comes from them
//! (Yash, 2026-12-26: "user should be able to see accurately his own seconds").
//!
//! It runs once, in the background, right after everything that was asked for is downloaded, and again after an update of
//! Ivy or of the graphics driver. A dictation always goes first: the step it interrupts is done again.

use crate::{gpu_monitor, lite, live, model, rewrite};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    /// The processor.
    Chip,
    /// The graphics card.
    Card,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Job {
    Words,
    /// Grammar and Formal.
    Tones,
}

type Step = (Place, Job);

#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
pub struct Each<T> {
    pub chip: T,
    pub card: T,
}

impl<T> Each<T> {
    fn at(&mut self, place: Place) -> &mut T {
        match place {
            Place::Chip => &mut self.chip,
            Place::Card => &mut self.card,
        }
    }
}

#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Times {
    /// Ivy's version, the graphics driver's and the processor's name: anything new and everything is measured again.
    made_for: String,
    /// Slower than with the charger in, so it is measured again once that is there.
    on_battery: bool,
    /// Hardly any memory was free with the speech model in it, or not even enough to try.
    memory_short: bool,
    /// Milliseconds from the end of one minute of speech to its text.
    pub words: Each<Option<u32>>,
    /// Milliseconds from the click on Grammar or Formal to the text of one minute of speech: with the model in memory, and
    /// not there yet.
    pub tones: Each<Option<(u32, u32)>>,
    /// The steps done for `made_for`. One without a number didn't work here.
    done: Vec<Step>,
    /// Steps that ended with an error. There may have been a reason that is gone the next time, so each has a second try.
    failed: Vec<Step>,
    /// The step that is going on, and how often it was begun. Twice and never finished: it takes Ivy down on this PC.
    trying: Option<(Step, u8)>,
}

/// Where Ivy runs. Both: words on the processor, Grammar and Formal on the graphics card.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Choice {
    Both,
    Cpu,
    Card,
}

/// The longest wait for a minute of speech that Ivy still recommends the processor for.
const LONG_WAIT_MS: u32 = 7500;

/// All of Ivy on the card leaves enough of it to other programs from this size on, in MB: 6 GB for speech, 12 GB with Grammar and
/// Formal.
const ROOMY_MB: [u64; 2] = [5600, 11_000];

/// A PC with less than this, in GB, keeps its memory for other programs if the graphics card has some of its own. Windows counts
/// 11.7 of 12.
const LITTLE_RAM: f64 = 11.0;

/// What is best for this PC and for this user (Yash, 2026-12-27: "We have to recommend based on the particular scenario that user
/// have"). `tones`: Grammar and Formal are there and wanted. `card_mb`: the card's own memory, 0 if it has none.
fn advice(t: &Times, tones: bool, card_mb: u64, ram_gb: f64) -> Choice {
    let quicker = |chip: u32, card: u32| card < chip / 10 * 8;
    match (t.words.chip, t.words.card) {
        (Some(chip), Some(card)) if (chip > LONG_WAIT_MS || t.memory_short && card_mb > 0) && quicker(chip, card) => Choice::Card,
        // Speech doesn't work on the processor, or there wasn't even enough memory to try.
        (None, Some(_)) if t.done.contains(&(Place::Chip, Job::Words)) || t.memory_short && card_mb > 0 => Choice::Card,
        (_, None) if t.done.contains(&(Place::Card, Job::Words)) => Choice::Cpu,
        (Some(chip), Some(card)) if quicker(chip, card) && card_mb >= ROOMY_MB[(tones && ram_gb >= LITTLE_RAM) as usize] => Choice::Card,
        _ if !tones => Choice::Cpu,
        _ => match (t.tones.chip, t.tones.card) {
            (Some(chip), Some(card)) if !quicker(chip.0, card.0) => Choice::Cpu,
            _ if rewrite::large_enough(card_mb, false) => Choice::Both,
            _ => Choice::Cpu,
        },
    }
}

/// What is being timed right now, for Settings.
static DOING: Mutex<Option<Step>> = Mutex::new(None);
static TIMES: Mutex<Option<Times>> = Mutex::new(None);
static RUNNING: AtomicBool = AtomicBool::new(false);
/// Asked for while it ran: something has changed (the charger, a game, a pause), so it looks once more at what is missing.
static MORE: AtomicBool = AtomicBool::new(false);
/// It came to its end since Ivy started, with or without numbers: the setup waits no longer than that.
static TRIED: AtomicBool = AtomicBool::new(false);

fn file(app: &tauri::AppHandle) -> std::path::PathBuf {
    crate::settings_path(app).with_file_name("pc-test.json")
}

pub fn times(app: &tauri::AppHandle) -> Times {
    let mut t = TIMES.lock().unwrap_or_else(|e| e.into_inner());
    t.get_or_insert_with(|| std::fs::read_to_string(file(app)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()).clone()
}

fn keep(app: &tauri::AppHandle, t: &Times) {
    *TIMES.lock().unwrap_or_else(|e| e.into_inner()) = Some(t.clone());
    let part = file(app).with_extension("part");
    if let Ok(json) = serde_json::to_string(t) {
        let _ = std::fs::write(&part, json).and_then(|_| crate::replace_file(&part, &file(app)));
    }
}

pub fn doing() -> Option<Step> {
    *DOING.lock().unwrap_or_else(|e| e.into_inner())
}

fn now_doing(step: Option<Step>) {
    *DOING.lock().unwrap_or_else(|e| e.into_inner()) = step;
}

pub fn running() -> bool {
    RUNNING.load(Ordering::SeqCst)
}

/// The card is being tested or still has to be, so Ivy has to know when other programs need it, whatever is chosen.
pub fn needs_card(app: &tauri::AppHandle) -> bool {
    running() || lite::has_card() && !times(app).done.contains(&(Place::Card, Job::Words))
}

pub fn tried() -> bool {
    TRIED.load(Ordering::SeqCst)
}

/// Ivy is being closed: the step that is going on didn't take it down.
pub fn leaving(app: &tauri::AppHandle) {
    let mut t = times(app);
    if running() && t.trying.take().is_some() {
        keep(app, &t);
    }
}

pub fn recommended(app: &tauri::AppHandle) -> Choice {
    if lite::has_card() { advice(&times(app), crate::rewrites(app), gpu_monitor::card_total_mb(), lite::ram_use_gb().1) } else { Choice::Cpu }
}

/// Measures what isn't known yet, or everything `again`, on a thread of its own, then calls `after`.
pub fn run(app: &tauri::AppHandle, again: bool, after: impl FnOnce() + Send + 'static) {
    if RUNNING.swap(true, Ordering::SeqCst) {
        MORE.store(true, Ordering::SeqCst);
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let made_for = format!("{} | {} | {}", env!("CARGO_PKG_VERSION"), crate::driver_at_start(), std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_default());
        let battery = gpu_monitor::is_on_battery();
        let mut t = times(&app);
        // The old numbers stay until there are new ones.
        if again || t.made_for != made_for || t.on_battery && !battery {
            let failed = if t.made_for == made_for { std::mem::take(&mut t.failed) } else { Vec::new() };
            t = Times { made_for, on_battery: battery, done: Vec::new(), failed, trying: None, ..t };
        }
        let before = t.done.len();
        rewrite::unload(); // from the last use of Grammar or Formal; the card may have no room for speech beside it
        for step in [(Place::Chip, Job::Words), (Place::Card, Job::Words), (Place::Card, Job::Tones), (Place::Chip, Job::Tones)] {
            if t.done.contains(&step) {
                continue;
            }
            while model::REWRITE.is_coming() {
                std::thread::sleep(Duration::from_millis(500));
            }
            if possible(&app, step) {
                measure(&app, &mut t, step);
            }
        }
        now_doing(None);
        if t.done.len() != before {
            crate::debug_log(&app, &format!("this PC: words {:?} ms, Grammar and Formal {:?} ms, short of memory: {}, on battery: {}. Ivy recommends {:?}", t.words, t.tones, t.memory_short, t.on_battery, recommended(&app)));
        }
        RUNNING.store(false, Ordering::SeqCst);
        if MORE.swap(false, Ordering::SeqCst) {
            return run(&app, false, after);
        }
        TRIED.store(true, Ordering::SeqCst);
        after();
    });
}

/// Whether this can be measured on this PC now. What can't is tried again when the charger comes in, a game has ended, a pause is
/// over, or at the next start.
fn possible(app: &tauri::AppHandle, (place, job): Step) -> bool {
    let on_card = place == Place::Card;
    // After an update of the graphics driver this Ivy's connection to the card is dead. The next one tests (`watch_graphics_driver`).
    !(on_card && (crate::card_is_off().is_some() || crate::driver_at_start() != crate::display_driver_versions()))
        && !crate::is_paused()
        && (job == Job::Words || crate::rewrites(app) && (!on_card || rewrite::card_is_large_enough(false) || crate::can_take_turns(app)))
}

/// One step, begun again as often as a dictation gets in its way.
fn measure(app: &tauri::AppHandle, t: &mut Times, step: Step) {
    let (place, job) = step;
    let begun = t.trying.filter(|(s, _)| *s == step).map_or(0, |(_, n)| n);
    if begun >= 2 {
        crate::debug_log(app, &format!("this PC, {step:?}: Ivy ended twice in it, so it is left out"));
    }
    loop {
        while crate::is_dictating() || model::REWRITE.is_coming() {
            now_doing(None);
            std::thread::sleep(Duration::from_millis(500));
        }
        if !possible(app, step) {
            return;
        }
        now_doing(Some(step));
        wait_for_quiet(Duration::from_secs(10));
        let picks = crate::TONE_PICK.load(Ordering::SeqCst);
        // A pause and a game want the memory back at once, and a time measured beside a game would stand for good.
        let off = || crate::is_paused() || place == Place::Card && crate::card_is_off().is_some();
        let busy = || crate::is_dictating() || model::REWRITE.is_coming() || crate::TONE_PICK.load(Ordering::SeqCst) != picks || off();
        t.trying = Some((step, begun + 1));
        keep(app, t);
        let result = match job {
            _ if begun >= 2 => Err("skipped".to_string()),
            Job::Words => words(app, t, place, &busy).map(|ms| ms.map(|ms| (ms, ms))),
            Job::Tones => {
                let _one = crate::SWAPPING.lock().unwrap_or_else(|e| e.into_inner());
                // Still there from its last use, it would keep speech where it is.
                rewrite::unload();
                // Speech comes back when the test is done, or with the next dictation.
                let left = place == Place::Card && crate::clear_card(app);
                rewrite::IN_TURN.store(left || crate::can_take_turns(app), Ordering::SeqCst);
                let result = rewrite::measure(&crate::rewrite_file(app), place == Place::Card, &busy);
                rewrite::IN_TURN.store(left, Ordering::SeqCst);
                result
            }
        };
        t.trying = None;
        let ms = match result {
            _ if busy() => {
                keep(app, t);
                continue;
            }
            Ok(None) => return keep(app, t), // no room for it now
            Ok(ms) => ms,
            Err(e) => {
                crate::debug_log(app, &format!("this PC, {step:?}: {e}"));
                if begun < 2 && !t.failed.contains(&step) {
                    t.failed.push(step);
                    return keep(app, t);
                }
                None
            }
        };
        match job {
            Job::Words => *t.words.at(place) = ms.map(|ms| ms.0),
            Job::Tones => *t.tones.at(place) = ms,
        }
        t.on_battery |= gpu_monitor::is_on_battery();
        t.done.push(step);
        return keep(app, t);
    }
}

/// Speech on `place`, with the model that is loaded, or with a second one just for this.
fn words(app: &tauri::AppHandle, t: &mut Times, place: Place, busy: &dyn Fn() -> bool) -> Result<Option<u32>, String> {
    let on_card = place == Place::Card;
    let engine = match lite::loaded().filter(|e| e.is_cpu_mode != on_card) {
        Some(e) => e,
        None => {
            // A card with memory of its own needs room there, and next to nothing of the PC's: a PC that is short of memory is
            // the very one that should know its card. Graphics inside the processor use the PC's.
            let own = on_card && gpu_monitor::card_total_mb() > 0;
            let card_full = own && (gpu_monitor::free_vram_mb() < lite::SPEECH_MB || !gpu_monitor::speech_fits());
            if card_full || lite::free_memory_gb() < if own { 1.0 } else { 4.0 } {
                t.memory_short |= !on_card;
                return Ok(None);
            }
            let e = std::sync::Arc::new(lite::LiteEngine::load(&crate::models_dir(app), !on_card)?);
            live::warm_up(&e)?;
            e
        }
    };
    if !on_card {
        t.memory_short = lite::free_memory_gb() < 2.0;
    }
    live::minute(&engine, busy)
}

/// Returns once other programs leave the processor mostly alone for a second, or after `limit`: right after signing in to
/// Windows, everything is slow.
fn wait_for_quiet(limit: Duration) {
    use windows::Win32::{Foundation::FILETIME, System::Threading::GetSystemTimes};
    let now = || {
        let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
        let n = |t: FILETIME| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64;
        Some((n(idle), n(kernel) + n(user))) // Windows counts idle time as kernel time too
    };
    let start = Instant::now();
    while start.elapsed() < limit {
        let Some(a) = now() else { return };
        std::thread::sleep(Duration::from_secs(1));
        let Some(b) = now() else { return };
        if (b.0 - a.0) * 100 >= (b.1 - a.1) * 75 {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recommends_the_quickest_place_that_leaves_the_card_free() {
        let t = |chip, card, tones: Option<(u32, u32)>| Times {
            words: Each { chip, card },
            tones: Each { chip: tones.map(|t| (t.0, 9000)), card: tones.map(|t| (t.1, 9000)) },
            ..Times::default()
        };
        // Nothing measured yet. A good processor, with and without a card that is large enough. A slow one beside a card.
        assert_eq!(advice(&t(None, None, None), true, 7956, 16.0), Choice::Both);
        assert_eq!(advice(&t(Some(3800), Some(1000), None), true, 7956, 16.0), Choice::Both);
        // A large card has room for all of it.
        assert_eq!(advice(&t(Some(3800), Some(1000), Some((6000, 1400))), true, 12_044, 16.0), Choice::Card);
        // Little RAM, but a card with memory of its own.
        assert_eq!(advice(&t(Some(3800), Some(1000), Some((6000, 1400))), true, 7956, 7.8), Choice::Card);
        assert_eq!(advice(&t(Some(3800), Some(1000), Some((6000, 1400))), true, 3964, 7.8), Choice::Cpu);
        // 12 GB, as Windows counts them, are not little.
        assert_eq!(advice(&t(Some(3800), Some(1000), Some((6000, 1400))), true, 7956, 11.7), Choice::Both);
        // Only speech to text: the card, from 6 GB on. Not a small one, not one without memory of its own, not one that is no quicker.
        assert_eq!([12_044, 7956, 5996, 3964, 0].map(|mb| advice(&t(Some(3800), Some(1000), None), false, mb, 16.0)), [Choice::Card, Choice::Card, Choice::Card, Choice::Cpu, Choice::Cpu]);
        assert_eq!(advice(&t(Some(3800), Some(3500), None), false, 7956, 16.0), Choice::Cpu);
        assert_eq!(advice(&t(Some(12_000), Some(1000), None), false, 3964, 16.0), Choice::Card);
        assert_eq!(advice(&t(Some(3800), Some(1000), None), true, 3964, 16.0), Choice::Cpu);
        assert_eq!(advice(&t(Some(12_000), Some(1000), None), true, 7956, 16.0), Choice::Card);
        // Short of memory: a card with some of its own helps, graphics inside the processor use the same.
        let short = Times { memory_short: true, ..t(Some(3800), Some(1000), None) };
        assert_eq!([7956, 0].map(|mb| advice(&short, true, mb, 16.0)), [Choice::Card, Choice::Cpu]);
        assert_eq!(advice(&Times { memory_short: true, ..t(None, Some(1000), None) }, true, 7956, 16.0), Choice::Card);
        // Built-in graphics that is no quicker than the slow processor, and a card that rewrites no quicker.
        assert_eq!(advice(&t(Some(12_000), Some(11_000), None), true, 3964, 16.0), Choice::Cpu);
        assert_eq!(advice(&t(Some(3800), Some(3000), Some((6000, 7000))), true, 7956, 16.0), Choice::Cpu);
        // The card doesn't work with Ivy, or the processor doesn't.
        let failed = |place, chip, card| Times { done: vec![(place, Job::Words)], ..t(chip, card, None) };
        assert_eq!(advice(&failed(Place::Card, Some(12_000), None), true, 7956, 16.0), Choice::Cpu);
        assert_eq!(advice(&failed(Place::Chip, None, Some(1000)), true, 7956, 16.0), Choice::Card);
    }

    /// How true the number of the test is: `minute` beside the same minute at speaking speed.
    /// `IVY_MODELS_DIR=<folder> [IVY_REG_GPU=1] cargo test --lib --release minute_is_true -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn minute_is_true() {
        let models = std::path::PathBuf::from(std::env::var("IVY_MODELS_DIR").expect("IVY_MODELS_DIR"));
        let engine = std::sync::Arc::new(lite::LiteEngine::load(&models, std::env::var_os("IVY_REG_GPU").is_none()).unwrap());
        println!("{}", live::warm_up(&engine).unwrap());
        for _ in 0..2 {
            let t = Instant::now();
            println!("minute {:?} ms, took {:.0} s", live::minute(&engine, &|| false), t.elapsed().as_secs_f32());
        }
    }
}
