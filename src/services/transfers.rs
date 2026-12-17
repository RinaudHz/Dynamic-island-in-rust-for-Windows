use base64::Engine;
use image::{ImageFormat, RgbaImage};
use regex::Regex;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBRUSH,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::ExtractIconExW;
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, DrawIconEx, EnumWindows, GetClassNameW, GetWindowTextW, GetWindowThreadProcessId,
    IsWindowVisible, DI_NORMAL, HICON,
};

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TransferSnapshot {
    pub is_active: bool,
    pub source_app: String,
    pub action_key: String,
    pub item_name: String,
    pub percent: f64,
    pub icon_data_url: Option<String>,
}

static ICON_CACHE: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();

fn extract_exe_icon_data_url(exe_path: &str) -> Option<String> {
    if exe_path.is_empty() {
        return None;
    }
    let key = exe_path.to_lowercase();
    let cache = ICON_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(cached) = guard.get(&key) {
            return cached.clone();
        }
    }

    let extracted = extract_icon_png_uncached(exe_path);
    if let Ok(mut guard) = cache.lock() {
        guard.insert(key, extracted.clone());
    }
    extracted
}

fn extract_icon_png_uncached(exe_path: &str) -> Option<String> {
    unsafe {
        let wpath: Vec<u16> = exe_path.encode_utf16().chain(std::iter::once(0)).collect();
        let mut hicon = HICON::default();
        let count = ExtractIconExW(PCWSTR(wpath.as_ptr()), 0, Some(&mut hicon), None, 1);
        if count == 0 || hicon.is_invalid() {
            return None;
        }

        let size: i32 = 32;
        let hdc = CreateCompatibleDC(None);
        if hdc.is_invalid() {
            let _ = DestroyIcon(hicon);
            return None;
        }

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size,
                biHeight: -size,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let hbmp = match CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(b) if !b.is_invalid() && !bits.is_null() => b,
            _ => {
                let _ = DeleteDC(hdc);
                let _ = DestroyIcon(hicon);
                return None;
            }
        };

        let byte_len = (size * size * 4) as usize;
        std::ptr::write_bytes(bits as *mut u8, 0, byte_len);

        let old = SelectObject(hdc, hbmp);
        let draw_ok = DrawIconEx(hdc, 0, 0, hicon, size, size, 0, HBRUSH::default(), DI_NORMAL).is_ok();

        let mut rgba = Vec::with_capacity(byte_len);
        if draw_ok {
            let slice = std::slice::from_raw_parts(bits as *const u8, byte_len);
            let mut any_alpha = false;
            for chunk in slice.chunks_exact(4) {
                if chunk[3] != 0 {
                    any_alpha = true;
                }
                rgba.push(chunk[2]); // R
                rgba.push(chunk[1]); // G
                rgba.push(chunk[0]); // B
                rgba.push(chunk[3]); // A
            }
            if !any_alpha {
                for px in rgba.chunks_exact_mut(4) {
                    if px[0] != 0 || px[1] != 0 || px[2] != 0 {
                        px[3] = 255;
                    }
                }
            }
        }

        SelectObject(hdc, old);
        let _ = DeleteObject(hbmp);
        let _ = DeleteDC(hdc);
        let _ = DestroyIcon(hicon);

        if !draw_ok || rgba.len() != byte_len {
            return None;
        }
        let img = RgbaImage::from_raw(size as u32, size as u32, rgba)?;
        let mut png_bytes = Vec::new();
        img.write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png).ok()?;
        let b64 = base64::engine::general_purpose::STANDARD.encode(png_bytes);
        Some(format!("data:image/png;base64,{b64}"))
    }
}

pub fn scan_active_transfer() -> TransferSnapshot {
    if let Some(win_t) = scan_transfer_windows() {
        return win_t;
    }
    if let Some(steam_t) = scan_steam_downloads() {
        return steam_t;
    }
    TransferSnapshot::default()
}

struct EnumCtx {
    pct_re: Regex,
    result: Option<TransferSnapshot>,
}

fn scan_transfer_windows() -> Option<TransferSnapshot> {
    let mut ctx = EnumCtx {
        pct_re: Regex::new(r"(\d{1,3}(?:[.,]\d+)?)\s*%").unwrap(),
        result: None,
    };

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut EnumCtx);
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }

        let mut title_buf = [0u16; 256];
        let tlen = GetWindowTextW(hwnd, &mut title_buf);
        if tlen <= 0 {
            return BOOL(1);
        }
        let title = String::from_utf16_lossy(&title_buf[..tlen as usize]);

        let Some(cap) = ctx.pct_re.captures(&title) else {
            return BOOL(1);
        };
        let Ok(pct) = cap[1].replace(',', ".").parse::<f64>() else {
            return BOOL(1);
        };
        if !(0.0..=100.0).contains(&pct) {
            return BOOL(1);
        }

        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let (proc_name, exe_path) = get_process_info(pid).unwrap_or_default();
        let proc_name = proc_name.to_lowercase();

        let mut cls_buf = [0u16; 64];
        let clen = GetClassNameW(hwnd, &mut cls_buf);
        let class_name = if clen > 0 {
            String::from_utf16_lossy(&cls_buf[..clen as usize])
        } else {
            String::new()
        };

        let tl = title.to_lowercase();
        let (source, action) = if proc_name == "winrar" {
            (
                "WinRAR",
                if tl.contains("comp") || tl.contains("add") {
                    "TransferCompressing"
                } else {
                    "TransferExtracting"
                },
            )
        } else if proc_name == "7zg" || proc_name == "7zfm" {
            (
                "7-Zip",
                if tl.contains("comp") || tl.contains("add") {
                    "TransferCompressing"
                } else {
                    "TransferExtracting"
                },
            )
        } else if proc_name == "explorer" && class_name == "OperationStatusWindow" {
            (
                "Explorer",
                if tl.contains("extra") {
                    "TransferExtracting"
                } else {
                    "TransferCopying"
                },
            )
        } else if proc_name == "qbittorrent" {
            ("qBittorrent", "TransferDownloading")
        } else if proc_name == "idman" {
            ("IDM", "TransferDownloading")
        } else if proc_name == "fdm" {
            ("FDM", "TransferDownloading")
        } else if proc_name == "epicgameslauncher" {
            ("Epic Games", "TransferDownloading")
        } else if proc_name == "steam" {
            ("Steam", "TransferDownloading")
        } else {
            return BOOL(1);
        };

        let cleaned = ctx
            .pct_re
            .replace_all(&title, "")
            .replace("Concluído", "")
            .replace("Complete", "")
            .replace("Completado", "")
            .replace("- 7-Zip", "")
            .replace("- WinRAR", "")
            .trim_matches(|c: char| c.is_whitespace() || matches!(c, '-' | '–' | ':' | '|'))
            .to_string();

        ctx.result = Some(TransferSnapshot {
            is_active: true,
            source_app: source.to_string(),
            action_key: action.to_string(),
            item_name: if cleaned.is_empty() {
                source.to_string()
            } else {
                cleaned
            },
            percent: pct.clamp(0.0, 100.0),
            icon_data_url: extract_exe_icon_data_url(&exe_path),
        });
        BOOL(0)
    }

    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut ctx as *mut EnumCtx as isize));
    }
    ctx.result
}

fn get_process_info(pid: u32) -> Option<(String, String)> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 512];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut size).is_ok();
        let _ = windows::Win32::Foundation::CloseHandle(h);
        if !ok {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..size as usize]);
        let stem = PathBuf::from(&path)
            .file_stem()
            .and_then(|s| s.to_str())
            .map(|s| s.to_string())?;
        Some((stem, path))
    }
}

fn find_steam_exe() -> Option<String> {
    if let Some(reg_path) = read_steam_reg_path() {
        let p = PathBuf::from(reg_path.replace('/', "\\")).join("steam.exe");
        if p.exists() {
            return Some(p.display().to_string());
        }
    }
    if let Ok(pf86) = std::env::var("ProgramFiles(x86)") {
        let p = PathBuf::from(pf86).join("Steam").join("steam.exe");
        if p.exists() {
            return Some(p.display().to_string());
        }
    }
    None
}

fn scan_steam_downloads() -> Option<TransferSnapshot> {
    let libs = find_steam_libraries();
    let now = SystemTime::now();
    let re_name = Regex::new(r#"(?i)"name"\s+"([^"]+)""#).ok()?;
    let re_btd = Regex::new(r#"(?i)"BytesToDownload"\s+"(\d+)""#).ok()?;
    let re_bd = Regex::new(r#"(?i)"BytesDownloaded"\s+"(\d+)""#).ok()?;
    let re_bts = Regex::new(r#"(?i)"BytesToStage"\s+"(\d+)""#).ok()?;
    let re_bs = Regex::new(r#"(?i)"BytesStaged"\s+"(\d+)""#).ok()?;

    for lib in libs {
        let Ok(entries) = fs::read_dir(&lib) else {
            continue;
        };
        for entry in entries.flatten() {
            let fname = entry.file_name().to_string_lossy().to_string();
            if !fname.starts_with("appmanifest_") || !fname.ends_with(".acf") {
                continue;
            }
            let Ok(meta) = entry.metadata() else { continue };
            let Ok(modified) = meta.modified() else { continue };
            if now.duration_since(modified).unwrap_or(Duration::from_secs(999)) > Duration::from_secs(30) {
                continue;
            }
            let Ok(content) = fs::read_to_string(entry.path()) else {
                continue;
            };

            let btd: u64 = re_btd.captures(&content).and_then(|c| c[1].parse().ok()).unwrap_or(0);
            let bd: u64 = re_bd.captures(&content).and_then(|c| c[1].parse().ok()).unwrap_or(0);
            let bts: u64 = re_bts.captures(&content).and_then(|c| c[1].parse().ok()).unwrap_or(0);
            let bs: u64 = re_bs.captures(&content).and_then(|c| c[1].parse().ok()).unwrap_or(0);

            let (pct, action) = if btd > 0 && bd < btd {
                ((bd as f64 * 100.0) / btd as f64, "TransferDownloading")
            } else if bts > 0 && bs < bts {
                ((bs as f64 * 100.0) / bts as f64, "TransferInstalling")
            } else {
                continue;
            };

            if (0.0..100.0).contains(&pct) {
                let name = re_name
                    .captures(&content)
                    .map(|c| c[1].to_string())
                    .unwrap_or_else(|| "Steam".to_string());
                let steam_icon = find_steam_exe()
                    .as_deref()
                    .and_then(extract_exe_icon_data_url);
                return Some(TransferSnapshot {
                    is_active: true,
                    source_app: "Steam".to_string(),
                    action_key: action.to_string(),
                    item_name: name,
                    percent: pct,
                    icon_data_url: steam_icon,
                });
            }
        }
    }
    None
}

fn find_steam_libraries() -> Vec<PathBuf> {
    let mut roots = HashSet::new();
    if let Some(reg_path) = read_steam_reg_path() {
        roots.insert(PathBuf::from(reg_path.replace('/', "\\")));
    }
    if let Ok(pf86) = std::env::var("ProgramFiles(x86)") {
        let p = PathBuf::from(pf86).join("Steam");
        if p.exists() {
            roots.insert(p);
        }
    }

    let mut apps_dirs = Vec::new();
    let re_path = Regex::new(r#"(?i)"path"\s+"([^"]+)""#).unwrap();

    for root in roots {
        let main_apps = root.join("steamapps");
        if main_apps.exists() {
            apps_dirs.push(main_apps.clone());
            let vdf = main_apps.join("libraryfolders.vdf");
            if let Ok(text) = fs::read_to_string(&vdf) {
                for cap in re_path.captures_iter(&text) {
                    let lib = PathBuf::from(cap[1].replace("\\\\", "\\")).join("steamapps");
                    if lib.exists() && !apps_dirs.contains(&lib) {
                        apps_dirs.push(lib);
                    }
                }
            }
        }
    }
    apps_dirs
}

fn read_steam_reg_path() -> Option<String> {
    unsafe {
        let mut hkey = HKEY::default();
        let sub: Vec<u16> = "Software\\Valve\\Steam\0".encode_utf16().collect();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(sub.as_ptr()), 0, KEY_READ, &mut hkey).is_err() {
            return None;
        }
        let val_name: Vec<u16> = "SteamPath\0".encode_utf16().collect();
        let mut buf = [0u16; 512];
        let mut size = (buf.len() * 2) as u32;
        let ok = RegQueryValueExW(
            hkey,
            PCWSTR(val_name.as_ptr()),
            None,
            None,
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut size),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        if !ok || size < 2 {
            return None;
        }
        let len = (size as usize / 2).saturating_sub(1);
        Some(String::from_utf16_lossy(&buf[..len]))
    }
}
