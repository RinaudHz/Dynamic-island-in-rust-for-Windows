use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use regex::Regex;
use serde::Serialize;
use std::collections::{HashSet, VecDeque};
use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppNotification {
    pub app_name: String,
    pub title: String,
    pub body: String,
    pub icon_data_url: Option<String>,
}

pub struct NotificationMonitor {
    db_path: PathBuf,
    wal_path: PathBuf,
    last_offset: u64,
    last_modified: Option<SystemTime>,
    seen: HashSet<String>,
    order: VecDeque<String>,
    toast_re: Regex,
    text_re: Regex,
    img_re: Regex,
    tag_re: Regex,
}

impl NotificationMonitor {
    pub fn new() -> Self {
        let base = std::env::var("LOCALAPPDATA").unwrap_or_default();
        let notif_dir = PathBuf::from(base)
            .join("Microsoft")
            .join("Windows")
            .join("Notifications");
        let db_path = notif_dir.join("wpndatabase.db");
        let wal_path = notif_dir.join("wpndatabase.db-wal");

        let mut monitor = Self {
            db_path,
            wal_path,
            last_offset: 0,
            last_modified: None,
            seen: HashSet::new(),
            order: VecDeque::new(),
            toast_re: Regex::new(r"(?is)<toast\b[^>]*>.*?</toast>").unwrap(),
            text_re: Regex::new(r"(?is)<text\b([^>]*)>(.*?)</text>").unwrap(),
            img_re: Regex::new(r#"(?is)<image\b[^>]*src="([^"]+)"[^>]*>"#).unwrap(),
            tag_re: Regex::new(r"<[^>]+>").unwrap(),
        };
        monitor.seed_baseline();
        monitor
    }

    fn seed_from_file(&mut self, path: &Path, max_tail: u64) {
        let Ok(meta) = fs::metadata(path) else {
            return;
        };
        let len = meta.len();
        if len == 0 {
            return;
        }
        let start = len.saturating_sub(max_tail);
        if let Some(chunk) = read_shared_slice(path, start, (len - start) as usize) {
            let toasts: Vec<String> = self
                .toast_re
                .find_iter(&chunk)
                .map(|m| m.as_str().to_string())
                .collect();
            for xml in toasts {
                if let Some(n) = self.parse_toast(&xml, false) {
                    self.mark_seen(&dedupe_key(&n));
                }
            }
        }
    }

    fn seed_baseline(&mut self) {
        // Seed all historical notifications from BOTH main DB and WAL so SQLite checkpoints
        // never replay old notifications (e.g. "Problema de conta da Microsoft").
        self.seed_from_file(&self.db_path.clone(), 4 * 1024 * 1024);
        self.seed_from_file(&self.wal_path.clone(), 2 * 1024 * 1024);

        if let Ok(meta) = fs::metadata(&self.wal_path) {
            self.last_offset = meta.len();
            self.last_modified = meta.modified().ok();
        }
    }

    pub fn poll_newest(&mut self) -> Option<AppNotification> {
        let meta = fs::metadata(&self.wal_path).ok()?;
        let len = meta.len();
        let modified = meta.modified().ok();

        if len == self.last_offset && modified == self.last_modified {
            return None;
        }

        // If WAL shrank (SQLite checkpoint/reset), re-seed silently instead of replaying old pages.
        if len < self.last_offset {
            self.last_offset = len;
            self.last_modified = modified;
            self.seed_from_file(&self.wal_path.clone(), 262_144);
            return None;
        }

        let read_from = if len == self.last_offset {
            len.saturating_sub(32_768)
        } else {
            // Only read newly appended bytes (capped at 128 KB)
            self.last_offset.max(len.saturating_sub(131_072))
        };

        let to_read = (len - read_from).min(131_072) as usize;
        self.last_offset = len;
        self.last_modified = modified;
        if to_read == 0 {
            return None;
        }

        let chunk = read_shared_slice(&self.wal_path, read_from, to_read)?;
        let toasts: Vec<String> = self
            .toast_re
            .find_iter(&chunk)
            .map(|m| m.as_str().to_string())
            .collect();
        let mut newest: Option<AppNotification> = None;

        for xml in toasts {
            if let Some(n) = self.parse_toast(&xml, false) {
                let key = dedupe_key(&n);
                if !self.seen.contains(&key) {
                    self.mark_seen(&key);
                    newest = self.parse_toast(&xml, true);
                }
            }
        }
        newest
    }

    fn parse_toast(&self, xml: &str, load_icon: bool) -> Option<AppNotification> {
        // Real Windows toast XMLs are compact; anything > 8 KB or containing binary NUL/FFFD
        // bytes crossed a 4096-byte SQLite WAL page boundary and is corrupted.
        if xml.len() > 8192 || xml.contains('\0') || xml.contains('\u{FFFD}') {
            return None;
        }

        let mut attribution: Option<String> = None;
        let mut lines = Vec::new();

        for cap in self.text_re.captures_iter(xml) {
            let attrs = cap.get(1).map(|m| m.as_str()).unwrap_or("");
            let raw = cap.get(2).map(|m| m.as_str()).unwrap_or("");
            let stripped = self.tag_re.replace_all(raw, "");
            let val = sanitize_text(&decode_xml_entities(&stripped))?;
            if attrs.to_lowercase().contains("attribution") {
                attribution = Some(val);
            } else {
                lines.push(val);
            }
        }

        if lines.is_empty() {
            return None;
        }

        let app_name = attribution.unwrap_or_else(|| guess_app(xml));
        let title = lines[0].clone();
        let body = if lines.len() > 1 {
            lines[1..lines.len().min(3)].join(" — ")
        } else {
            String::new()
        };

        // Final sanity check on combined text
        if !is_clean_readable(&title) || (!body.is_empty() && !is_clean_readable(&body)) {
            return None;
        }

        let icon_data_url = if load_icon {
            self.img_re
                .captures(xml)
                .and_then(|c| c.get(1))
                .and_then(|m| load_image_as_data_url(m.as_str()))
        } else {
            None
        };

        Some(AppNotification {
            app_name,
            title,
            body,
            icon_data_url,
        })
    }

    fn mark_seen(&mut self, key: &str) {
        if self.seen.insert(key.to_string()) {
            self.order.push_back(key.to_string());
            while self.order.len() > 4000 {
                if let Some(old) = self.order.pop_front() {
                    self.seen.remove(&old);
                }
            }
        }
    }
}

fn sanitize_text(raw: &str) -> Option<String> {
    if raw.contains('\u{FFFD}') || raw.contains('\0') {
        return None;
    }
    // Reject strings containing non-whitespace ASCII control characters (binary WAL noise)
    if raw
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return None;
    }
    let cleaned = raw
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if cleaned.is_empty() || cleaned.len() > 360 {
        return None;
    }
    if !is_clean_readable(&cleaned) {
        return None;
    }
    Some(cleaned)
}

fn is_clean_readable(s: &str) -> bool {
    let lower = s.to_lowercase();
    for bad in [
        "toastco",
        "<toast",
        "</toast",
        "<binding",
        "<visual",
        "<?xml",
        "wpndatabase",
    ] {
        if lower.contains(bad) {
            return false;
        }
    }
    let mut total = 0usize;
    let mut good = 0usize;
    for ch in s.chars() {
        total += 1;
        if ch.is_alphanumeric()
            || ch.is_whitespace()
            || matches!(
                ch,
                '.' | ',' | '!' | '?' | ':' | ';' | '-' | '–' | '—' | '(' | ')' | '[' | ']'
                    | '/' | '@' | '#' | '$' | '%' | '&' | '+' | '=' | '\'' | '"' | '_' | '•'
                    | '°' | 'º' | 'ª' | '…' | '|'
            )
            || (ch as u32 >= 0x1F300) // allow emojis
        {
            good += 1;
        }
    }
    total > 0 && (good * 100 / total) >= 85
}

fn dedupe_key(n: &AppNotification) -> String {
    format!("{}|{}", n.title.trim(), n.body.trim())
}

fn read_shared_slice(path: &Path, offset: u64, len: usize) -> Option<String> {
    // FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE = 7
    let mut f = OpenOptions::new()
        .read(true)
        .share_mode(7)
        .open(path)
        .ok()?;
    f.seek(SeekFrom::Start(offset)).ok()?;
    let mut buf = vec![0u8; len];
    let n = f.read(&mut buf).ok()?;
    buf.truncate(n);
    Some(String::from_utf8_lossy(&buf).into_owned())
}

fn load_image_as_data_url(raw_src: &str) -> Option<String> {
    let trimmed = raw_src.trim();
    if trimmed.contains('\u{FFFD}') || trimmed.contains('\0') {
        return None;
    }
    let cleaned = if let Some(rest) = trimmed.strip_prefix("file:///") {
        rest.replace("%20", " ").replace('/', "\\")
    } else if let Some(rest) = trimmed.strip_prefix("file://") {
        rest.replace("%20", " ").replace('/', "\\")
    } else {
        trimmed.to_string()
    };
    let bytes = fs::read(&cleaned).ok()?;
    if bytes.is_empty() || bytes.len() > 1_500_000 {
        return None;
    }
    let mime = if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
        "image/png"
    } else {
        "image/jpeg"
    };
    Some(format!("data:{mime};base64,{}", B64.encode(&bytes)))
}

fn decode_xml_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

fn guess_app(xml: &str) -> String {
    let lower = xml.to_lowercase();
    for (needle, label) in [
        ("whatsapp", "WhatsApp"),
        ("discord", "Discord"),
        ("telegram", "Telegram"),
        ("brave", "Brave"),
        ("chrome", "Chrome"),
        ("edge", "Edge"),
        ("firefox", "Firefox"),
        ("spotify", "Spotify"),
        ("steam", "Steam"),
        ("outlook", "Outlook"),
        ("teams", "Teams"),
        ("instagram", "Instagram"),
    ] {
        if lower.contains(needle) {
            return label.to_string();
        }
    }
    "Windows".to_string()
}
