use serde::Serialize;
use serde_json::Value;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::Duration;

const REPO_LATEST_API: &str =
    "https://api.github.com/repos/RinaudHz/Dynamic-island-in-rust-for-Windows/releases/latest";
const REPO_RELEASES_URL: &str =
    "https://github.com/RinaudHz/Dynamic-island-in-rust-for-Windows/releases/latest";
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub download_url: String,
    pub release_url: String,
}

fn parse_semver(tag: &str) -> Option<(u32, u32, u32)> {
    let clean = tag.trim().trim_start_matches(['v', 'V']);
    let core = clean.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u32>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u32>().ok()?;
    Some((major, minor, patch))
}

pub fn check_for_update() -> Option<UpdateInfo> {
    let current = parse_semver(env!("CARGO_PKG_VERSION"))?;

    let resp = ureq::get(REPO_LATEST_API)
        .set("User-Agent", "DynamicIslandRust-Updater")
        .set("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(7))
        .call()
        .ok()?;

    let json: Value = resp.into_json().ok()?;
    let tag = json.get("tag_name")?.as_str()?.trim();
    let remote = parse_semver(tag)?;

    if remote <= current {
        return None;
    }

    let release_url = json
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or(REPO_RELEASES_URL)
        .to_string();

    let mut download_url = release_url.clone();
    if let Some(assets) = json.get("assets").and_then(|v| v.as_array()) {
        for asset in assets {
            let name = asset
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            if name.eq_ignore_ascii_case("DynamicIslandRust-Setup.exe") {
                if let Some(url) = asset
                    .get("browser_download_url")
                    .and_then(|v| v.as_str())
                {
                    download_url = url.to_string();
                    break;
                }
            }
        }
    }

    Some(UpdateInfo {
        version: tag.to_string(),
        download_url,
        release_url,
    })
}

pub fn open_url_in_browser(url: &str) {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return;
    }
    let _ = Command::new("cmd")
        .args(["/C", "start", "", url])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}
