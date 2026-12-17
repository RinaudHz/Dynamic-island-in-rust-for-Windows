use regex::Regex;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub time_sec: f64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LyricsResult {
    pub found: bool,
    pub is_synced: bool,
    pub lines: Vec<LyricLine>,
}

static CACHE: OnceLock<Mutex<HashMap<String, LyricsResult>>> = OnceLock::new();

fn cache() -> &'static Mutex<HashMap<String, LyricsResult>> {
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn clean_title(raw: &str) -> String {
    let re_bracket = Regex::new(
        r"(?i)\s*[\(\[]\s*(official|lyric|lyrics|audio|video|hd|4k|visualizer|remaster|music video|explicit|clean)[^\)\]]*[\)\]]",
    )
    .unwrap();
    let re_feat = Regex::new(r"(?i)\s*[\(\[]?\s*(feat\.?|ft\.?)\s+[^\)\]]+[\)\]]?").unwrap();
    let s = re_bracket.replace_all(raw.trim(), "");
    let s = re_feat.replace_all(&s, "");
    s.trim_matches(|c: char| c.is_whitespace() || matches!(c, '-' | '–' | '—'))
        .to_string()
}

fn clean_artist(raw: &str) -> String {
    let mut s = raw.trim().replace(" - Topic", "");
    for sep in [" e ", " & ", ", ", " feat.", " ft.", " x ", " X "] {
        if let Some(idx) = s.to_lowercase().find(sep) {
            if idx > 1 {
                s.truncate(idx);
            }
        }
    }
    s.trim().to_string()
}

fn parse_lrc(lrc: &str) -> Vec<LyricLine> {
    let re = Regex::new(r"\[(\d{1,2}):(\d{2})[.:](\d{2,3})\]").unwrap();
    let mut lines = Vec::new();
    for raw_line in lrc.lines() {
        let caps: Vec<_> = re.captures_iter(raw_line).collect();
        if caps.is_empty() {
            continue;
        }
        let text = re.replace_all(raw_line, "").trim().to_string();
        let display = if text.is_empty() {
            "•••".to_string()
        } else {
            text
        };
        for c in caps {
            let min: f64 = c[1].parse().unwrap_or(0.0);
            let sec: f64 = c[2].parse().unwrap_or(0.0);
            let frac_str = &c[3];
            let frac: f64 = frac_str.parse::<f64>().unwrap_or(0.0)
                / if frac_str.len() == 2 { 100.0 } else { 1000.0 };
            lines.push(LyricLine {
                time_sec: min * 60.0 + sec + frac,
                text: display.clone(),
            });
        }
    }
    lines.sort_by(|a, b| a.time_sec.partial_cmp(&b.time_sec).unwrap_or(std::cmp::Ordering::Equal));
    lines
}

fn parse_candidate(v: &serde_json::Value) -> Option<LyricsResult> {
    if let Some(synced) = v.get("syncedLyrics").and_then(|s| s.as_str()) {
        let lines = parse_lrc(synced);
        if !lines.is_empty() {
            return Some(LyricsResult {
                found: true,
                is_synced: true,
                lines,
            });
        }
    }
    if let Some(plain) = v.get("plainLyrics").and_then(|s| s.as_str()) {
        let lines: Vec<LyricLine> = plain
            .lines()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty())
            .map(|l| LyricLine {
                time_sec: 0.0,
                text: l.to_string(),
            })
            .collect();
        if !lines.is_empty() {
            return Some(LyricsResult {
                found: true,
                is_synced: false,
                lines,
            });
        }
    }
    None
}

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

pub fn fetch_lyrics(title: &str, artist: &str, duration_sec: f64) -> LyricsResult {
    let ct = clean_title(title);
    let ca = clean_artist(artist);
    if ct.is_empty() {
        return LyricsResult::default();
    }

    let key = format!("{}|{}", ct.to_lowercase(), ca.to_lowercase());
    if let Ok(map) = cache().lock() {
        if let Some(hit) = map.get(&key) {
            return hit.clone();
        }
    }

    let mut best: Option<LyricsResult> = None;

    // 1) Exact match via /api/get
    if !ca.is_empty() {
        let mut url = format!(
            "https://lrclib.net/api/get?track_name={}&artist_name={}",
            url_encode(&ct),
            url_encode(&ca)
        );
        if duration_sec > 10.0 {
            url.push_str(&format!("&duration={}", duration_sec.round() as i64));
        }
        if let Ok(resp) = ureq::get(&url)
            .set("User-Agent", "DynamicIsland-Rust/1.0")
            .timeout(std::time::Duration::from_secs(6))
            .call()
        {
            if let Ok(val) = resp.into_json::<serde_json::Value>() {
                best = parse_candidate(&val);
            }
        }
    }

    // 2) Search fallback via /api/search
    if best.as_ref().map(|r| !r.is_synced).unwrap_or(true) {
        let query = if ca.is_empty() {
            ct.clone()
        } else {
            format!("{ct} {ca}")
        };
        let url = format!("https://lrclib.net/api/search?q={}", url_encode(&query));
        if let Ok(resp) = ureq::get(&url)
            .set("User-Agent", "DynamicIsland-Rust/1.0")
            .timeout(std::time::Duration::from_secs(6))
            .call()
        {
            if let Ok(serde_json::Value::Array(items)) = resp.into_json::<serde_json::Value>() {
                for item in &items {
                    if let Some(cand) = parse_candidate(item) {
                        if cand.is_synced {
                            best = Some(cand);
                            break;
                        } else if best.is_none() {
                            best = Some(cand);
                        }
                    }
                }
            }
        }
    }

    let final_res = best.unwrap_or_default();
    if let Ok(mut map) = cache().lock() {
        map.insert(key, final_res.clone());
    }
    final_res
}
