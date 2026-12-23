use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub glass_opacity_percent: i32,
    pub language: String,
    #[serde(default = "default_theme")]
    pub theme: String,
    pub show_clock_in_app_mode: bool,
    pub show_weather_next_to_clock: bool,
    pub show_transfer_progress: bool,
    pub transfer_display_style: String,
    #[serde(default = "default_transfer_mode")]
    pub transfer_display_mode: String,
    #[serde(default = "default_transfer_interval")]
    pub transfer_interval_sec: i32,
    #[serde(default = "default_transfer_duration")]
    pub transfer_duration_sec: i32,
    #[serde(default = "default_notification_duration")]
    pub notification_duration_sec: i32,
    #[serde(default = "default_true")]
    pub show_low_battery_warning: bool,
    #[serde(default = "default_battery_mode")]
    pub battery_display_mode: String, // "LowOnly" | "Always"
    #[serde(default)]
    pub hidden_battery_devices: Vec<String>,
}

fn default_theme() -> String {
    "liquid-glass".to_string()
}

fn default_transfer_mode() -> String {
    "Always".to_string()
}

fn default_transfer_interval() -> i32 {
    20
}

fn default_transfer_duration() -> i32 {
    5
}

fn default_notification_duration() -> i32 {
    4
}

fn default_true() -> bool {
    true
}

fn default_battery_mode() -> String {
    "LowOnly".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            glass_opacity_percent: 32,
            language: "pt-BR".to_string(),
            theme: default_theme(),
            show_clock_in_app_mode: false,
            show_weather_next_to_clock: false,
            show_transfer_progress: true,
            transfer_display_style: "Normal".to_string(),
            transfer_display_mode: default_transfer_mode(),
            transfer_interval_sec: default_transfer_interval(),
            transfer_duration_sec: default_transfer_duration(),
            notification_duration_sec: default_notification_duration(),
            show_low_battery_warning: true,
            battery_display_mode: default_battery_mode(),
            hidden_battery_devices: Vec::new(),
        }
    }
}

impl AppSettings {
    pub fn sanitize(&mut self) {
        self.glass_opacity_percent = self.glass_opacity_percent.clamp(10, 95);
        if !matches!(self.language.as_str(), "pt-BR" | "en" | "es") {
            self.language = "pt-BR".to_string();
        }
        if self.theme.trim().is_empty() {
            self.theme = default_theme();
        }
        if !matches!(
            self.transfer_display_style.as_str(),
            "Normal" | "CompactBar" | "InlinePill"
        ) {
            self.transfer_display_style = "Normal".to_string();
        }
        if !matches!(self.transfer_display_mode.as_str(), "Always" | "Periodic") {
            self.transfer_display_mode = default_transfer_mode();
        }
        self.transfer_interval_sec = self.transfer_interval_sec.clamp(10, 180);
        self.transfer_duration_sec = self.transfer_duration_sec.clamp(3, 30);
        self.notification_duration_sec = self.notification_duration_sec.clamp(2, 15);
        if !matches!(self.battery_display_mode.as_str(), "LowOnly" | "Always") {
            self.battery_display_mode = default_battery_mode();
        }
    }
}

pub fn settings_path() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(base)
        .join("DynamicIslandRust")
        .join("settings.json")
}

pub fn load_settings() -> AppSettings {
    let path = settings_path();
    if let Ok(content) = fs::read_to_string(&path) {
        if let Ok(mut parsed) = serde_json::from_str::<AppSettings>(&content) {
            parsed.sanitize();
            return parsed;
        }
    }
    AppSettings::default()
}

pub fn save_settings(settings: &AppSettings) {
    let path = settings_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        let _ = fs::write(path, json);
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "DynamicIslandRust";

pub fn is_startup_enabled() -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        let subkey = to_wide(RUN_KEY);
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let name = to_wide(VALUE_NAME);
        let mut size = 0u32;
        let exists = RegQueryValueExW(
            hkey,
            PCWSTR(name.as_ptr()),
            None,
            None,
            None,
            Some(&mut size),
        )
        .is_ok()
            && size > 2;
        let _ = RegCloseKey(hkey);
        exists
    }
}

pub fn set_startup_enabled(enable: bool) -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        let subkey = to_wide(RUN_KEY);
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
        .is_err()
        {
            return false;
        }

        let name = to_wide(VALUE_NAME);
        let ok = if enable {
            let exe = std::env::current_exe()
                .ok()
                .map(|p| format!("\"{}\"", p.display()))
                .unwrap_or_default();
            if exe.is_empty() {
                false
            } else {
                let wide_val = to_wide(&exe);
                let bytes = std::slice::from_raw_parts(
                    wide_val.as_ptr() as *const u8,
                    wide_val.len() * 2,
                );
                RegSetValueExW(hkey, PCWSTR(name.as_ptr()), 0, REG_SZ, Some(bytes)).is_ok()
            }
        } else {
            let _ = RegDeleteValueW(hkey, PCWSTR(name.as_ptr()));
            true
        };

        let _ = RegCloseKey(hkey);
        let _ = PWSTR::null();
        ok
    }
}
