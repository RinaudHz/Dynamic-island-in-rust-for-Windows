use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use serde::Serialize;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Storage::Streams::{Buffer, InputStreamOptions};

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MediaSnapshot {
    pub has_media: bool,
    pub is_playing: bool,
    pub title: String,
    pub artist: String,
    pub source_app: String,
    pub thumbnail_data_url: Option<String>,
    pub position_sec: f64,
    pub duration_sec: f64,
    pub updated_unix_ms: u64,
}

fn pick_best_session(
    mgr: &GlobalSystemMediaTransportControlsSessionManager,
) -> Option<GlobalSystemMediaTransportControlsSession> {
    if let Ok(sessions) = mgr.GetSessions() {
        let count = sessions.Size().unwrap_or(0);
        for i in 0..count {
            if let Ok(s) = sessions.GetAt(i) {
                if let Ok(info) = s.GetPlaybackInfo() {
                    if info.PlaybackStatus().ok()
                        == Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
                    {
                        return Some(s);
                    }
                }
            }
        }
        if let Ok(cur) = mgr.GetCurrentSession() {
            return Some(cur);
        }
        if count > 0 {
            return sessions.GetAt(0).ok();
        }
    }
    mgr.GetCurrentSession().ok()
}

fn format_source_app(raw: &str) -> String {
    let lower = raw.to_lowercase();
    if lower.contains("brave") {
        return "Brave".into();
    }
    if lower.contains("chrome") {
        return "Chrome".into();
    }
    if lower.contains("msedge") || lower.contains("edge") {
        return "Edge".into();
    }
    if lower.contains("firefox") {
        return "Firefox".into();
    }
    if lower.contains("spotify") {
        return "Spotify".into();
    }
    if lower.contains("apple") || lower.contains("itunes") {
        return "Apple Music".into();
    }
    if lower.contains("vlc") {
        return "VLC".into();
    }
    if lower.contains("opera") {
        return "Opera".into();
    }
    let clean = raw
        .split('!')
        .next()
        .unwrap_or(raw)
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(raw)
        .trim_end_matches(".exe");
    if clean.is_empty() {
        "Mídia".into()
    } else {
        clean.chars().take(18).collect()
    }
}

pub fn read_media_snapshot(last_thumb_key: &mut String, last_thumb_url: &mut Option<String>) -> MediaSnapshot {
    let mgr = match GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .and_then(|op| op.get())
    {
        Ok(m) => m,
        Err(_) => return MediaSnapshot::default(),
    };

    let session = match pick_best_session(&mgr) {
        Some(s) => s,
        None => return MediaSnapshot::default(),
    };

    let props = match session.TryGetMediaPropertiesAsync().and_then(|op| op.get()) {
        Ok(p) => p,
        Err(_) => return MediaSnapshot::default(),
    };

    let title = props.Title().map(|s| s.to_string()).unwrap_or_default().trim().to_string();
    let mut artist = props.Artist().map(|s| s.to_string()).unwrap_or_default().trim().to_string();
    if artist.is_empty() {
        artist = props
            .AlbumArtist()
            .map(|s| s.to_string())
            .unwrap_or_default()
            .trim()
            .to_string();
    }

    let source_raw = session.SourceAppUserModelId().map(|s| s.to_string()).unwrap_or_default();
    let source_app = format_source_app(&source_raw);

    let is_playing = session
        .GetPlaybackInfo()
        .and_then(|info| info.PlaybackStatus())
        .map(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
        .unwrap_or(false);

    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);

    // Use real SMTC LastUpdatedTime (100ns ticks since 1601-01-01) so interpolation NEVER loops or drifts!
    const WINDOWS_TO_UNIX_EPOCH_TICKS: i64 = 116_444_736_000_000_000;
    let (pos_sec, dur_sec, updated_unix_ms) = session
        .GetTimelineProperties()
        .map(|tl| {
            let pos = tl.Position().map(|d| d.Duration as f64 / 10_000_000.0).unwrap_or(0.0).max(0.0);
            let dur = tl.EndTime().map(|d| d.Duration as f64 / 10_000_000.0).unwrap_or(0.0).max(0.0);
            let tl_ms = tl
                .LastUpdatedTime()
                .ok()
                .map(|dt| dt.UniversalTime)
                .filter(|&ticks| ticks > WINDOWS_TO_UNIX_EPOCH_TICKS)
                .map(|ticks| ((ticks - WINDOWS_TO_UNIX_EPOCH_TICKS) / 10_000) as u64)
                .unwrap_or(now_ms);
            // Sanity-clamp if a player reports an ancient/future LastUpdatedTime
            let safe_ms = if tl_ms <= now_ms && now_ms.saturating_sub(tl_ms) < 4 * 3600 * 1000 {
                tl_ms
            } else {
                now_ms
            };
            (if dur > 0.0 { pos.min(dur) } else { pos }, dur, safe_ms)
        })
        .unwrap_or((0.0, 0.0, now_ms));

    let has_media = !title.is_empty() || is_playing;

    // Only decode thumbnail when track changes to keep CPU near 0%
    let key = format!("{title}|{artist}|{source_app}");
    if key != *last_thumb_key {
        *last_thumb_key = key;
        *last_thumb_url = props.Thumbnail().ok().and_then(|thumb_ref| {
            let stream = thumb_ref.OpenReadAsync().ok()?.get().ok()?;
            let size = stream.Size().ok()? as u32;
            if size == 0 || size > 2_000_000 {
                return None;
            }
            let buf = Buffer::Create(size).ok()?;
            let read_buf = stream
                .ReadAsync(&buf, size, InputStreamOptions::None)
                .ok()?
                .get()
                .ok()?;
            let len = read_buf.Length().ok()? as usize;
            let reader = windows::Storage::Streams::DataReader::FromBuffer(&read_buf).ok()?;
            let mut bytes = vec![0u8; len];
            reader.ReadBytes(&mut bytes).ok()?;
            let mime = if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
                "image/png"
            } else {
                "image/jpeg"
            };
            Some(format!("data:{mime};base64,{}", B64.encode(&bytes)))
        });
    }

    MediaSnapshot {
        has_media,
        is_playing,
        title: if title.is_empty() { "Mídia ativa".into() } else { title },
        artist: if artist.is_empty() { source_app.clone() } else { artist },
        source_app,
        thumbnail_data_url: last_thumb_url.clone(),
        position_sec: pos_sec,
        duration_sec: dur_sec,
        updated_unix_ms,
    }
}

pub fn media_command(cmd: &str) {
    if let Ok(mgr) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .and_then(|op| op.get())
    {
        if let Some(session) = pick_best_session(&mgr) {
            match cmd {
                "playPause" => {
                    let _ = session.TryTogglePlayPauseAsync().and_then(|op| op.get());
                }
                "next" => {
                    let _ = session.TrySkipNextAsync().and_then(|op| op.get());
                }
                "prev" => {
                    let _ = session.TrySkipPreviousAsync().and_then(|op| op.get());
                }
                _ => {}
            }
        }
    }
}
