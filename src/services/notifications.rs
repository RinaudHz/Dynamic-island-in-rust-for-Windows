use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use regex::Regex;
use serde::Serialize;
use std::collections::{HashSet, VecDeque};
use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom};
use std::os::windows::fs::OpenOptionsExt;
use std::path::PathBuf;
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
    wal_path: PathBuf,
    last_offset: u64,
    last_modified: Option<SystemTime>,
    seen: HashSet<String>,
    order: VecDeque<String>,
    toast_re: Regex,
    text_re: Regex,
    img_re: Regex,
}

impl NotificationMonitor {
    pub fn new() -> Self {
        let base = std::env::var("LOCALAPPDATA").unwrap_or_default();
        let wal_path = PathBuf::from(base)
            .join("Microsoft")
            .join("Windows")
            .join("Notifications")
            .join("wpndatabase.db-wal");

        let mut monitor = Self {
            wal_path,
            last_offset: 0,
            last_modified: None,
            seen: HashSet::new(),
            order: VecDeque::new(),
            toast_re: Regex::new(r"(?is)<toast\b[^>]*>.*?</toast>").unwrap(),
            text_re: Regex::new(r"(?is)<text\b([^>]*)>(.*?)</text>").unwrap(),
            img_re: Regex::new(r#"(?is)<image\b[^>]*src="([^"]+)"[^>]*>"#).unwrap(),
        };
        monitor.seed_baseline();
        monitor
    }

    fn seed_baseline(&mut self) {
        let Ok(meta) = fs::metadata(&self.wal_path) else {
            return;
        };
        let len = meta.len();
        self.last_offset = len;
        self.last_modified = meta.modified().ok();

        let start = len.saturating_sub(262_144);
        if let Some(chunk) = read_shared_slice(&self.wal_path, start, (len - start) as usize) {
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

    pub fn poll_newest(&mut self) -> Option<AppNotification> {
        let meta = fs::metadata(&self.wal_path).ok()?;
        let len = meta.len();
        let modified = meta.modified().ok();

        if len == self.last_offset && modified == self.last_modified {
            return None;
        }

        let read_from = if len < self.last_offset {
            0
        } else if len == self.last_offset {
            len.saturating_sub(65_536)
        } else {
            self.last_offset
        };

        let to_read = (len - read_from).min(262_144) as usize;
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
        let mut attribution: Option<String> = None;
        let mut lines = Vec::new();

        for cap in self.text_re.captures_iter(xml) {
            let attrs = cap.get(1).map(|m| m.as_str()).unwrap_or("");
            let raw = cap.get(2).map(|m| m.as_str()).unwrap_or("");
            let val = decode_xml_entities(raw).trim().to_string();
            if val.is_empty() {
                continue;
            }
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
            while self.order.len() > 1000 {
                if let Some(old) = self.order.pop_front() {
                    self.seen.remove(&old);
                }
            }
        }
    }
}

fn dedupe_key(n: &AppNotification) -> String {
    format!("{}|{}", n.title.trim(), n.body.trim())
}

fn read_shared_slice(path: &PathBuf, offset: u64, len: usize) -> Option<String> {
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
