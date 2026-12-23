#![windows_subsystem = "windows"]

mod services;

use serde::Deserialize;
use serde_json::json;
use services::battery::LowBatterySnapshot;
use services::lyrics::LyricsResult;
use services::media::MediaSnapshot;
use services::notifications::{AppNotification, NotificationMonitor};
use services::settings::AppSettings;
use services::transfers::TransferSnapshot;
use services::updater::UpdateInfo;
use services::weather::WeatherSnapshot;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tao::dpi::{LogicalPosition, LogicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::windows::{WindowBuilderExtWindows, WindowExtWindows};
use tao::window::{Window, WindowBuilder};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, TrayIconBuilder};
use windows::Win32::Foundation::HWND;
use wry::{WebContext, WebView, WebViewBuilder};

const ISLAND_HTML: &str = include_str!("../ui/island.html");
const SETTINGS_HTML: &str = include_str!("../ui/settings.html");
const APP_ICON_PNG: &[u8] = include_bytes!("../assets/app.png");

const WIN_W: f64 = 660.0;
const WIN_H: f64 = 320.0;

#[derive(Debug)]
enum UserEvent {
    PushState,
    PushLyrics(LyricsResult),
    PushNotification(AppNotification),
    PushUpdateAvailable(UpdateInfo),
    CheckUpdatesManual,
    OpenUrl(String),
    OpenSettings,
    CloseSettings,
    DragSettings,
    ToggleClickThrough,
    EnableClickThrough,
    SetIgnoreCursor(bool),
    MaintainOverlay,
    ExitApp,
    UpdatePillRect(f64, f64, f64),
    MediaCmd(String),
    SetVolume(f32),
    ToggleMute,
    ToggleStartup,
    ShowDesktop,
    TestNotif,
    FetchLyrics(String, String, f64),
    UpdateSettings(AppSettings),
    SettingsReady,
}

#[derive(Deserialize)]
struct IpcMsg {
    action: String,
    value: Option<serde_json::Value>,
}

struct SharedState {
    settings: AppSettings,
    media: MediaSnapshot,
    weather: WeatherSnapshot,
    transfer: TransferSnapshot,
    battery: LowBatterySnapshot,
    desktop_mode: bool,
    startup: bool,
    volume: i32,
    muted: bool,
    click_through_locked: bool,
    pill_rect: (f64, f64, f64), // logical (w, h, top_y)
    win_origin: (i32, i32),     // live physical (x, y) on primary monitor
    dpi_scale: f64,
}

fn load_tray_icon() -> Icon {
    let img = image::load_from_memory(APP_ICON_PNG)
        .expect("Embedded app.png invalid")
        .resize_exact(32, 32, image::imageops::FilterType::Lanczos3)
        .into_rgba8();
    let (w, h) = img.dimensions();
    Icon::from_rgba(img.into_raw(), w, h).expect("Failed to create tray icon")
}

fn eval_js(wv: &WebView, script: &str) {
    let _ = wv.evaluate_script(script);
}

fn main() {
    let _mutex = match services::overlay::acquire_single_instance() {
        Some(h) => h,
        None => return,
    };

    let initial_settings = services::settings::load_settings();

    let shared = Arc::new(Mutex::new(SharedState {
        settings: initial_settings,
        media: MediaSnapshot::default(),
        weather: WeatherSnapshot::default(),
        transfer: TransferSnapshot::default(),
        battery: LowBatterySnapshot::default(),
        desktop_mode: false,
        startup: services::settings::is_startup_enabled(),
        volume: 50,
        muted: false,
        click_through_locked: false,
        pill_rect: (224.0, 34.0, 6.0),
        win_origin: (0, 0),
        dpi_scale: 1.0,
    }));

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let (mon_x, mon_y, mon_w, _) = services::overlay::primary_monitor_rect();
    let win_x = mon_x as f64 + ((mon_w as f64 - WIN_W) / 2.0).round();

    let island_window = WindowBuilder::new()
        .with_title("Dynamic island")
        .with_decorations(false)
        .with_transparent(true)
        .with_undecorated_shadow(false)
        .with_no_redirection_bitmap(true)
        .with_skip_taskbar(true)
        .with_always_on_top(true)
        .with_resizable(false)
        .with_inner_size(LogicalSize::new(WIN_W, WIN_H))
        .with_position(LogicalPosition::new(win_x, mon_y as f64))
        .build(&event_loop)
        .expect("Failed to create Dynamic Island window");

    let island_hwnd = HWND(island_window.hwnd() as *mut _);
    services::overlay::configure_overlay_window(island_hwnd);
    {
        let (ox, oy, sc) = services::overlay::maintain_overlay(island_hwnd, WIN_W, WIN_H);
        let mut st = shared.lock().unwrap();
        st.win_origin = (ox, oy);
        st.dpi_scale = sc;
    }

    let wv_data_dir = std::path::PathBuf::from(
        std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".to_string()),
    )
    .join("DynamicIslandRust")
    .join("WebView2");
    let _ = std::fs::create_dir_all(&wv_data_dir);
    let mut web_context = WebContext::new(Some(wv_data_dir));

    let ipc_proxy = proxy.clone();
    let island_webview = WebViewBuilder::with_web_context(&mut web_context)
        .with_transparent(true)
        .with_background_color((0, 0, 0, 0))
        .with_html(ISLAND_HTML)
        .with_ipc_handler(move |req| {
            if let Ok(msg) = serde_json::from_str::<IpcMsg>(req.body()) {
                match msg.action.as_str() {
                    "ready" => {
                        let _ = ipc_proxy.send_event(UserEvent::PushState);
                    }
                    "pillRect" => {
                        if let Some(v) = msg.value {
                            let w = v.get("w").and_then(|x| x.as_f64()).unwrap_or(224.0);
                            let h = v.get("h").and_then(|x| x.as_f64()).unwrap_or(34.0);
                            let y = v.get("y").and_then(|x| x.as_f64()).unwrap_or(6.0);
                            let _ = ipc_proxy.send_event(UserEvent::UpdatePillRect(w, h, y));
                        }
                    }
                    "media" => {
                        if let Some(cmd) = msg.value.and_then(|v| v.as_str().map(|s| s.to_string())) {
                            let _ = ipc_proxy.send_event(UserEvent::MediaCmd(cmd));
                        }
                    }
                    "setVolume" => {
                        if let Some(vol) = msg.value.and_then(|v| v.as_f64()) {
                            let _ = ipc_proxy.send_event(UserEvent::SetVolume(vol as f32));
                        }
                    }
                    "toggleMute" => {
                        let _ = ipc_proxy.send_event(UserEvent::ToggleMute);
                    }
                    "toggleStartup" => {
                        let _ = ipc_proxy.send_event(UserEvent::ToggleStartup);
                    }
                    "showDesktop" => {
                        let _ = ipc_proxy.send_event(UserEvent::ShowDesktop);
                    }
                    "testNotif" => {
                        let _ = ipc_proxy.send_event(UserEvent::TestNotif);
                    }
                    "enableClickThrough" => {
                        let _ = ipc_proxy.send_event(UserEvent::EnableClickThrough);
                    }
                    "close" => {
                        let _ = ipc_proxy.send_event(UserEvent::ExitApp);
                    }
                    "fetchLyrics" => {
                        if let Some(v) = msg.value {
                            let title = v.get("title").and_then(|x| x.as_str()).unwrap_or("").to_string();
                            let artist = v.get("artist").and_then(|x| x.as_str()).unwrap_or("").to_string();
                            let dur = v.get("durationSec").and_then(|x| x.as_f64()).unwrap_or(0.0);
                            let _ = ipc_proxy.send_event(UserEvent::FetchLyrics(title, artist, dur));
                        }
                    }
                    "openUrl" => {
                        if let Some(url) = msg.value.and_then(|v| v.as_str().map(|s| s.to_string())) {
                            let _ = ipc_proxy.send_event(UserEvent::OpenUrl(url));
                        }
                    }
                    _ => {}
                }
            }
        })
        .build(&island_window)
        .expect("Failed to create WebView2");

    // Always-on System Tray Icon + Native Menu
    let tray_menu = Menu::new();
    let item_noclick = MenuItem::new("Ativar / Desativar Modo Sem Clique", true, None);
    let item_settings = MenuItem::new("Configurações", true, None);
    let item_update = MenuItem::new("Verificar atualizações", true, None);
    let item_exit = MenuItem::new("Sair", true, None);
    let _ = tray_menu.append(&item_noclick);
    let _ = tray_menu.append(&item_settings);
    let _ = tray_menu.append(&item_update);
    let _ = tray_menu.append(&item_exit);

    let id_noclick = item_noclick.id().clone();
    let id_settings = item_settings.id().clone();
    let id_update = item_update.id().clone();
    let id_exit = item_exit.id().clone();

    let _tray_icon = TrayIconBuilder::new()
        .with_menu(Box::new(tray_menu))
        .with_tooltip("Dynamic Island (Rust)")
        .with_icon(load_tray_icon())
        .build()
        .expect("Failed to create system tray icon");

    // Tray menu event listener thread
    let menu_proxy = proxy.clone();
    thread::spawn(move || {
        let rx = MenuEvent::receiver();
        while let Ok(ev) = rx.recv() {
            if ev.id == id_noclick {
                let _ = menu_proxy.send_event(UserEvent::ToggleClickThrough);
            } else if ev.id == id_settings {
                let _ = menu_proxy.send_event(UserEvent::OpenSettings);
            } else if ev.id == id_update {
                let _ = menu_proxy.send_event(UserEvent::CheckUpdatesManual);
            } else if ev.id == id_exit {
                let _ = menu_proxy.send_event(UserEvent::ExitApp);
            }
        }
    });

    // Automatic startup update check (runs once 6s after launch so PC boot/network is ready)
    let upd_proxy = proxy.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(6));
        if let Some(info) = services::updater::check_for_update() {
            let _ = upd_proxy.send_event(UserEvent::PushUpdateAvailable(info));
        }
    });

    // Background poller: Media SMTC + Volume + Desktop Mode + Transfers + Notifications + Weather
    let bg_shared = shared.clone();
    let bg_proxy = proxy.clone();
    let hwnd_raw = island_hwnd.0 as isize;
    thread::spawn(move || {
        let hwnd = HWND(hwnd_raw as *mut _);
        let mut last_thumb_key = String::new();
        let mut last_thumb_url: Option<String> = None;
        let mut notif_monitor = NotificationMonitor::new();
        let mut last_weather_fetch = Instant::now() - Duration::from_secs(9999);
        let mut last_transfer_poll = Instant::now() - Duration::from_secs(10);
        let mut last_battery_poll = Instant::now() - Duration::from_secs(60);
        let mut last_battery_always = false;
        let mut tick = 0u64;

        loop {
            let media = services::media::read_media_snapshot(&mut last_thumb_key, &mut last_thumb_url);
            let (vol, muted) = services::audio::get_volume_and_mute();

            let (want_weather, want_transfer, want_battery, battery_always, hidden_batt, prev_desk) = {
                let st = bg_shared.lock().unwrap();
                (
                    st.settings.show_weather_next_to_clock,
                    st.settings.show_transfer_progress,
                    st.settings.show_low_battery_warning,
                    st.settings.battery_display_mode == "Always",
                    st.settings.hidden_battery_devices.clone(),
                    st.desktop_mode,
                )
            };

            let desk_mode = services::overlay::is_desktop_foreground(hwnd, prev_desk);

            if let Some(notif) = notif_monitor.poll_newest() {
                let _ = bg_proxy.send_event(UserEvent::PushNotification(notif));
            }

            if want_transfer && last_transfer_poll.elapsed() >= Duration::from_millis(1200) {
                last_transfer_poll = Instant::now();
                let tr = services::transfers::scan_active_transfer();
                let mut st = bg_shared.lock().unwrap();
                st.transfer = tr;
            }

            if last_battery_poll.elapsed() >= Duration::from_secs(10)
                || battery_always != last_battery_always
            {
                last_battery_poll = Instant::now();
                last_battery_always = battery_always;
                let batt = services::battery::scan_battery(battery_always, &hidden_batt);
                let mut st = bg_shared.lock().unwrap();
                st.battery = batt;
            }

            if want_weather && last_weather_fetch.elapsed() >= Duration::from_secs(900) {
                last_weather_fetch = Instant::now();
                let w_shared = bg_shared.clone();
                let w_proxy = bg_proxy.clone();
                thread::spawn(move || {
                    if let Some(w) = services::weather::fetch_local_weather() {
                        w_shared.lock().unwrap().weather = w;
                        let _ = w_proxy.send_event(UserEvent::PushState);
                    }
                });
            }

            {
                let mut st = bg_shared.lock().unwrap();
                st.media = media;
                st.volume = vol;
                st.muted = muted;
                st.desktop_mode = desk_mode;
                if !want_transfer {
                    st.transfer = TransferSnapshot::default();
                }
                if !want_battery {
                    st.battery.devices.clear();
                }
            }

            if tick % 2 == 0 {
                let _ = bg_proxy.send_event(UserEvent::MaintainOverlay);
            }
            tick = tick.wrapping_add(1);
            let _ = bg_proxy.send_event(UserEvent::PushState);
            thread::sleep(Duration::from_millis(450));
        }
    });

    // Dynamic click-through hit-test thread (passes clicks outside pill & full intangible mode through to apps behind)
    let hit_shared = shared.clone();
    let hit_proxy = proxy.clone();
    thread::spawn(move || {
        let mut last_ignore = false;
        loop {
            let (locked, (pw, ph, py), (ox, oy), scale) = {
                let st = hit_shared.lock().unwrap();
                (st.click_through_locked, st.pill_rect, st.win_origin, st.dpi_scale)
            };

            let should_ignore = if locked {
                true
            } else {
                let (cx, cy) = services::overlay::get_cursor_pos();
                let left = ox as f64 + ((WIN_W - pw) * scale) / 2.0 - 6.0 * scale;
                let right = left + pw * scale + 12.0 * scale;
                let top = oy as f64 + py * scale - 4.0 * scale;
                let bottom = oy as f64 + (py + ph) * scale + 8.0 * scale;
                let inside = (cx as f64) >= left
                    && (cx as f64) <= right
                    && (cy as f64) >= top
                    && (cy as f64) <= bottom;
                !inside
            };

            if should_ignore != last_ignore {
                last_ignore = should_ignore;
                let _ = hit_proxy.send_event(UserEvent::SetIgnoreCursor(should_ignore));
            }

            thread::sleep(Duration::from_millis(20));
        }
    });

    let mut settings_win: Option<(Window, WebView)> = None;

    event_loop.run(move |event, event_loop_window_target, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                window_id,
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if settings_win.as_ref().map(|(w, _)| w.id()) == Some(window_id) {
                    settings_win = None;
                } else {
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::WindowEvent {
                window_id,
                event: WindowEvent::Moved(_) | WindowEvent::ScaleFactorChanged { .. },
                ..
            } if window_id == island_window.id() => {
                let (ox, oy, sc) = services::overlay::maintain_overlay(island_hwnd, WIN_W, WIN_H);
                let mut st = shared.lock().unwrap();
                st.win_origin = (ox, oy);
                st.dpi_scale = sc;
            }
            Event::Resumed => {
                let (ox, oy, sc) = services::overlay::maintain_overlay(island_hwnd, WIN_W, WIN_H);
                let mut st = shared.lock().unwrap();
                st.win_origin = (ox, oy);
                st.dpi_scale = sc;
            }
            Event::UserEvent(ev) => match ev {
                UserEvent::PushState => {
                    let payload = {
                        let st = shared.lock().unwrap();
                        json!({
                            "type": "state",
                            "settings": st.settings,
                            "media": st.media,
                            "weather": st.weather,
                            "transfer": st.transfer,
                            "battery": st.battery,
                            "desktopMode": st.desktop_mode,
                            "startup": st.startup,
                            "volume": st.volume,
                            "muted": st.muted,
                            "clickThrough": st.click_through_locked
                        })
                    };
                    eval_js(&island_webview, &format!("window.__onRustEvent({payload})"));
                }
                UserEvent::PushLyrics(lyrics) => {
                    let payload = json!({ "type": "lyrics", "lyrics": lyrics });
                    eval_js(&island_webview, &format!("window.__onRustEvent({payload})"));
                }
                UserEvent::PushNotification(notif) => {
                    let payload = json!({ "type": "notification", "notification": notif });
                    eval_js(&island_webview, &format!("window.__onRustEvent({payload})"));
                }
                UserEvent::PushUpdateAvailable(info) => {
                    let payload = json!({ "type": "update", "update": info });
                    eval_js(&island_webview, &format!("window.__onRustEvent({payload})"));
                }
                UserEvent::CheckUpdatesManual => {
                    let p = proxy.clone();
                    let lang = shared.lock().unwrap().settings.language.clone();
                    thread::spawn(move || {
                        if let Some(info) = services::updater::check_for_update() {
                            let _ = p.send_event(UserEvent::PushUpdateAvailable(info));
                        } else {
                            let (title, body) = match lang.as_str() {
                                "en" => ("You're up to date!", concat!("Dynamic island v", env!("CARGO_PKG_VERSION"), " is the latest version.")),
                                "es" => ("¡Estás al día!", concat!("Dynamic island v", env!("CARGO_PKG_VERSION"), " es la versión más reciente.")),
                                _ => ("Tudo atualizado!", concat!("Você já está na versão mais recente (v", env!("CARGO_PKG_VERSION"), ").")),
                            };
                            let _ = p.send_event(UserEvent::PushNotification(AppNotification {
                                app_name: "Dynamic island".into(),
                                title: title.into(),
                                body: body.into(),
                                icon_data_url: None,
                            }));
                        }
                    });
                }
                UserEvent::OpenUrl(url) => {
                    services::updater::open_url_in_browser(&url);
                }
                UserEvent::UpdatePillRect(w, h, y) => {
                    shared.lock().unwrap().pill_rect = (w, h, y);
                }
                UserEvent::MediaCmd(cmd) => {
                    thread::spawn(move || services::media::media_command(&cmd));
                }
                UserEvent::SetVolume(vol) => {
                    shared.lock().unwrap().volume = vol.round() as i32;
                    thread::spawn(move || services::audio::set_volume_percent(vol));
                }
                UserEvent::ToggleMute => {
                    let s = shared.clone();
                    let p = proxy.clone();
                    thread::spawn(move || {
                        let (v, m) = services::audio::toggle_mute();
                        let mut st = s.lock().unwrap();
                        st.volume = v;
                        st.muted = m;
                        let _ = p.send_event(UserEvent::PushState);
                    });
                }
                UserEvent::ToggleStartup => {
                    let next = !services::settings::is_startup_enabled();
                    services::settings::set_startup_enabled(next);
                    shared.lock().unwrap().startup = services::settings::is_startup_enabled();
                    let _ = proxy.send_event(UserEvent::PushState);
                    if let Some((_, ref swv)) = settings_win {
                        let payload = {
                            let st = shared.lock().unwrap();
                            json!({ "settings": st.settings, "startup": st.startup })
                        };
                        eval_js(swv, &format!("window.__initSettings({payload})"));
                    }
                }
                UserEvent::ShowDesktop => {
                    services::overlay::toggle_show_desktop();
                }
                UserEvent::TestNotif => {
                    let lang = shared.lock().unwrap().settings.language.clone();
                    let (title, body) = match lang.as_str() {
                        "en" => ("New notification received", "Dynamic Island expands smoothly and returns after 4 seconds."),
                        "es" => ("Nueva notificación recibida", "Dynamic Island se expande y vuelve a la normalidad en 4 segundos."),
                        _ => ("Nova notificação recebida", "O Dynamic Island expande suavemente e volta ao normal em 4 segundos."),
                    };
                    let _ = proxy.send_event(UserEvent::PushNotification(AppNotification {
                        app_name: "Dynamic Island".into(),
                        title: title.into(),
                        body: body.into(),
                        icon_data_url: None,
                    }));
                }
                UserEvent::FetchLyrics(title, artist, dur) => {
                    let p = proxy.clone();
                    thread::spawn(move || {
                        let res = services::lyrics::fetch_lyrics(&title, &artist, dur);
                        let _ = p.send_event(UserEvent::PushLyrics(res));
                    });
                }
                UserEvent::SetIgnoreCursor(ignore) => {
                    let _ = island_window.set_ignore_cursor_events(ignore);
                    services::overlay::set_click_through(island_hwnd, ignore);
                }
                UserEvent::MaintainOverlay => {
                    let (ox, oy, sc) =
                        services::overlay::maintain_overlay(island_hwnd, WIN_W, WIN_H);
                    let mut st = shared.lock().unwrap();
                    st.win_origin = (ox, oy);
                    st.dpi_scale = sc;
                }
                UserEvent::EnableClickThrough => {
                    shared.lock().unwrap().click_through_locked = true;
                    let _ = island_window.set_ignore_cursor_events(true);
                    services::overlay::set_click_through(island_hwnd, true);
                    eval_js(&island_webview, r#"window.__onRustEvent({"type":"collapse"})"#);
                    let _ = proxy.send_event(UserEvent::PushState);
                }
                UserEvent::ToggleClickThrough => {
                    let mut st = shared.lock().unwrap();
                    st.click_through_locked = !st.click_through_locked;
                    let locked = st.click_through_locked;
                    drop(st);
                    let _ = island_window.set_ignore_cursor_events(locked);
                    services::overlay::set_click_through(island_hwnd, locked);
                    if locked {
                        eval_js(&island_webview, r#"window.__onRustEvent({"type":"collapse"})"#);
                    } else {
                        eval_js(&island_webview, r#"window.__onRustEvent({"type":"pulse"})"#);
                    }
                    let _ = proxy.send_event(UserEvent::PushState);
                }
                UserEvent::OpenSettings => {
                    if let Some((ref w, _)) = settings_win {
                        w.set_focus();
                    } else if let Ok(win) = WindowBuilder::new()
                        .with_title("Configurações — Dynamic Island")
                        .with_decorations(false)
                        .with_transparent(true)
                        .with_undecorated_shadow(false)
                        .with_no_redirection_bitmap(true)
                        .with_always_on_top(true)
                        .with_resizable(false)
                        .with_inner_size(LogicalSize::new(530.0, 690.0))
                        .build(event_loop_window_target)
                    {
                        let s_proxy = proxy.clone();
                        if let Ok(wv) = WebViewBuilder::with_web_context(&mut web_context)
                            .with_transparent(true)
                            .with_background_color((0, 0, 0, 0))
                            .with_html(SETTINGS_HTML)
                            .with_ipc_handler(move |req| {
                                if let Ok(msg) = serde_json::from_str::<IpcMsg>(req.body()) {
                                    match msg.action.as_str() {
                                        "settingsReady" => {
                                            let _ = s_proxy.send_event(UserEvent::SettingsReady);
                                        }
                                        "updateSettings" => {
                                            if let Some(v) = msg.value {
                                                if let Ok(mut s) = serde_json::from_value::<AppSettings>(v) {
                                                    s.sanitize();
                                                    let _ = s_proxy.send_event(UserEvent::UpdateSettings(s));
                                                }
                                            }
                                        }
                                        "toggleStartup" => {
                                            let _ = s_proxy.send_event(UserEvent::ToggleStartup);
                                        }
                                        "closeSettings" => {
                                            let _ = s_proxy.send_event(UserEvent::CloseSettings);
                                        }
                                        "dragSettings" => {
                                            let _ = s_proxy.send_event(UserEvent::DragSettings);
                                        }
                                        _ => {}
                                    }
                                }
                            })
                            .build(&win)
                        {
                            settings_win = Some((win, wv));
                        }
                    }
                }
                UserEvent::SettingsReady => {
                    if let Some((_, ref swv)) = settings_win {
                        let payload = {
                            let st = shared.lock().unwrap();
                            json!({
                                "settings": st.settings,
                                "startup": st.startup,
                                "batteryDevices": st.battery.all_devices
                            })
                        };
                        eval_js(swv, &format!("window.__initSettings({payload})"));
                    }
                }
                UserEvent::UpdateSettings(new_settings) => {
                    let fetch_w = new_settings.show_weather_next_to_clock;
                    services::settings::save_settings(&new_settings);
                    {
                        let mut st = shared.lock().unwrap();
                        let all_batt = st.battery.all_devices.clone();
                        if new_settings.show_low_battery_warning {
                            st.battery = services::battery::filter_for_pill(
                                &all_batt,
                                new_settings.battery_display_mode == "Always",
                                &new_settings.hidden_battery_devices,
                            );
                        } else {
                            st.battery.devices.clear();
                        }
                        st.settings = new_settings;
                    }
                    let _ = proxy.send_event(UserEvent::PushState);
                    if fetch_w {
                        let w_shared = shared.clone();
                        let w_proxy = proxy.clone();
                        thread::spawn(move || {
                            if let Some(w) = services::weather::fetch_local_weather() {
                                w_shared.lock().unwrap().weather = w;
                                let _ = w_proxy.send_event(UserEvent::PushState);
                            }
                        });
                    }
                }
                UserEvent::CloseSettings => {
                    settings_win = None;
                }
                UserEvent::DragSettings => {
                    if let Some((ref w, _)) = settings_win {
                        let _ = w.drag_window();
                    }
                }
                UserEvent::ExitApp => {
                    *control_flow = ControlFlow::Exit;
                }
            },
            _ => {}
        }
    });
}
