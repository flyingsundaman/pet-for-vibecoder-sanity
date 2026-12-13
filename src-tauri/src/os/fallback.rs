use crate::models::{ActiveWindowInfo, RunningAppInfo};
use crate::os::OsPlatformAdapter;
use tokio::sync::mpsc::UnboundedSender;

pub struct FallbackAdapter;

impl FallbackAdapter {
    pub fn new() -> Self {
        Self
    }
}

impl OsPlatformAdapter for FallbackAdapter {
    fn current_active_window(&self) -> Option<ActiveWindowInfo> {
        None
    }

    fn is_foreground_fullscreen(&self) -> bool {
        false
    }

    fn list_running_apps(&self) -> Vec<RunningAppInfo> {
        vec![
            RunningAppInfo {
                process_name: "Code.exe".into(),
                window_title: "Visual Studio Code (Sample)".into(),
            },
            RunningAppInfo {
                process_name: "Cursor.exe".into(),
                window_title: "Cursor IDE (Sample)".into(),
            },
            RunningAppInfo {
                process_name: "WindowsTerminal.exe".into(),
                window_title: "Windows Terminal (Sample)".into(),
            },
        ]
    }

    fn start_window_watcher(&self, _tx: UnboundedSender<ActiveWindowInfo>) {
        // Non-Windows platforms will plug in NSWorkspace (macOS) or X11/Wayland (Linux) here.
    }

    fn is_primary_mouse_button_down(&self) -> Option<bool> {
        None
    }

    fn cursor_screen_pos(&self) -> Option<(f64, f64)> {
        None
    }

    fn window_screen_rect(&self, _hwnd: isize) -> Option<(i32, i32, i32, i32)> {
        None
    }

    fn is_window_valid(&self, _hwnd: isize) -> bool {
        false
    }
}
