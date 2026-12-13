use crate::models::{ActiveWindowInfo, RunningAppInfo};
use crate::os::OsPlatformAdapter;
use std::collections::HashSet;
use std::path::Path;
use std::ptr;
use std::sync::OnceLock;
use tokio::sync::mpsc::UnboundedSender;
use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows_sys::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE,
    QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EnumWindows, GetCursorPos, GetForegroundWindow, GetMessageW,
    GetSystemMetrics, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsWindow,
    IsWindowVisible, TranslateMessage, EVENT_SYSTEM_FOREGROUND, MSG, SM_SWAPBUTTON,
    WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
};

static EVENT_TX: OnceLock<UnboundedSender<ActiveWindowInfo>> = OnceLock::new();

#[derive(Default)]
pub struct WindowsAdapter;

impl WindowsAdapter {
    pub fn new() -> Self {
        Self
    }
}

fn read_window_identity(hwnd: HWND) -> Option<(String, String)> {
    if hwnd.is_null() {
        return None;
    }

    let mut title_buf = [0u16; 512];
    let title_len = unsafe { GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32) };
    let window_title = if title_len > 0 {
        String::from_utf16_lossy(&title_buf[..title_len as usize])
    } else {
        String::new()
    };

    let mut pid: u32 = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
    }
    if pid == 0 {
        return None;
    }

    let process_name = query_process_basename(pid).unwrap_or_else(|| format!("pid-{pid}"));
    Some((process_name, window_title))
}

fn read_window_info(hwnd: HWND) -> Option<ActiveWindowInfo> {
    let (process_name, window_title) = read_window_identity(hwnd)?;
    let is_fullscreen = query_fullscreen_state();

    Some(ActiveWindowInfo {
        process_name,
        window_title,
        is_fullscreen,
    })
}

fn query_process_basename(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut path_buf = [0u16; 1024];
        let mut size = path_buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            path_buf.as_mut_ptr(),
            &mut size,
        );
        CloseHandle(handle);
        if ok == 0 || size == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&path_buf[..size as usize]);
        Path::new(&full)
            .file_name()
            .and_then(|n| n.to_str())
            .map(|s| s.to_string())
    }
}

fn query_fullscreen_state() -> bool {
    unsafe {
        let mut state: i32 = 0;
        let hr = SHQueryUserNotificationState(&mut state);
        if hr != 0 {
            return false;
        }
        state == QUNS_BUSY
            || state == QUNS_RUNNING_D3D_FULL_SCREEN
            || state == QUNS_PRESENTATION_MODE
    }
}

unsafe extern "system" fn win_event_callback(
    _hook: HWINEVENTHOOK,
    _event: u32,
    hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _id_event_thread: u32,
    _dwms_event_time: u32,
) {
    if let Some(tx) = EVENT_TX.get() {
        if let Some(info) = read_window_info(hwnd) {
            let _ = tx.send(info);
        }
    }
}

unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    if lparam == 0 || IsWindowVisible(hwnd) == 0 {
        return 1;
    }
    let list = &mut *(lparam as *mut Vec<RunningAppInfo>);
    if let Some((process_name, window_title)) = read_window_identity(hwnd) {
        if !window_title.trim().is_empty() && !process_name.is_empty() {
            list.push(RunningAppInfo {
                process_name,
                window_title,
            });
        }
    }
    1
}

impl OsPlatformAdapter for WindowsAdapter {
    fn current_active_window(&self) -> Option<ActiveWindowInfo> {
        let hwnd = unsafe { GetForegroundWindow() };
        read_window_info(hwnd)
    }

    fn is_foreground_fullscreen(&self) -> bool {
        query_fullscreen_state()
    }

    fn list_running_apps(&self) -> Vec<RunningAppInfo> {
        let mut raw: Vec<RunningAppInfo> = Vec::new();
        unsafe {
            EnumWindows(Some(enum_windows_proc), &mut raw as *mut _ as LPARAM);
        }
        let mut seen = HashSet::new();
        raw.into_iter()
            .filter(|app| seen.insert(app.process_name.to_lowercase()))
            .collect()
    }

    fn start_window_watcher(&self, tx: UnboundedSender<ActiveWindowInfo>) {
        // Emit initial foreground window immediately
        if let Some(info) = self.current_active_window() {
            let _ = tx.send(info);
        }
        let _ = EVENT_TX.set(tx);

        std::thread::spawn(|| unsafe {
            let hook = SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                ptr::null_mut(),
                Some(win_event_callback),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            );
            if hook.is_null() {
                eprintln!("[VibePet] Failed installing Win32 SetWinEventHook");
                return;
            }
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
    }

    fn is_primary_mouse_button_down(&self) -> Option<bool> {
        unsafe {
            let swapped = GetSystemMetrics(SM_SWAPBUTTON) != 0;
            let vkey = if swapped { VK_RBUTTON } else { VK_LBUTTON } as i32;
            Some((GetAsyncKeyState(vkey) as u16 & 0x8000) != 0)
        }
    }

    fn cursor_screen_pos(&self) -> Option<(f64, f64)> {
        unsafe {
            let mut pt = POINT { x: 0, y: 0 };
            if GetCursorPos(&mut pt) != 0 {
                Some((pt.x as f64, pt.y as f64))
            } else {
                None
            }
        }
    }

    fn window_screen_rect(&self, hwnd: isize) -> Option<(i32, i32, i32, i32)> {
        if hwnd == 0 {
            return None;
        }
        let raw = hwnd as HWND;
        unsafe {
            if IsWindow(raw) == 0 || IsWindowVisible(raw) == 0 {
                return None;
            }
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if GetWindowRect(raw, &mut rect) == 0 {
                return None;
            }
            let w = rect.right - rect.left;
            let h = rect.bottom - rect.top;
            if w <= 0 || h <= 0 {
                None
            } else {
                Some((rect.left, rect.top, w, h))
            }
        }
    }

    fn is_window_valid(&self, hwnd: isize) -> bool {
        if hwnd == 0 {
            return false;
        }
        unsafe { IsWindow(hwnd as HWND) != 0 }
    }
}
