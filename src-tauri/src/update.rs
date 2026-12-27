//! "Check for updates" (Yash, 2026-10-08). Ivy goes online for this only when the user presses the button in
//! Settings: one request to GitHub for the latest release, compared with the running version. "Download &
//! install" fetches that release's setup, checks it against the release's SHA256SUMS.txt, and that list against the
//! signature of Ivy's maker (since 0.4.1), starts it in passive mode with /R (it removes the old version but keeps data,
//! model and settings, then reopens Ivy: see installer/installer.nsi) and quits Ivy so the files can be replaced. Nothing
//! ever runs by itself.

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::sync::Arc;
use std::time::Duration;
use tauri::Emitter;

const LATEST: &str = "https://api.github.com/repos/raj-7676/ivy-dictation/releases/latest";
const CURRENT: &str = env!("CARGO_PKG_VERSION");
/// The public half of the key that signs every release's SHA256SUMS.txt (scripts/package-installer.mjs). The other half is only
/// on the maker's own PC. So whoever got into the GitHub account could put files there, but none that Ivy installs, and no
/// older setup under a newer number either, because the list names the version.
const SIGNED_BY: &str = "RWScgo3aotTMowiUab2HdMKJmFfKqGkeZ8iExhfeE88WgqDkED9vSvwu";

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    current: String,
    latest: String,
    newer: bool,
    page: String,
}

fn agent() -> Result<ureq::Agent, String> {
    Ok(ureq::AgentBuilder::new()
        // Windows' own TLS and certificate store, like the model download (model.rs).
        .tls_connector(Arc::new(native_tls::TlsConnector::new().map_err(|e| e.to_string())?))
        .try_proxy_from_env(true)
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(30))
        .user_agent(concat!("Ivy/", env!("CARGO_PKG_VERSION")))
        .build())
}

fn plain(e: ureq::Error) -> String {
    match e {
        ureq::Error::Status(code, _) => format!("GitHub answered {code}"),
        ureq::Error::Transport(_) => "no connection to GitHub".into(),
    }
}

/// "0.2.10" > "0.2.9": numeric parts, a leading "v" ignored. Anything unparsable is never "newer".
pub fn is_newer(latest: &str, current: &str) -> bool {
    let parse = |v: &str| -> Option<Vec<u64>> { v.trim().trim_start_matches('v').split('.').map(|p| p.parse().ok()).collect() };
    match (parse(latest), parse(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

struct Release {
    version: String,
    page: String,
    setup_url: String,
    setup_name: String,
    sums_url: String,
    signature_url: String,
}

fn latest_release() -> Result<Release, String> {
    let body = agent()?
        .get(LATEST)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(plain)?
        .into_string()
        .map_err(|e| e.to_string())?;
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|_| "GitHub sent something unexpected".to_string())?;
    let version = v["tag_name"].as_str().unwrap_or_default().trim_start_matches('v').to_string();
    let setup_name = format!("Ivy_{version}_x64-setup.exe");
    let asset = |name: &str| {
        v["assets"].as_array().into_iter().flatten()
            .find(|a| a["name"].as_str() == Some(name))
            .and_then(|a| a["browser_download_url"].as_str())
            .unwrap_or_default()
            .to_string()
    };
    Ok(Release {
        page: v["html_url"].as_str().unwrap_or("https://github.com/raj-7676/ivy-dictation/releases/latest").to_string(),
        setup_url: asset(&setup_name),
        sums_url: asset("SHA256SUMS.txt"),
        signature_url: asset("SHA256SUMS.txt.minisig"),
        setup_name,
        version,
    })
}

/// The Store build is updated by the Microsoft Store only (its policy, and a setup.exe can't replace a package).
fn store_guard() -> Result<(), String> {
    if crate::store::is_packaged() {
        return Err("Ivy from the Microsoft Store is updated by the Store".into());
    }
    Ok(())
}

/// Whether the holder of the key signed exactly this list.
fn signed(sums: &str, signature: &str) -> Result<(), String> {
    use minisign_verify::{PublicKey, Signature};
    let check = || PublicKey::from_base64(SIGNED_BY)?.verify(sums.as_bytes(), &Signature::decode(signature)?, false);
    check().map_err(|_: minisign_verify::Error| "that release isn't signed by Ivy's maker, so it was not installed".to_string())
}

fn folder() -> std::path::PathBuf {
    std::env::temp_dir().join("Ivy-update")
}

/// At start: the setup of the last update has done its work.
pub fn clean_up() {
    let _ = std::fs::remove_dir_all(folder());
}

#[tauri::command(async)]
pub fn check_for_update() -> Result<UpdateInfo, String> {
    store_guard()?;
    let r = latest_release()?;
    let newer = is_newer(&r.version, CURRENT);
    Ok(UpdateInfo { newer, current: CURRENT.into(), latest: r.version, page: r.page })
}

/// Downloads the newer setup, checks it, starts it and quits Ivy. Progress: `ivy://update-progress` (0-100).
#[tauri::command]
pub async fn install_update(app: tauri::AppHandle) -> Result<(), String> {
    store_guard()?;
    let handle = app.clone();
    let path = tauri::async_runtime::spawn_blocking(move || download_setup(&handle))
        .await
        .map_err(|e| e.to_string())??;
    std::process::Command::new(&path).args(["/P", "/R"]).spawn().map_err(|e| format!("could not start setup: {e}"))?;
    app.exit(0);
    Ok(())
}

fn download_setup(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    let r = latest_release()?;
    if !is_newer(&r.version, CURRENT) {
        return Err("Ivy is already up to date".into());
    }
    if r.setup_url.is_empty() || r.sums_url.is_empty() || r.signature_url.is_empty() {
        return Err("that release has no setup file yet".into());
    }
    let agent = agent()?;
    let text = |url: &str| agent.get(url).call().map_err(plain)?.into_string().map_err(|e| e.to_string());
    let sums = text(&r.sums_url)?;
    signed(&sums, &text(&r.signature_url)?)?;
    let expected = sums
        .lines()
        .find_map(|l| l.split_once("  ").filter(|(_, name)| name.trim() == r.setup_name).map(|(h, _)| h.trim().to_lowercase()))
        .ok_or("the release's checksum list doesn't mention its setup file")?;

    // A new, empty folder: a setup also loads what lies next to it.
    clean_up();
    std::fs::create_dir_all(folder()).map_err(|e| e.to_string())?;
    let path = folder().join(&r.setup_name);
    let resp = agent.get(&r.setup_url).call().map_err(plain)?;
    let total: u64 = resp.header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut reader = resp.into_reader();
    let mut file = std::fs::File::create(&path).map_err(|e| e.to_string())?;
    let (mut hasher, mut done, mut buf, mut last_pct) = (Sha256::new(), 0u64, vec![0u8; 1 << 16], 0u64);
    loop {
        let n = reader.read(&mut buf).map_err(|_| "the download was interrupted".to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        let pct = (done * 100).checked_div(total).unwrap_or(0);
        if pct != last_pct {
            last_pct = pct;
            let _ = app.emit("ivy://update-progress", pct);
        }
    }
    drop(file);
    let got = format!("{:x}", hasher.finalize());
    if got != expected {
        let _ = std::fs::remove_file(&path);
        return Err("the downloaded setup didn't match its checksum, so it was deleted".into());
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::{is_newer, signed};

    #[test]
    fn only_a_list_that_was_signed_and_not_changed_since() {
        const LIST: &str = "aaaa  Ivy_0.0.0_x64-setup.exe\n";
        const SIGNATURE: &str = "untrusted comment: signature from tauri secret key\nRUScgo3aotTMoymIzgTt18JulLiWbJSl0skrllHmyA+6jm7GbFxyeMszbIv9aadhUhG2cF1XP5ql0gOsIVzMdiwTXewK2XTazgM=\ntrusted comment: timestamp:1798348615	file:list.txt\niAqRShin3TXyM65Q/L/+Lcd9q9zcQYch5E+rZoavFjipfjpPn4IyJO0Z/CjFvY7VQU4wx2Q823rX89fX8Ou8AA==\n";
        assert_eq!(signed(LIST, SIGNATURE), Ok(()));
        assert!(signed(&LIST.replace("0.0.0", "9.9.9"), SIGNATURE).is_err());
        assert!(signed(LIST, "").is_err());
        assert!(signed(LIST, &SIGNATURE.replace("list.txt", "other.txt")).is_err());
    }

    #[test]
    fn versions_compare_by_number() {
        assert!(is_newer("0.2.10", "0.2.9"));
        assert!(is_newer("v0.3.0", "0.2.7"));
        assert!(!is_newer("0.2.7", "0.2.7"));
        assert!(!is_newer("0.2.6", "0.2.7"));
        assert!(!is_newer("nonsense", "0.2.7"));
    }
}
