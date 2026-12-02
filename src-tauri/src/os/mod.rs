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
