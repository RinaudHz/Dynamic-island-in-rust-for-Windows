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
    pub track_key: String,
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
        r"(?i)\s*[\(\[]\s*(official|lyric|lyrics|audio|video|hd|4k|visualizer|remaster|music video|explicit|clean|mv|m/v)[^\)\]]*[\)\]]",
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
    for sep in [" e ", " & ", ", ", " feat.", " ft.", " x ", " X ", " • "] {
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

fn parse_candidate(v: &serde_json::Value, track_key: &str) -> Option<LyricsResult> {
    if let Some(synced) = v.get("syncedLyrics").and_then(|s| s.as_str()) {
        let lines = parse_lrc(synced);
        if !lines.is_empty() {
            return Some(LyricsResult {
                track_key: track_key.to_string(),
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
                track_key: track_key.to_string(),
                found: true,
                is_synced: false,
                lines,
            });
        }
    }
    None
}

fn score_candidate(item: &serde_json::Value, ct: &str, ca: &str, dur: f64) -> f64 {
    let has_synced = item
        .get("syncedLyrics")
        .and_then(|s| s.as_str())
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    let has_plain = item
        .get("plainLyrics")
        .and_then(|s| s.as_str())
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    if !has_synced && !has_plain {
        return f64::NEG_INFINITY;
    }

    let mut score = if has_synced { 35.0 } else { 0.0 };
    let cand_track = item
        .get("trackName")
        .and_then(|s| s.as_str())
        .unwrap_or("")
        .to_lowercase();
    let cand_artist = item
        .get("artistName")
        .and_then(|s| s.as_str())
        .unwrap_or("")
        .to_lowercase();
    let tl = ct.to_lowercase();
    let al = ca.to_lowercase();

    if cand_track == tl {
        score += 28.0;
    } else if cand_track.contains(&tl) || tl.contains(&cand_track) {
        score += 18.0;
    }

    if !al.is_empty() {
        if cand_artist == al {
            score += 24.0;
        } else if cand_artist.contains(&al) || al.contains(&cand_artist) {
            score += 16.0;
        }
    }

    if dur > 10.0 {
        if let Some(cdur) = item.get("duration").and_then(|d| d.as_f64()) {
            let diff = (cdur - dur).abs();
            if diff <= 3.0 {
                score += 20.0;
            } else if diff <= 8.0 {
                score += 10.0;
            } else if diff > 25.0 {
                score -= 22.0;
            }
        }
    }
    score
}

fn search_best(url: &str, ct: &str, ca: &str, dur: f64, track_key: &str) -> Option<LyricsResult> {
    let resp = ureq::get(url)
        .set("User-Agent", "DynamicIsland-Rust/1.1")
        .timeout(std::time::Duration::from_secs(7))
        .call()
        .ok()?;
    let serde_json::Value::Array(items) = resp.into_json::<serde_json::Value>().ok()? else {
        return None;
    };

    let mut best_score = f64::NEG_INFINITY;
    let mut best_item: Option<&serde_json::Value> = None;

    for item in &items {
        let s = score_candidate(item, ct, ca, dur);
        if s > best_score {
            best_score = s;
            best_item = Some(item);
        }
    }

    best_item.and_then(|it| parse_candidate(it, track_key))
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
    let track_key = format!("{title}|{artist}");
    let ct = clean_title(title);
    let ca = clean_artist(artist);
    if ct.is_empty() {
        return LyricsResult {
            track_key,
            ..Default::default()
        };
    }

    let cache_key = format!("{}|{}", ct.to_lowercase(), ca.to_lowercase());
    if let Ok(map) = cache().lock() {
        if let Some(hit) = map.get(&cache_key) {
            let mut res = hit.clone();
            res.track_key = track_key;
            return res;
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
            .set("User-Agent", "DynamicIsland-Rust/1.1")
            .timeout(std::time::Duration::from_secs(7))
            .call()
        {
            if let Ok(val) = resp.into_json::<serde_json::Value>() {
                best = parse_candidate(&val, &track_key);
            }
        }
    }

    // 2) Scored search via /api/search?q=title+artist
    if best.as_ref().map(|r| !r.is_synced).unwrap_or(true) {
        let query = if ca.is_empty() {
            ct.clone()
        } else {
            format!("{ct} {ca}")
        };
        let url = format!("https://lrclib.net/api/search?q={}", url_encode(&query));
        if let Some(cand) = search_best(&url, &ct, &ca, duration_sec, &track_key) {
            if best.is_none() || cand.is_synced {
                best = Some(cand);
            }
        }
    }

    // 3) Secondary fallback by track_name only (helps when YouTube channel != artist name)
    if best.as_ref().map(|r| !r.found).unwrap_or(true) && !ca.is_empty() {
        let url = format!(
            "https://lrclib.net/api/search?track_name={}",
            url_encode(&ct)
        );
        if let Some(cand) = search_best(&url, &ct, &ca, duration_sec, &track_key) {
            best = Some(cand);
        }
    }

    let final_res = best.unwrap_or(LyricsResult {
        track_key,
        found: false,
        is_synced: false,
        lines: vec![],
    });
    if let Ok(mut map) = cache().lock() {
        map.insert(cache_key, final_res.clone());
    }
    final_res
}
