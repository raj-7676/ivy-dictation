//! IVY_PRETEND_PC=<file>: Ivy works as on another PC, to try every kind of PC on one (lab: magnet/pcs.py). The file holds six
//! numbers and is read again every time, so the PC can change while Ivy runs: RAM in GB, what other programs use of it, the
//! graphics card's memory in GB (0: no card), what other programs use of that, how busy they keep it in percent, and 1 on battery.
//! What Ivy itself takes is real.

pub struct Pc {
    pub ram: f64,
    pub ram_others: f64,
    pub card: f64,
    pub card_others: f64,
    pub load: f64,
    pub battery: bool,
}

pub fn pc() -> Option<Pc> {
    static FILE: std::sync::OnceLock<Option<std::ffi::OsString>> = std::sync::OnceLock::new();
    let file = FILE.get_or_init(|| std::env::var_os("IVY_PRETEND_PC")).as_ref()?;
    let n: Vec<f64> = std::fs::read_to_string(file).ok()?.split_whitespace().filter_map(|n| n.parse().ok()).collect();
    let [ram, ram_others, card, card_others, load, battery] = n[..] else { return None };
    Some(Pc { ram, ram_others, card, card_others, load, battery: battery > 0.0 })
}
