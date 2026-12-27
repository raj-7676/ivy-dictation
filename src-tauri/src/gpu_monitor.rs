use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::core::Interface;
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIAdapter3, IDXGIFactory1,
    DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_QUERY_VIDEO_MEMORY_INFO,
};
use windows::Win32::System::Power::GetSystemPowerStatus;

/// Real read of Windows' own power state (`GetSystemPowerStatus`) — true
/// when running on battery with AC unplugged. `ACLineStatus == 0` means
/// offline; `1` means online; `255` means "unknown" (desktops with no
/// battery report this), which must not be treated as "on battery" or a
/// desktop with no battery would wrongly get forced to CPU forever.
pub fn is_on_battery() -> bool {
    if let Some(pc) = crate::pretend::pc() {
        return pc.battery;
    }
    unsafe {
        let mut status = Default::default();
        if GetSystemPowerStatus(&mut status).is_ok() {
            return status.ACLineStatus == 0;
        }
    }
    false
}

static IS_EVICTED: AtomicBool = AtomicBool::new(false);

pub fn is_vram_evicted() -> bool {
    IS_EVICTED.load(Ordering::Relaxed)
}

/// The dedicated GPU (largest VRAM): name, total MB, Ivy's own VRAM use MB, and its LUID as Windows'
/// counter instance names spell it ("luid_0x00000000_0x00012b5c").
fn best_adapter() -> Option<(String, u64, u64, String)> {
    unsafe {
        let factory = CreateDXGIFactory1::<IDXGIFactory1>().ok()?;
        let mut best: Option<(String, u64, u64, String)> = None;
        let mut i = 0;
        while let Ok(adapter) = factory.EnumAdapters1(i) {
            i += 1;
            let Ok(desc) = adapter.GetDesc1() else { continue };
            if (desc.Flags & 2) != 0 {
                continue; // Microsoft Basic Render Driver (software fallback)
            }
            let name = String::from_utf16_lossy(&desc.Description).trim_matches('\0').to_string();
            let total_mb = (desc.DedicatedVideoMemory / (1024 * 1024)) as u64;
            let mut used_mb = 0u64;
            if let Ok(adapter3) = adapter.cast::<IDXGIAdapter3>() {
                let mut mem = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
                if adapter3.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut mem).is_ok() {
                    used_mb = mem.CurrentUsage / (1024 * 1024);
                }
            }
            let luid = format!("luid_0x{:08x}_0x{:08x}", desc.AdapterLuid.HighPart as u32, desc.AdapterLuid.LowPart);
            if best.as_ref().is_none_or(|b| total_mb > b.1) {
                best = Some((name, total_mb, used_mb, luid));
            }
        }
        best
    }
}

/// Graphics memory still free for Ivy on the dedicated GPU, as Windows budgets it. 0: no such GPU.
pub fn free_vram_mb() -> u64 {
    if crate::pretend::pc().is_some() {
        return card_memory().map_or(0, |(used, total)| total.saturating_sub(used));
    }
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else { return 0 };
        (0..)
            .map_while(|i| factory.EnumAdapters1(i).ok())
            .filter_map(|a| a.cast::<IDXGIAdapter3>().ok())
            .filter_map(|a| {
                let dedicated = a.GetDesc1().ok()?.DedicatedVideoMemory as u64;
                let mut mem = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
                a.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut mem).ok()?;
                // A processor's built-in graphics has a big "budget" of ordinary memory and is no faster.
                (dedicated > 1 << 30).then(|| mem.Budget.saturating_sub(mem.CurrentUsage) >> 20)
            })
            .max()
            .unwrap_or(0)
    }
}

/// Ivy's own graphics memory, for the benchmarks.
#[cfg(test)]
pub fn own_vram_mb() -> u64 {
    best_adapter().map_or(0, |a| a.2)
}

/// GPU load the way Task Manager shows it, from Windows' "GPU Engine" counter (NVIDIA, AMD and Intel all
/// report it): per engine, the utilisation of every process except Ivy itself is summed, and the busiest
/// engine wins. Ivy's own transcription runs the GPU near 100% for a moment and must not evict itself.
struct GpuLoad(Counter);

/// One of Windows' performance counters, for all its instances.
struct Counter {
    query: isize,
    counter: isize,
}

impl Counter {
    fn open(path: windows::core::PCWSTR) -> Option<Self> {
        use windows::Win32::System::Performance::{PdhAddEnglishCounterW, PdhCollectQueryData, PdhOpenQueryW};
        unsafe {
            let mut query = 0isize;
            if PdhOpenQueryW(windows::core::PCWSTR::null(), 0, &mut query) != 0 {
                return None;
            }
            let mut c = Counter { query, counter: 0 };
            if PdhAddEnglishCounterW(query, path, 0, &mut c.counter) != 0 {
                return None; // dropping `c` closes the query
            }
            let _ = PdhCollectQueryData(query); // a rate counter needs a first sample to diff against
            Some(c)
        }
    }

    /// Every instance, in lower case, with its value now; None if the read fails.
    fn read(&self) -> Option<Vec<(String, f64)>> {
        use windows::Win32::System::Performance::{
            PdhCollectQueryData, PdhGetFormattedCounterArrayW, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_MORE_DATA,
        };
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }
            let (mut size, mut count) = (0u32, 0u32);
            if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, None) != PDH_MORE_DATA {
                return None;
            }
            let n = size as usize / std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>() + 1;
            let mut items: Vec<PDH_FMT_COUNTERVALUE_ITEM_W> = Vec::with_capacity(n);
            if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, Some(items.as_mut_ptr())) != 0 {
                return None;
            }
            items.set_len(count as usize);
            let good = items.iter().filter(|i| i.FmtValue.CStatus <= 1);
            Some(good.map(|i| (i.szName.to_string().unwrap_or_default().to_lowercase(), i.FmtValue.Anonymous.doubleValue)).collect())
        }
    }
}

impl GpuLoad {
    fn open() -> Option<Self> {
        Counter::open(windows::core::w!("\\GPU Engine(*)\\Utilization Percentage")).map(GpuLoad)
    }

    /// Load (%) on adapter `luid` from every process except `own_pid`; None if the read fails.
    fn others_percent(&self, luid: &str, own_pid: u32) -> Option<f64> {
        let own = format!("pid_{own_pid}_");
        let mut engines: std::collections::HashMap<String, f64> = Default::default();
        // e.g. "pid_1234_luid_0x00000000_0x00012b5c_phys_0_eng_0_engtype_3d"
        for (name, load) in self.0.read()?.iter().filter(|(n, _)| !n.starts_with(&own) && n.contains(luid)) {
            let engine = name.split_once("_phys_").map_or(name.as_str(), |(_, e)| e).to_string();
            *engines.entry(engine).or_default() += load;
        }
        Some(engines.values().fold(0.0_f64, |m, &v| m.max(v)).min(100.0))
    }
}

/// The graphics card's memory in MB and its number in Windows. `None`: no card with memory of its own.
fn card() -> Option<&'static (u64, String)> {
    static CARD: std::sync::OnceLock<Option<(u64, String)>> = std::sync::OnceLock::new();
    CARD.get_or_init(|| best_adapter().filter(|a| a.1 > 1024).map(|a| (a.1, a.3))).as_ref()
}

/// All the memory the graphics card has. 0: no card with memory of its own.
pub fn card_total_mb() -> u64 {
    crate::pretend::pc().map_or_else(|| card().map_or(0, |c| c.0), |pc| (pc.card * 1024.0) as u64)
}

/// Memory of the graphics card in MB, as Task Manager shows it: (used by all programs together, all there is). `None`: no card
/// with memory of its own, or Windows doesn't say. Every brand's driver reports it.
fn card_memory() -> Option<(u64, u64)> {
    static USED: std::sync::Mutex<Option<Counter>> = std::sync::Mutex::new(None);
    if let Some(pc) = crate::pretend::pc() {
        let own = best_adapter().map_or(0, |a| a.2);
        return (pc.card > 0.0).then_some(((pc.card_others * 1024.0) as u64 + own, (pc.card * 1024.0) as u64));
    }
    let (total, luid) = card()?;
    let mut counter = USED.lock().unwrap_or_else(|e| e.into_inner());
    if counter.is_none() {
        *counter = Counter::open(windows::core::w!("\\GPU Adapter Memory(*)\\Dedicated Usage"));
    }
    let used: f64 = counter.as_ref()?.read()?.iter().filter(|(n, _)| n.starts_with(luid.as_str())).map(|(_, bytes)| bytes).sum();
    Some((used as u64 >> 20, *total))
}

/// More than this, in percent, and the card is full.
pub const FULL: u64 = 94;

/// The card's memory in GB: what other programs use, and all there is.
pub fn card_use_gb() -> Option<(f64, f64)> {
    let (used, total) = card_memory()?;
    let own = best_adapter().map_or(0, |a| a.2);
    Some((used.saturating_sub(own) as f64 / 1024.0, total as f64 / 1024.0))
}

/// Whether the card would be more than `percent` full with `more_mb` more on it.
pub fn card_full_with(more_mb: u64, percent: u64) -> bool {
    card_memory().is_some_and(|(used, total)| over(used + more_mb, total, percent))
}

fn over(mb: u64, total: u64, percent: u64) -> bool {
    mb * 100 > total * percent
}

/// Other programs need the card's memory: Ivy leaves the card when it is almost full, before Windows starts moving memory out
/// of it, which makes every program on the card several times slower. It comes back once there is room again. `away`: Ivy has left.
/// `both`: all of Ivy is there.
fn no_room((used, total): (u64, u64), away: bool, both: bool) -> bool {
    over(if away { used + crate::lite::SPEECH_MB } else { used }, total, if both { crate::rewrite::BOTH_FULL } else { FULL })
}

/// Whether the speech model fits on the card beside everything that is on it now, by the same rule. On a card with 4 GB that
/// also draws a desktop it doesn't, and Ivy would leave it again and again.
pub fn speech_fits() -> bool {
    !card_full_with(crate::lite::SPEECH_MB, FULL)
}

impl Drop for Counter {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::System::Performance::PdhCloseQuery(self.query);
        }
    }
}

/// What the monitor tells Ivy.
pub enum Event {
    /// Other programs pushed the GPU past the threshold: unload and dictate on CPU (load %, threshold %).
    GpuBusy(u32, u32),
    /// The GPU has been quiet for a minute after `GpuBusy`: load the model back onto it.
    GpuFree,
    /// The charger was plugged in (false) or pulled out (true): the model moves now, not at the next dictation.
    /// Until then it kept gigabytes on the graphics card, on battery (2026-12-25).
    Power(bool),
}

/// Makes room for games and video work (Yash, 2026-10-06), checked every second. Where Ivy `uses_card`, or wants to test it: OTHER programs keeping
/// it at 80% or more for 2 s, or its memory almost full -> `Event::GpuBusy`, and Ivy stays on the processor until their load is
/// below 65% for a minute. A program that only fills the screen changes nothing: one that needs the card shows in its load, and
/// people dictate into full-screen windows too (Yash, 2026-11-01 and 2026-12-27).
/// `on_event` returns false when it couldn't act (a dictation was running); the monitor then tries again.
pub fn start_gpu_monitor<S, F>(uses_card: S, on_event: F)
where
    S: Fn() -> bool + Send + 'static,
    F: Fn(Event) -> bool + Send + Sync + 'static,
{
    std::thread::Builder::new()
        .name("ivy-gpu-monitor".to_string())
        .spawn(move || {
            {
                let load = GpuLoad::open();
                if load.is_none() {
                    log::warn!("Ivy: GPU load counter unavailable; Ivy can't see when other programs need the card");
                }
                let luid = best_adapter().map(|a| a.3).unwrap_or_default();
                let own_pid = std::process::id();
                let (mut high_samples, mut low_since, mut tight): (u32, Option<Instant>, u32) = (0, None, 0);
                let (mut on_battery, mut power_samples) = (is_on_battery(), 0u32);
                loop {
                    std::thread::sleep(Duration::from_secs(1));
                    // Two reads in a row, so a loose plug doesn't load the model again and again.
                    power_samples = if is_on_battery() != on_battery { power_samples + 1 } else { 0 };
                    if power_samples >= 2 && on_event(Event::Power(!on_battery)) {
                        on_battery = !on_battery;
                        power_samples = 0;
                    }
                    if !uses_card() {
                        IS_EVICTED.store(false, Ordering::Relaxed);
                        continue;
                    }
                    let measured = || load.as_ref().and_then(|l| l.others_percent(&luid, own_pid));
                    let Some(pct) = crate::pretend::pc().map(|pc| pc.load).or_else(measured) else { continue };
                    let threshold = 80.0;
                    // The speed test has a model for Grammar and Formal of its own.
                    let tones = crate::rewrite::is_on_card() || crate::pc_test::doing() == Some((crate::pc_test::Place::Card, crate::pc_test::Job::Tones));
                    let both = tones && crate::lite::loaded().is_some_and(|e| !e.is_cpu_mode);
                    let no_room = card_memory().is_some_and(|m| no_room(m, is_vram_evicted(), both));
                    // The model for Grammar and Formal leaves first. Speech stays, and the two take turns from then on.
                    tight = if both && no_room { tight + 1 } else { 0 };
                    if both && no_room && pct < threshold {
                        if tight >= 2 {
                            log::info!("Ivy: the card is nearly full, so the model for Grammar and Formal leaves it");
                            crate::rewrite::unload();
                        }
                        continue;
                    }
                    if !is_vram_evicted() {
                        high_samples = if pct >= threshold || no_room { high_samples + 1 } else { 0 };
                        if high_samples >= 2 && // 2 s at or above the limit
                             on_event(Event::GpuBusy(pct.round() as u32, threshold as u32)) {
                            log::warn!("Ivy: other programs are using the GPU at {pct:.0}% (limit {threshold:.0}%), card memory full: {no_room}. Dictating on CPU.");
                            IS_EVICTED.store(true, Ordering::Relaxed);
                            high_samples = 0;
                            low_since = None;
                        }
                    } else if !no_room && pct <= threshold - 15.0 {
                        let since = *low_since.get_or_insert_with(Instant::now);
                        // 60 s (Yash, 2026-11-02): a paused game or loading screen drops the load for seconds, not for good.
                        if since.elapsed() >= Duration::from_secs(60) {
                            log::info!("Ivy: GPU load from other programs is down to {pct:.0}%. Using the GPU again.");
                            IS_EVICTED.store(false, Ordering::Relaxed);
                            if on_event(Event::GpuFree) {
                                low_since = None;
                            } else {
                                IS_EVICTED.store(true, Ordering::Relaxed); // a dictation is running: again in a second
                            }
                        }
                    } else {
                        low_since = None;
                    }
                }
            }
        })
        .expect("failed to spawn ivy-gpu-monitor thread");
}

#[cfg(test)]
mod room_tests {
    use super::*;

    #[test]
    fn leaves_a_full_card_and_comes_back_when_there_is_room() {
        // 8 GB: a normal desktop with Ivy stays; a game that fills the card makes Ivy leave until it is closed.
        assert!(!no_room((5900, 8188), false, false));
        assert!(no_room((7800, 8188), false, false));
        assert!(no_room((5200, 8188), true, false));
        assert!(!no_room((900, 8188), true, false));
        // All of Ivy on 8 GB may fill it nearly to the end, but not more.
        assert!(!no_room((7500, 7956), false, true));
        assert!(no_room((7500, 7956), false, false) && no_room((7800, 7956), false, true));
        // 4 GB: Ivy fits if the card has next to nothing else to do, as in most laptops. Beside a desktop it doesn't, and stays away.
        assert!(!no_room((3800, 4096), false, false));
        assert!(!no_room((350, 4096), true, false));
        assert!(no_room((700, 4096), true, false));
    }
}
