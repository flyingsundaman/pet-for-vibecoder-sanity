use crate::models::{ActiveWindowInfo, RunningAppInfo};
use tokio::sync::mpsc::UnboundedSender;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(not(target_os = "windows"))]
mod fallback;

/// Cross-platform OS adapter boundary.
/// Windows ships the full event-driven Win32 implementation; macOS/Linux implement this trait next.
pub trait OsPlatformAdapter: Send + Sync {
    fn current_active_window(&self) -> Option<ActiveWindowInfo>;
    fn is_foreground_fullscreen(&self) -> bool;
    fn list_running_apps(&self) -> Vec<RunningAppInfo>;
    fn start_window_watcher(&self, tx: UnboundedSender<ActiveWindowInfo>);
    /// Returns `Some(true)` if the physical primary mouse button is currently held down,
    /// `Some(false)` if released, or `None` on platforms that rely on DOM pointer events.
    fn is_primary_mouse_button_down(&self) -> Option<bool>;

    /// Non-blocking cursor coordinates in physical desktop pixels.
    fn cursor_screen_pos(&self) -> Option<(f64, f64)> {
        None
    }

    /// Non-blocking visible window screen rect `(x, y, width, height)` for a cached native handle.
    fn window_screen_rect(&self, _hwnd: isize) -> Option<(i32, i32, i32, i32)> {
        None
    }

    /// Returns `true` if the cached native handle still refers to a live OS window.
    fn is_window_valid(&self, _hwnd: isize) -> bool {
        false
    }
}

pub fn create_platform_adapter() -> Box<dyn OsPlatformAdapter> {
    #[cfg(target_os = "windows")]
    {
        Box::new(windows::WindowsAdapter::new())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Box::new(fallback::FallbackAdapter::new())
    }
}
