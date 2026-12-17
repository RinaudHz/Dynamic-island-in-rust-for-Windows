#![windows_subsystem = "windows"]

use base64::Engine;
use serde::Deserialize;
use serde_json::json;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;
use tao::dpi::{LogicalPosition, LogicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::windows::WindowBuilderExtWindows;
use tao::window::WindowBuilder;
use windows::core::PCWSTR;
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
use wry::{WebContext, WebViewBuilder};

const INSTALLER_HTML: &str = include_str!("../../ui/installer.html");
const APP_EXE_BYTES: &[u8] = include_bytes!("../../target/release/dynamic-island-rust.exe");
const APP_ICO_BYTES: &[u8] = include_bytes!("../../assets/app.ico");
const APP_PNG_BYTES: &[u8] = include_bytes!("../../assets/app.png");

const CREATE_NO_WINDOW: u32 = 0x08000000;
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const UNINSTALL_KEY: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\DynamicIslandRust";
const VALUE_NAME: &str = "DynamicIslandRust";

#[derive(Debug)]
enum SetupEvent {
    Ready,
    Drag,
    Install(InstallOpts),
    Uninstall,
    Done(bool, String, String),
    Close,
}

#[derive(Debug, Deserialize)]
struct IpcMsg {
    action: String,
    value: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct InstallOpts {
    language: String,
    startup: bool,
    desktop_shortcut: bool,
    start_menu_shortcut: bool,
    launch_after: bool,
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn install_dir() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(base).join("Programs").join("DynamicIslandRust")
}

fn installed_exe_path() -> PathBuf {
    install_dir().join("dynamic-island-rust.exe")
}

fn desktop_shortcut_path() -> PathBuf {
    let profile = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(profile)
        .join("Desktop")
        .join("Dynamic Island.lnk")
}

fn start_menu_shortcut_path() -> PathBuf {
    let appdata = std::env::var("APPDATA").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(appdata)
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
        .join("Dynamic Island.lnk")
}

fn stop_running_app() {
    let _ = Command::new("taskkill")
        .args(["/F", "/IM", "dynamic-island-rust.exe"])
        .creation_flags(CREATE_NO_WINDOW)
        .status();
    thread::sleep(Duration::from_millis(350));
}

fn set_reg_sz(hkey: HKEY, name: &str, value: &str) {
    unsafe {
        let wname = to_wide(name);
        let wval = to_wide(value);
        let bytes = std::slice::from_raw_parts(wval.as_ptr() as *const u8, wval.len() * 2);
        let _ = RegSetValueExW(hkey, PCWSTR(wname.as_ptr()), 0, REG_SZ, Some(bytes));
    }
}

fn set_startup_registry(exe_path: Option<&Path>) {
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
        .is_ok()
        {
            if let Some(p) = exe_path {
                set_reg_sz(hkey, VALUE_NAME, &format!("\"{}\"", p.display()));
            } else {
                let wname = to_wide(VALUE_NAME);
                let _ = RegDeleteValueW(hkey, PCWSTR(wname.as_ptr()));
            }
            let _ = RegCloseKey(hkey);
        }
    }
}

fn register_uninstall_entry(dir: &Path, exe: &Path, ico: &Path) {
    unsafe {
        let mut hkey = HKEY::default();
        let subkey = to_wide(UNINSTALL_KEY);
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
        .is_ok()
        {
            set_reg_sz(hkey, "DisplayName", "Dynamic Island (Rust)");
            set_reg_sz(hkey, "DisplayVersion", env!("CARGO_PKG_VERSION"));
            set_reg_sz(hkey, "Publisher", "RinaudHz");
            set_reg_sz(hkey, "InstallLocation", &dir.display().to_string());
            set_reg_sz(hkey, "DisplayIcon", &ico.display().to_string());
            set_reg_sz(hkey, "UninstallString", &format!("\"{}\"", exe.display()));
            let _ = RegCloseKey(hkey);
        }
    }
}

fn remove_uninstall_entry() {
    unsafe {
        let mut hkey = HKEY::default();
        let parent = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall");
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(parent.as_ptr()),
            0,
            KEY_WRITE,
            &mut hkey,
        )
        .is_ok()
        {
            let sub = to_wide("DynamicIslandRust");
            let _ = RegDeleteTreeW(hkey, PCWSTR(sub.as_ptr()));
            let _ = RegCloseKey(hkey);
        }
    }
}

fn create_shortcut(lnk_path: &Path, target_exe: &Path, icon_path: &Path) {
    let esc = |p: &Path| p.display().to_string().replace('\'', "''");
    let ps = format!(
        "$ws = New-Object -ComObject WScript.Shell; $s = $ws.CreateShortcut('{}'); $s.TargetPath = '{}'; $s.WorkingDirectory = '{}'; $s.IconLocation = '{}'; $s.Description = 'Dynamic Island'; $s.Save()",
        esc(lnk_path),
        esc(target_exe),
        esc(target_exe.parent().unwrap_or(Path::new("."))),
        esc(icon_path)
    );
    let _ = Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

fn save_initial_language(lang: &str) {
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".to_string());
    let dir = PathBuf::from(base).join("DynamicIslandRust");
    let path = dir.join("settings.json");
    let _ = fs::create_dir_all(&dir);
    let mut val = if let Ok(raw) = fs::read_to_string(&path) {
        serde_json::from_str::<serde_json::Value>(&raw).unwrap_or_else(|_| json!({}))
    } else {
        json!({})
    };
    if let Some(obj) = val.as_object_mut() {
        obj.insert("language".to_string(), json!(lang));
        obj.entry("glassOpacityPercent").or_insert(json!(32));
        obj.entry("theme").or_insert(json!("liquid-glass"));
        obj.entry("showClockInAppMode").or_insert(json!(false));
        obj.entry("showWeatherNextToClock").or_insert(json!(false));
        obj.entry("showTransferProgress").or_insert(json!(true));
        obj.entry("transferDisplayStyle").or_insert(json!("Normal"));
    }
    if let Ok(pretty) = serde_json::to_string_pretty(&val) {
        let _ = fs::write(path, pretty);
    }
}

fn perform_install(opts: &InstallOpts) -> Result<(), String> {
    stop_running_app();
    let dir = install_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Erro ao criar pasta: {e}"))?;
    let exe = dir.join("dynamic-island-rust.exe");
    let ico = dir.join("app.ico");

    fs::write(&exe, APP_EXE_BYTES).map_err(|e| format!("Erro ao gravar executável: {e}"))?;
    let _ = fs::write(&ico, APP_ICO_BYTES);

    save_initial_language(&opts.language);
    set_startup_registry(if opts.startup { Some(&exe) } else { None });
    register_uninstall_entry(&dir, &exe, &ico);

    let desk_lnk = desktop_shortcut_path();
    if opts.desktop_shortcut {
        create_shortcut(&desk_lnk, &exe, &ico);
    } else {
        let _ = fs::remove_file(&desk_lnk);
    }

    let menu_lnk = start_menu_shortcut_path();
    if opts.start_menu_shortcut {
        create_shortcut(&menu_lnk, &exe, &ico);
    } else {
        let _ = fs::remove_file(&menu_lnk);
    }

    if opts.launch_after {
        let _ = Command::new(&exe).spawn();
    }
    Ok(())
}

fn perform_uninstall() -> Result<(), String> {
    stop_running_app();
    set_startup_registry(None);
    remove_uninstall_entry();
    let _ = fs::remove_file(desktop_shortcut_path());
    let _ = fs::remove_file(start_menu_shortcut_path());
    let dir = install_dir();
    if dir.exists() {
        let _ = fs::remove_dir_all(&dir);
    }
    Ok(())
}

fn main() {
    let event_loop = EventLoopBuilder::<SetupEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let win_w = 510.0;
    let win_h = 620.0;
    let (sx, sy) = unsafe { (GetSystemMetrics(SM_CXSCREEN) as f64, GetSystemMetrics(SM_CYSCREEN) as f64) };
    let pos_x = ((sx - win_w) / 2.0).max(20.0).round();
    let pos_y = ((sy - win_h) / 2.0).max(20.0).round();

    let window = WindowBuilder::new()
        .with_title("Dynamic Island — Instalador")
        .with_decorations(false)
        .with_transparent(true)
        .with_undecorated_shadow(false)
        .with_no_redirection_bitmap(true)
        .with_resizable(false)
        .with_inner_size(LogicalSize::new(win_w, win_h))
        .with_position(LogicalPosition::new(pos_x, pos_y))
        .build(&event_loop)
        .expect("Failed to create installer window");

    let wv_data_dir = std::path::PathBuf::from(
        std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".to_string()),
    )
    .join("DynamicIslandRust")
    .join("SetupWebView2");
    let _ = fs::create_dir_all(&wv_data_dir);
    let mut web_context = WebContext::new(Some(wv_data_dir));

    let ipc_proxy = proxy.clone();
    let webview = WebViewBuilder::with_web_context(&mut web_context)
        .with_transparent(true)
        .with_background_color((0, 0, 0, 0))
        .with_html(INSTALLER_HTML)
        .with_ipc_handler(move |req| {
            if let Ok(msg) = serde_json::from_str::<IpcMsg>(req.body()) {
                match msg.action.as_str() {
                    "ready" => {
                        let _ = ipc_proxy.send_event(SetupEvent::Ready);
                    }
                    "drag" => {
                        let _ = ipc_proxy.send_event(SetupEvent::Drag);
                    }
                    "install" => {
                        if let Some(v) = msg.value {
                            if let Ok(opts) = serde_json::from_value::<InstallOpts>(v) {
                                let _ = ipc_proxy.send_event(SetupEvent::Install(opts));
                            }
                        }
                    }
                    "uninstall" => {
                        let _ = ipc_proxy.send_event(SetupEvent::Uninstall);
                    }
                    "close" => {
                        let _ = ipc_proxy.send_event(SetupEvent::Close);
                    }
                    _ => {}
                }
            }
        })
        .build(&window)
        .expect("Failed to create installer WebView2");

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *control_flow = ControlFlow::Exit,
            Event::UserEvent(ev) => match ev {
                SetupEvent::Ready => {
                    let logo_b64 = base64::engine::general_purpose::STANDARD.encode(APP_PNG_BYTES);
                    let payload = json!({
                        "installed": installed_exe_path().exists(),
                        "installDir": install_dir().display().to_string(),
                        "logoDataUrl": format!("data:image/png;base64,{logo_b64}")
                    });
                    let _ = webview.evaluate_script(&format!("window.__initSetup({payload})"));
                }
                SetupEvent::Drag => {
                    let _ = window.drag_window();
                }
                SetupEvent::Install(opts) => {
                    let p = proxy.clone();
                    thread::spawn(move || match perform_install(&opts) {
                        Ok(()) => {
                            let _ = p.send_event(SetupEvent::Done(
                                true,
                                "install".into(),
                                String::new(),
                            ));
                        }
                        Err(err) => {
                            let _ = p.send_event(SetupEvent::Done(false, "install".into(), err));
                        }
                    });
                }
                SetupEvent::Uninstall => {
                    let p = proxy.clone();
                    thread::spawn(move || match perform_uninstall() {
                        Ok(()) => {
                            let _ = p.send_event(SetupEvent::Done(
                                true,
                                "uninstall".into(),
                                String::new(),
                            ));
                        }
                        Err(err) => {
                            let _ = p.send_event(SetupEvent::Done(false, "uninstall".into(), err));
                        }
                    });
                }
                SetupEvent::Done(ok, kind, error) => {
                    let payload = json!({ "ok": ok, "kind": kind, "error": error });
                    let _ = webview.evaluate_script(&format!("window.__setupDone({payload})"));
                }
                SetupEvent::Close => {
                    *control_flow = ControlFlow::Exit;
                }
            },
            _ => {}
        }
    });
}
