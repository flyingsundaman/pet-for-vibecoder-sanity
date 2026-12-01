use crate::models::SanityConfig;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SanityNudge {
    pub kind: &'static str,
    pub message: String,
}

#[derive(Debug, Default)]
pub struct SanityTracker {
    pub coding_streak_secs: u64,
    pub non_coding_idle_secs: u64,
    pub secs_since_last_nudge: u64,
    nudge_counter: usize,
}

const DEFAULT_NUDGES: &[&str] = &[
    "Hydration check! Take a sip of water and unclench your jaw.",
    "20-20-20 eye break: look 20ft away for 20 seconds.",
    "Posture & stretch check — roll your shoulders and breathe.",
];

impl SanityTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_dnd_active(&self, cfg: &SanityConfig, is_fullscreen: bool) -> bool {
        cfg.dnd_manual || (cfg.auto_quiet_fullscreen && is_fullscreen)
    }

    pub fn reset_streak(&mut self) {
        self.coding_streak_secs = 0;
        self.non_coding_idle_secs = 0;
        self.secs_since_last_nudge = 0;
    }

    /// Advances the sanity clock by `delta_secs`.
    /// Returns a gentle break nudge if the user crossed their coding threshold and is not in DND.
    pub fn tick(
        &mut self,
        delta_secs: u64,
        is_coding_app: bool,
        is_fullscreen: bool,
        cfg: &SanityConfig,
        custom_break_lines: Option<&[String]>,
    ) -> Option<SanityNudge> {
        let reset_threshold = (cfg.break_reset_idle_mins as u64).max(1) * 60;
        let interval_secs = (cfg.break_interval_mins as u64).max(1) * 60;

        if is_coding_app {
            self.coding_streak_secs += delta_secs;
            self.non_coding_idle_secs = 0;
            self.secs_since_last_nudge += delta_secs;
        } else {
            self.non_coding_idle_secs += delta_secs;
            if self.non_coding_idle_secs >= reset_threshold {
                self.coding_streak_secs = 0;
                self.secs_since_last_nudge = 0;
            }
        }

        if self.is_dnd_active(cfg, is_fullscreen) {
            return None;
        }

        if self.coding_streak_secs >= interval_secs && self.secs_since_last_nudge >= interval_secs {
            self.secs_since_last_nudge = 0;
            let message = match custom_break_lines {
                Some(lines) if !lines.is_empty() => {
                    let line = &lines[self.nudge_counter % lines.len()];
                    self.nudge_counter += 1;
                    line.clone()
                }
                _ => {
                    let line = DEFAULT_NUDGES[self.nudge_counter % DEFAULT_NUDGES.len()];
                    self.nudge_counter += 1;
                    line.to_string()
                }
            };
            return Some(SanityNudge {
                kind: "break",
                message,
            });
        }

        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triggers_break_nudge_at_threshold_and_respects_dnd() {
        let mut tracker = SanityTracker::new();
        let mut cfg = SanityConfig {
            break_interval_mins: 1, // 60s for test
            ..Default::default()
        };

        assert!(tracker.tick(30, true, false, &cfg, None).is_none());
        let nudge = tracker.tick(30, true, false, &cfg, None);
        assert!(nudge.is_some());
        assert_eq!(nudge.unwrap().kind, "break");

        // Suppress nudge during fullscreen when auto_quiet_fullscreen is enabled
        assert!(tracker.tick(60, true, true, &cfg, None).is_none());

        // Suppress nudge during manual DND
        cfg.dnd_manual = true;
        assert!(tracker.tick(60, true, false, &cfg, None).is_none());
    }

    #[test]
    fn resets_coding_streak_after_idle_break() {
        let mut tracker = SanityTracker::new();
        let cfg = SanityConfig {
            break_interval_mins: 10,
            break_reset_idle_mins: 2,
            ..Default::default()
        };

        tracker.tick(300, true, false, &cfg, None);
        assert_eq!(tracker.coding_streak_secs, 300);

        tracker.tick(120, false, false, &cfg, None);
        assert_eq!(tracker.coding_streak_secs, 0);
    }
}
