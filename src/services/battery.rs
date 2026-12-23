use serde::Serialize;
use serde_json::Value;
use std::ffi::{c_char, CStr};
use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;
use windows::core::{PCSTR, PCWSTR};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

const BATTERYHUB_DLL_BYTES: &[u8] =
    include_bytes!("../../vendor/batteryhub-sdk/batteryhub_ffi.dll");
const LOW_BATTERY_THRESHOLD: u8 = 20;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatteryDeviceInfo {
    pub id: String,
    pub device_name: String,
    pub device_kind: String, // "mouse" | "headset" | "keyboard" | "gamepad" | "phone" | "generic"
    pub percent: u8,
    pub charging: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LowBatterySnapshot {
    pub devices: Vec<BatteryDeviceInfo>,
    pub all_devices: Vec<BatteryDeviceInfo>,
}

type FnPollJson = unsafe extern "C" fn() -> *mut c_char;
type FnFreeString = unsafe extern "C" fn(*mut c_char);

struct FfiApi {
    poll_json: FnPollJson,
    free_string: FnFreeString,
}

static FFI_API: OnceLock<Option<FfiApi>> = OnceLock::new();

fn ensure_dll_path() -> Option<PathBuf> {
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".to_string());
    let dir = PathBuf::from(base).join("DynamicIslandRust");
    let _ = fs::create_dir_all(&dir);
    let dll_path = dir.join("batteryhub_ffi.dll");

    let needs_write = match fs::metadata(&dll_path) {
        Ok(m) => m.len() != BATTERYHUB_DLL_BYTES.len() as u64,
        Err(_) => true,
    };
    if needs_write {
        let _ = fs::write(&dll_path, BATTERYHUB_DLL_BYTES);
    }
    if dll_path.exists() {
        Some(dll_path)
    } else {
        None
    }
}

fn load_ffi() -> Option<&'static FfiApi> {
    FFI_API
        .get_or_init(|| {
            let dll_path = ensure_dll_path()?;
            let wide: Vec<u16> = dll_path
                .to_string_lossy()
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            unsafe {
                let hmod = LoadLibraryW(PCWSTR(wide.as_ptr())).ok()?;
                let p_poll =
                    GetProcAddress(hmod, PCSTR(b"batteryhub_poll_json\0".as_ptr()))?;
                let p_free =
                    GetProcAddress(hmod, PCSTR(b"batteryhub_free_string\0".as_ptr()))?;
                Some(FfiApi {
                    poll_json: std::mem::transmute(p_poll),
                    free_string: std::mem::transmute(p_free),
                })
            }
        })
        .as_ref()
}

pub fn scan_all_batteries() -> Vec<BatteryDeviceInfo> {
    let Some(api) = load_ffi() else {
        return Vec::new();
    };

    let json_str = unsafe {
        let ptr = (api.poll_json)();
        if ptr.is_null() {
            return Vec::new();
        }
        let text = CStr::from_ptr(ptr).to_string_lossy().into_owned();
        (api.free_string)(ptr);
        text
    };

    let Ok(val) = serde_json::from_str::<Value>(&json_str) else {
        return Vec::new();
    };
    let Some(items) = val.get("devices").and_then(|v| v.as_array()) else {
        return Vec::new();
    };

    let mut all = Vec::new();
    for item in items {
        let connected = item
            .get("connected")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let asleep = item
            .get("asleep")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if !connected || asleep {
            continue;
        }

        let pct = item.get("percent").and_then(|v| v.as_i64()).unwrap_or(-1);
        if !(1..=100).contains(&pct) {
            continue;
        }

        let id = item
            .get("key")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let name = item
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("Wireless")
            .trim()
            .to_string();
        let raw_kind = item
            .get("kind")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_lowercase();
        let kind = match raw_kind.as_str() {
            "mouse" => "mouse".to_string(),
            "headset" | "headphones" | "earbuds" | "speaker" => "headset".to_string(),
            "keyboard" => "keyboard".to_string(),
            "gamepad" | "controller" => "gamepad".to_string(),
            "phone" => "phone".to_string(),
            _ => "generic".to_string(),
        };
        let charging = item
            .get("charging")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let stable_id = if id.is_empty() {
            format!("{}|{}", kind, name.to_lowercase())
        } else {
            id
        };

        all.push(BatteryDeviceInfo {
            id: stable_id,
            device_name: name,
            device_kind: kind,
            percent: pct as u8,
            charging,
        });
    }

    all.sort_by_key(|d| d.percent);
    all
}

pub fn filter_for_pill(
    all: &[BatteryDeviceInfo],
    always_show: bool,
    hidden_ids: &[String],
) -> LowBatterySnapshot {
    let mut visible: Vec<BatteryDeviceInfo> = all
        .iter()
        .filter(|d| !hidden_ids.iter().any(|h| h == &d.id))
        .filter(|d| always_show || (!d.charging && d.percent <= LOW_BATTERY_THRESHOLD))
        .cloned()
        .collect();
    visible.truncate(4);

    LowBatterySnapshot {
        devices: visible,
        all_devices: all.to_vec(),
    }
}

pub fn scan_battery(always_show: bool, hidden_ids: &[String]) -> LowBatterySnapshot {
    let all = scan_all_batteries();
    filter_for_pill(&all, always_show, hidden_ids)
}
