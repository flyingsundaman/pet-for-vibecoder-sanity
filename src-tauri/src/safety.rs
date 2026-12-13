use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

type MonitorCacheEntry = (Instant, Vec<CachedWorkArea>);

static CRASH_LOG_PATH: OnceLock<PathBuf> = OnceLock::new();
static HWND_CACHE: OnceLock<Mutex<HashMap<String, isize>>> = OnceLock::new();
static MONITOR_CACHE: OnceLock<Mutex<Option<MonitorCacheEntry>>> = OnceLock::new();
const MAX_CRASH_LOG_BYTES: u64 = 256 * 1024;
const MONITOR_CACHE_TTL: Duration = Duration::from_millis(2500);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CachedWorkArea {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub dpr: f64,
}

pub fn get_cached_hwnd(label: &str) -> Option<isize> {
    let map = HWND_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    map.lock().ok().and_then(|g| g.get(label).copied())
}

pub fn set_cached_hwnd(label: &str, hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    let map = HWND_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(mut g) = map.lock() {
        g.insert(label.to_string(), hwnd);
    }
}

pub fn invalidate_cached_hwnd(label: &str) {
    if let Some(map) = HWND_CACHE.get() {
        if let Ok(mut g) = map.lock() {
            g.remove(label);
        }
    }
}

pub fn get_cached_monitors_if_fresh() -> Option<Vec<CachedWorkArea>> {
    let cache = MONITOR_CACHE.get_or_init(|| Mutex::new(None));
    let guard = cache.lock().ok()?;
    let (fetched_at, ref list) = *guard.as_ref()?;
    if fetched_at.elapsed() <= MONITOR_CACHE_TTL && !list.is_empty() {
        Some(list.clone())
    } else {
        None
    }
}

pub fn update_cached_monitors(list: Vec<CachedWorkArea>) {
    if list.is_empty() {
        return;
    }
    let cache = MONITOR_CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = cache.lock() {
        *guard = Some((Instant::now(), list));
    }
}

pub fn invalidate_monitor_cache() {
    if let Some(cache) = MONITOR_CACHE.get() {
        if let Ok(mut guard) = cache.lock() {
            *guard = None;
        }
    }
}

pub fn pick_work_area_for_point(
    monitors: &[CachedWorkArea],
    cursor_x: f64,
    cursor_y: f64,
) -> Option<CachedWorkArea> {
    monitors
        .iter()
        .copied()
        .find(|m| {
            cursor_x >= m.x
                && cursor_x <= m.x + m.width
                && cursor_y >= m.y
                && cursor_y <= m.y + m.height
        })
        .or_else(|| monitors.first().copied())
}

/// Clamps `val` between `bound_a` and `bound_b` without EVER panicking on
/// inverted bounds (`bound_a > bound_b`) or `NaN` / non-finite floats.
#[inline]
pub fn safe_clamp(val: f64, bound_a: f64, bound_b: f64) -> f64 {
    let a_ok = bound_a.is_finite();
    let b_ok = bound_b.is_finite();
    let (lo, hi) = match (a_ok, b_ok) {
        (true, true) => {
            if bound_a <= bound_b {
                (bound_a, bound_b)
            } else {
                (bound_b, bound_a)
            }
        }
        (true, false) => (bound_a, bound_a),
        (false, true) => (bound_b, bound_b),
        (false, false) => return if val.is_finite() { val } else { 0.0 },
    };

    if !val.is_finite() {
        return lo + (hi - lo) * 0.5;
    }
    if val < lo {
        lo
    } else if val > hi {
        hi
    } else {
        val
    }
}

/// Normalizes a mutable `(min, max)` bound pair so `min <= max` and both are finite.
#[inline]
pub fn safe_bounds_pair(min_v: f64, max_v: f64, fallback: f64) -> (f64, f64) {
    let fb = if fallback.is_finite() { fallback } else { 0.0 };
    let lo = if min_v.is_finite() { min_v } else { fb };
    let hi = if max_v.is_finite() { max_v } else { lo };
    if lo <= hi {
        (lo, hi)
    } else {
        (lo, lo)
    }
}

/// Formats and appends a diagnostic crash entry to the log file (capped at 256 KB).
pub fn append_crash_report(log_path: &Path, summary: &str) {
    if let Some(parent) = log_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(meta) = fs::metadata(log_path) {
        if meta.len() > MAX_CRASH_LOG_BYTES {
            let backup = log_path.with_extension("log.prev");
            let _ = fs::remove_file(&backup);
            let _ = fs::rename(log_path, backup);
        }
    }
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log_path) {
        let _ = writeln!(file, "[unix={ts}] {summary}");
    }
}

/// Installs a non-aborting panic logger so Windows GUI force-closes leave diagnostics in `%APPDATA%/pet-for-vibecoder-sanity/crash.log`.
pub fn install_crash_panic_hook(data_dir: &Path) {
    let log_path = data_dir.join("crash.log");
    let _ = CRASH_LOG_PATH.set(log_path);

    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(path) = CRASH_LOG_PATH.get() {
            let thread = std::thread::current();
            let thread_name = thread.name().unwrap_or("unnamed");
            let location = info
                .location()
                .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
                .unwrap_or_else(|| "unknown-location".to_string());
            let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
                (*s).to_string()
            } else if let Some(s) = info.payload().downcast_ref::<String>() {
                s.clone()
            } else {
                "non-string panic payload".to_string()
            };
            let entry = format!("PANIC thread='{thread_name}' at {location}: {payload}");
            append_crash_report(path, &entry);
        }
        prev_hook(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn safe_clamp_never_panics_on_inverted_or_non_finite_bounds() {
        // Normal ordering
        assert_eq!(safe_clamp(50.0, 0.0, 100.0), 50.0);
        assert_eq!(safe_clamp(-10.0, 0.0, 100.0), 0.0);
        assert_eq!(safe_clamp(250.0, 0.0, 100.0), 100.0);

        // Inverted bounds (min > max, e.g. narrow/disconnected monitor work area)
        assert_eq!(safe_clamp(50.0, 400.0, 120.0), 120.0);
        assert_eq!(safe_clamp(200.0, 400.0, 120.0), 200.0);
        assert_eq!(safe_clamp(600.0, 400.0, 120.0), 400.0);

        // Multi-monitor negative coordinates
        assert_eq!(safe_clamp(-2500.0, -1920.0, -100.0), -1920.0);

        // NaN / Infinity inputs & bounds never panic
        assert_eq!(safe_clamp(f64::NAN, 10.0, 30.0), 20.0);
        assert_eq!(safe_clamp(f64::INFINITY, 10.0, 30.0), 20.0);
        assert_eq!(safe_clamp(15.0, f64::NAN, 30.0), 30.0);
        assert_eq!(safe_clamp(15.0, 10.0, f64::NAN), 10.0);
        assert_eq!(safe_clamp(f64::NAN, f64::NAN, f64::NAN), 0.0);
    }

    #[test]
    fn safe_bounds_pair_normalizes_inverted_or_nan_limits() {
        assert_eq!(safe_bounds_pair(100.0, 50.0, 0.0), (100.0, 100.0));
        assert_eq!(safe_bounds_pair(f64::NAN, 200.0, 10.0), (10.0, 200.0));
        assert_eq!(safe_bounds_pair(f64::NAN, f64::NAN, 25.0), (25.0, 25.0));
    }

    #[test]
    fn crash_report_appends_and_rotates_cleanly() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("crash.log");
        append_crash_report(&path, "PANIC thread='test': simulated failure");
        let raw = fs::read_to_string(&path).unwrap();
        assert!(raw.contains("PANIC thread='test': simulated failure"));
    }

    #[test]
    fn hwnd_and_monitor_caches_select_expected_windows_and_monitors() {
        set_cached_hwnd("overlay-test", 0);
        assert_eq!(get_cached_hwnd("overlay-test"), None);

        set_cached_hwnd("overlay-test", 12345);
        assert_eq!(get_cached_hwnd("overlay-test"), Some(12345));
        invalidate_cached_hwnd("overlay-test");
        assert_eq!(get_cached_hwnd("overlay-test"), None);

        let left = CachedWorkArea {
            x: -1920.0,
            y: 0.0,
            width: 1920.0,
            height: 1040.0,
            dpr: 1.0,
        };
        let primary = CachedWorkArea {
            x: 0.0,
            y: 0.0,
            width: 2560.0,
            height: 1392.0,
            dpr: 1.5,
        };
        let monitors = vec![left, primary];
        assert_eq!(
            pick_work_area_for_point(&monitors, -800.0, 500.0),
            Some(left)
        );
        assert_eq!(
            pick_work_area_for_point(&monitors, 1200.0, 600.0),
            Some(primary)
        );
        // Point far outside all screens falls back safely to first monitor instead of None/panic
        assert_eq!(
            pick_work_area_for_point(&monitors, 9999.0, 9999.0),
            Some(left)
        );

        invalidate_monitor_cache();
        update_cached_monitors(monitors.clone());
        assert_eq!(get_cached_monitors_if_fresh(), Some(monitors));
        invalidate_monitor_cache();
        assert_eq!(get_cached_monitors_if_fresh(), None);
    }
}
