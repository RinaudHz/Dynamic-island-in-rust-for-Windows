use windows::core::PCWSTR;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcessId};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_D, VK_LWIN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetCursorPos, GetForegroundWindow, GetSystemMetrics, GetWindowLongW,
    GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetWindowLongW,
    SetWindowPos, ShowWindow, GWL_EXSTYLE, HWND_TOPMOST, SM_CXSCREEN, SM_CYSCREEN,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_SHOWNOACTIVATE,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};

pub fn acquire_single_instance() -> Option<HANDLE> {
    unsafe {
        let name: Vec<u16> = "Local\\DynamicIslandRust_SingleInstance\0"
            .encode_utf16()
            .collect();
        let handle = CreateMutexW(None, true, PCWSTR(name.as_ptr())).ok()?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return None;
        }
        Some(handle)
    }
}

pub fn primary_monitor_rect() -> (i32, i32, i32, i32) {
    unsafe {
        let hmon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        if !hmon.is_invalid() {
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(hmon, &mut info).as_bool() {
                let r = info.rcMonitor;
                let w = r.right - r.left;
                let h = r.bottom - r.top;
                if w > 0 && h > 0 {
                    return (r.left, r.top, w, h);
                }
            }
        }
        let w = GetSystemMetrics(SM_CXSCREEN).max(800);
        let h = GetSystemMetrics(SM_CYSCREEN).max(600);
        (0, 0, w, h)
    }
}

pub fn window_dpi_scale(hwnd: HWND) -> f64 {
    unsafe {
        let dpi = GetDpiForWindow(hwnd);
        if dpi >= 96 {
            (dpi as f64) / 96.0
        } else {
            1.0
        }
    }
}

pub fn configure_overlay_window(hwnd: HWND) {
    unsafe {
        let mut ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
        ex |= (WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE).0 as i32;
        SetWindowLongW(hwnd, GWL_EXSTYLE, ex);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
        );
    }
}

/// Must be called on the main UI thread.
/// Re-anchors the overlay to the top-center of the primary monitor (recovering from sleep,
/// hibernation, monitor disconnect/reconnect, or DPI/resolution change) and re-asserts TOPMOST
/// + visibility if Windows or a fullscreen/UWP app hid, minimized, or pushed it behind.
pub fn maintain_overlay(hwnd: HWND, logical_w: f64, logical_h: f64) -> (i32, i32, f64) {
    unsafe {
        let (mon_x, mon_y, mon_w, _mon_h) = primary_monitor_rect();
        let scale = window_dpi_scale(hwnd);
        let phys_w = (logical_w * scale).round() as i32;
        let phys_h = (logical_h * scale).round() as i32;
        let target_x = mon_x + ((mon_w - phys_w) / 2);
        let target_y = mon_y;

        let mut ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let required = (WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE).0 as i32;
        if (ex & required) != required {
            ex |= required;
            SetWindowLongW(hwnd, GWL_EXSTYLE, ex);
        }

        let hidden_or_min = !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool();
        if hidden_or_min {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }

        let mut rect = RECT::default();
        let drifted = if GetWindowRect(hwnd, &mut rect).is_ok() {
            let cur_w = rect.right - rect.left;
            let cur_h = rect.bottom - rect.top;
            (rect.left - target_x).abs() > 2
                || (rect.top - target_y).abs() > 2
                || (cur_w - phys_w).abs() > 2
                || (cur_h - phys_h).abs() > 2
        } else {
            true
        };

        if drifted || hidden_or_min {
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                target_x,
                target_y,
                phys_w,
                phys_h,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        } else {
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }

        (target_x, target_y, scale)
    }
}

pub fn set_click_through(hwnd: HWND, enabled: bool) {
    unsafe {
        let mut ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
        if enabled {
            ex |= WS_EX_TRANSPARENT.0 as i32;
        } else {
            ex &= !(WS_EX_TRANSPARENT.0 as i32);
        }
        SetWindowLongW(hwnd, GWL_EXSTYLE, ex);
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

pub fn get_cursor_pos() -> (i32, i32) {
    unsafe {
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_ok() {
            (pt.x, pt.y)
        } else {
            (0, 0)
        }
    }
}

pub fn is_desktop_foreground(own_hwnd: HWND, last_mode_is_desktop: bool) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return true;
        }
        if fg == own_hwnd {
            return last_mode_is_desktop;
        }

        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        if pid == GetCurrentProcessId() {
            return last_mode_is_desktop;
        }

        if IsIconic(fg).as_bool() {
            return true;
        }

        let mut cls = [0u16; 128];
        let len = GetClassNameW(fg, &mut cls);
        if len > 0 {
            let class_name = String::from_utf16_lossy(&cls[..len as usize]);
            if matches!(
                class_name.as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
            ) {
                return true;
            }
        }
        false
    }
}

pub fn toggle_show_desktop() {
    unsafe {
        let inputs = [
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_LWIN,
                        ..Default::default()
                    },
                },
            },
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_D,
                        ..Default::default()
                    },
                },
            },
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_D,
                        dwFlags: KEYEVENTF_KEYUP,
                        ..Default::default()
                    },
                },
            },
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_LWIN,
                        dwFlags: KEYEVENTF_KEYUP,
                        ..Default::default()
                    },
                },
            },
        ];
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}
