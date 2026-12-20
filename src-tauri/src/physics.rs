use crate::models::{OverlayHitRect, PetState};
use crate::safety::{self, CachedWorkArea};

pub const GRAVITY_LOGICAL_PX_S2: f64 = 1850.0;
pub const MAX_FALL_SPEED_LOGICAL: f64 = 1500.0;
pub const WALK_SPEED_LOGICAL: f64 = 58.0;
pub const BOUNCE_RESTITUTION: f64 = 0.22;
pub const BOUNCE_MIN_IMPACT_LOGICAL: f64 = 260.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DesktopBounds {
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub floor_y: f64,
    pub scale_factor: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PetMotionMode {
    Rest,
    Walk,
}

#[derive(Debug, Clone)]
pub struct PetPhysicsBody {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub grounded: bool,
    pub mode: PetMotionMode,
    pub mode_timer_secs: f64,
    pub facing_left: bool,
    rng_state: u64,
}

impl PetPhysicsBody {
    pub fn new(x: f64, y: f64, grounded: bool, seed: u64) -> Self {
        let mut s = if seed == 0 { 0x9e37_79b9_7f4a_7c15 } else { seed };
        let r1 = next_unit_f64(&mut s);
        let r2 = next_unit_f64(&mut s);
        Self {
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            grounded,
            mode: PetMotionMode::Rest,
            mode_timer_secs: 2.5 + r1 * 4.5,
            facing_left: r2 < 0.5,
            rng_state: s,
        }
    }

    pub fn rand_unit(&mut self) -> f64 {
        next_unit_f64(&mut self.rng_state)
    }
}

fn next_unit_f64(state: &mut u64) -> f64 {
    let mut x = if *state == 0 {
        0x9e37_79b9_7f4a_7c15
    } else {
        *state
    };
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    ((x >> 11) as f64) / ((1u64 << 53) as f64)
}

#[derive(Debug, Clone, Copy)]
pub struct ChaseTarget {
    pub target_x: f64,
    pub speed_multiplier: f64,
    pub stop_tolerance_logical: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct PetPhysicsOptions {
    pub gravity_enabled: bool,
    pub roaming_enabled: bool,
    pub paused: bool,
    pub chase_target: Option<ChaseTarget>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PetPhysicsStepResult {
    pub moved: bool,
    pub walking: bool,
    pub falling: bool,
    pub landed: bool,
    pub arrived_at_chase_target: bool,
}

/// Computes physical window bounds from the active monitor work area and the live sprite hitbox.
/// Supports negative `min_y` (transparent headroom above the pet sprite) and guarantees finite,
/// non-inverted bounds so multi-monitor moves never glitch or panic.
pub fn compute_pet_bounds(
    wa: CachedWorkArea,
    win_w: f64,
    sprite_rect: OverlayHitRect,
) -> DesktopBounds {
    let dpr = if wa.dpr.is_finite() {
        wa.dpr.max(0.5)
    } else {
        1.0
    };
    let safe_w = if win_w.is_finite() { win_w.max(0.0) } else { 320.0 * dpr };
    let top_logical = if sprite_rect.y.is_finite() && sprite_rect.height > 0.0 {
        sprite_rect.y
    } else {
        204.0
    };
    let bottom_logical = if sprite_rect.y.is_finite()
        && sprite_rect.height.is_finite()
        && sprite_rect.height > 0.0
    {
        sprite_rect.y + sprite_rect.height
    } else {
        332.0
    };

    let horizontal_margin = 16.0 * dpr;
    let raw_min_x = wa.x - horizontal_margin;
    let raw_max_x = wa.x + wa.width - safe_w + horizontal_margin;
    let raw_min_y = wa.y - top_logical * dpr;
    // Matches `begin_overlay_drag` / drag clamp (+8 logical px below sprite feet) so drop never pops
    let raw_floor_y = wa.y + wa.height - bottom_logical * dpr + 8.0 * dpr;

    let (min_x, max_x) = safety::safe_bounds_pair(raw_min_x, raw_max_x, wa.x);
    let (min_y, floor_y) = safety::safe_bounds_pair(raw_min_y, raw_floor_y, raw_floor_y);

    DesktopBounds {
        min_x,
        max_x,
        min_y,
        floor_y,
        scale_factor: dpr,
    }
}

/// Computes the pet's mouth position in physical screen coordinates from its live sprite hitbox
/// so carried toys hug the pet's mouth accurately at every scale factor (0.5x to 4.0x).
pub fn compute_mouth_position(
    pet_x: f64,
    pet_y: f64,
    sprite_rect: OverlayHitRect,
    facing_left: bool,
    dpr: f64,
) -> (f64, f64) {
    let clean_dpr = if dpr.is_finite() { dpr.max(0.5) } else { 1.0 };
    let center_x = pet_x + (sprite_rect.x + sprite_rect.width * 0.5) * clean_dpr;
    let offset_x = sprite_rect.width * 0.28 * clean_dpr;
    let mouth_x = if facing_left {
        center_x - offset_x
    } else {
        center_x + offset_x
    };
    let mouth_y = pet_y + (sprite_rect.y + sprite_rect.height * 0.62) * clean_dpr;
    (mouth_x, mouth_y)
}

/// Preserves real downward flings (so slamming the toy toward the taskbar bounces naturally)
/// while adding a gentle arc lift only when the user flings nearly horizontally.
pub fn compute_toy_release_velocity(vx: f64, vy: f64, dpr: f64) -> (f64, f64) {
    let clean_dpr = if dpr.is_finite() { dpr.max(0.5) } else { 1.0 };
    let max_vx = 1350.0 * clean_dpr;
    let clamped_vx = safety::safe_clamp(vx, -max_vx, max_vx);
    let adjusted_vy = if vy.abs() < 180.0 * clean_dpr && clamped_vx.abs() > 120.0 * clean_dpr {
        -280.0 * clean_dpr
    } else {
        vy
    };
    let clamped_vy = safety::safe_clamp(adjusted_vy, -1100.0 * clean_dpr, 1150.0 * clean_dpr);
    (clamped_vx, clamped_vy)
}

pub fn is_state_pausing_roaming(dnd_active: bool, state: PetState) -> bool {
    dnd_active
        || matches!(
            state,
            PetState::Sleep
                | PetState::Thinking
                | PetState::Celebrate
                | PetState::Error
                | PetState::Talk
        )
}

/// Pure native physics step for gravity, airborne toss momentum, landing bounce, fetch chase,
/// and autonomous roaming. Never pauses airborne gravity due to hover/menu/Auto-Walk OFF.
pub fn step_pet_body(
    body: &mut PetPhysicsBody,
    bounds: DesktopBounds,
    opts: PetPhysicsOptions,
    dt_secs: f64,
) -> PetPhysicsStepResult {
    let prev_x = body.x;
    let prev_y = body.y;
    let was_grounded = body.grounded;

    let dt = if dt_secs.is_finite() {
        dt_secs.clamp(0.001, 0.08)
    } else {
        0.016
    };
    let dpr = if bounds.scale_factor.is_finite() {
        bounds.scale_factor.max(0.5)
    } else {
        1.0
    };
    let (min_x, max_x) = safety::safe_bounds_pair(bounds.min_x, bounds.max_x, 0.0);
    let (min_y, floor_y) = safety::safe_bounds_pair(bounds.min_y, bounds.floor_y, 0.0);

    if !body.x.is_finite() {
        body.x = min_x;
    }
    if !body.y.is_finite() {
        body.y = floor_y;
    }
    if !body.vx.is_finite() {
        body.vx = 0.0;
    }
    if !body.vy.is_finite() {
        body.vy = 0.0;
    }

    body.x = body.x.clamp(min_x, max_x);

    let mut falling = false;
    let mut landed = false;

    if opts.gravity_enabled {
        if body.y < floor_y - 0.5 || body.vy < 0.0 {
            body.grounded = false;
            falling = true;
            body.vy = (body.vy + GRAVITY_LOGICAL_PX_S2 * dpr * dt).min(MAX_FALL_SPEED_LOGICAL * dpr);
            body.y += body.vy * dt;

            if body.vx.abs() > 2.0 {
                body.x += body.vx * dt;
                body.vx *= 0.985_f64.powf(dt * 30.0);
                if body.x <= min_x {
                    body.x = min_x;
                    body.vx = body.vx.abs() * 0.48;
                    body.facing_left = false;
                } else if body.x >= max_x {
                    body.x = max_x;
                    body.vx = -body.vx.abs() * 0.48;
                    body.facing_left = true;
                }
            }

            if body.y >= floor_y {
                let impact_speed = body.vy;
                body.y = floor_y;
                if impact_speed > BOUNCE_MIN_IMPACT_LOGICAL * dpr {
                    body.vy = -impact_speed * BOUNCE_RESTITUTION;
                    body.vx *= 0.55;
                    body.grounded = false;
                    landed = true;
                } else {
                    body.vy = 0.0;
                    body.vx = 0.0;
                    body.grounded = true;
                    falling = false;
                    if !was_grounded && impact_speed > 90.0 * dpr {
                        landed = true;
                    }
                }
            }
        } else {
            body.y = floor_y;
            body.vy = 0.0;
            body.grounded = true;
        }
    } else {
        body.vy = 0.0;
        body.vx = 0.0;
        body.grounded = true;
    }

    if body.y < min_y {
        body.y = min_y;
        if body.vy < 0.0 {
            body.vy = 0.0;
        }
    }

    let mut walking = false;
    let mut arrived_at_chase_target = false;

    if let Some(chase) = opts.chase_target {
        if body.grounded {
            let safe_target = if chase.target_x.is_finite() {
                chase.target_x
            } else {
                body.x
            };
            let clamped_target = safe_target.clamp(min_x, max_x);
            let delta = clamped_target - body.x;
            let tol = chase.stop_tolerance_logical * dpr;
            if delta.abs() <= tol {
                body.vx = 0.0;
                body.mode = PetMotionMode::Rest;
                arrived_at_chase_target = true;
            } else {
                let speed = WALK_SPEED_LOGICAL * chase.speed_multiplier * dpr;
                let step_dist = delta.abs().min(speed * dt);
                body.facing_left = delta < 0.0;
                body.vx = if delta < 0.0 { -speed } else { speed };
                body.x += if delta < 0.0 { -step_dist } else { step_dist };
                body.mode = PetMotionMode::Walk;
                walking = true;
            }
        }
    } else if opts.roaming_enabled && !opts.paused && body.grounded {
        body.mode_timer_secs -= dt;
        if body.mode_timer_secs <= 0.0 {
            if body.mode == PetMotionMode::Rest {
                body.mode = PetMotionMode::Walk;
                body.mode_timer_secs = 2.5 + body.rand_unit() * 3.8;
                let margin = 90.0 * dpr;
                if body.x <= min_x + margin {
                    body.facing_left = false;
                } else if body.x >= max_x - margin {
                    body.facing_left = true;
                } else {
                    body.facing_left = body.rand_unit() < 0.5;
                }
            } else {
                body.mode = PetMotionMode::Rest;
                body.mode_timer_secs = 4.0 + body.rand_unit() * 6.0;
                body.vx = 0.0;
            }
        }

        if body.mode == PetMotionMode::Walk {
            let speed = WALK_SPEED_LOGICAL * dpr;
            body.vx = if body.facing_left { -speed } else { speed };
            body.x += body.vx * dt;
            walking = true;

            if body.x <= min_x {
                body.x = min_x;
                body.facing_left = false;
                body.vx = speed;
            } else if body.x >= max_x {
                body.x = max_x;
                body.facing_left = true;
                body.vx = -speed;
            }
        } else {
            body.vx = 0.0;
        }
    } else {
        if body.grounded {
            body.vx = 0.0;
        }
        if opts.paused && body.mode == PetMotionMode::Walk {
            body.mode = PetMotionMode::Rest;
            body.mode_timer_secs = 2.5;
        }
    }

    let moved = body.x.round() != prev_x.round() || body.y.round() != prev_y.round();
    PetPhysicsStepResult {
        moved,
        walking,
        falling,
        landed,
        arrived_at_chase_target,
    }
}

pub fn needs_fast_tick(
    body: &PetPhysicsBody,
    bounds: DesktopBounds,
    gravity_enabled: bool,
    chasing: bool,
) -> bool {
    chasing
        || !body.grounded
        || body.vx.abs() >= 0.5
        || body.vy.abs() >= 0.5
        || (gravity_enabled && bounds.floor_y - body.y > 1.5)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn airborne_gravity_falls_and_bounces_even_when_paused_and_roaming_off() {
        let bounds = DesktopBounds {
            min_x: 0.0,
            max_x: 1600.0,
            min_y: -200.0,
            floor_y: 700.0,
            scale_factor: 1.0,
        };
        let mut body = PetPhysicsBody::new(400.0, 120.0, false, 42);
        let mut saw_landed = false;
        for _ in 0..180 {
            let res = step_pet_body(
                &mut body,
                bounds,
                PetPhysicsOptions {
                    gravity_enabled: true,
                    roaming_enabled: false,
                    paused: true,
                    chase_target: None,
                },
                0.016,
            );
            if res.landed {
                saw_landed = true;
            }
        }
        assert!(saw_landed, "Expected pet to land and trigger bounce/squish");
        assert!((body.y - 700.0).abs() < 0.5);
        assert!(body.grounded);
    }

    #[test]
    fn downward_toy_fling_preserves_downward_velocity_while_flat_fling_gets_arc() {
        let (vx_down, vy_down) = compute_toy_release_velocity(300.0, 650.0, 1.0);
        assert_eq!(vx_down, 300.0);
        assert!(vy_down > 600.0, "Downward fling should keep downward momentum");

        let (vx_flat, vy_flat) = compute_toy_release_velocity(500.0, 10.0, 1.0);
        assert_eq!(vx_flat, 500.0);
        assert!(vy_flat < -200.0, "Flat sideways fling should get a playful arc lift");
    }

    #[test]
    fn mouth_position_scales_with_sprite_rect() {
        let small = OverlayHitRect {
            x: 128.0,
            y: 268.0,
            width: 64.0,
            height: 64.0,
        };
        let large = OverlayHitRect {
            x: 64.0,
            y: 140.0,
            width: 192.0,
            height: 192.0,
        };
        let (sx_r, sy) = compute_mouth_position(100.0, 200.0, small, false, 1.0);
        let (lx_r, ly) = compute_mouth_position(100.0, 200.0, large, false, 1.0);
        assert!(lx_r > sx_r, "Larger sprite mouth should extend further from center");
        assert!(ly < sy, "Larger sprite mouth sits higher inside the 340px window");
    }

    #[test]
    fn compute_pet_bounds_handles_multi_monitor_and_negative_coords() {
        let left_wa = CachedWorkArea {
            x: -1920.0,
            y: 0.0,
            width: 1920.0,
            height: 1040.0,
            dpr: 1.0,
        };
        let sprite = OverlayHitRect {
            x: 96.0,
            y: 204.0,
            width: 128.0,
            height: 128.0,
        };
        let bounds = compute_pet_bounds(left_wa, 320.0, sprite);
        assert!(bounds.min_x < -1920.0);
        assert!(bounds.max_x > bounds.min_x);
        assert_eq!(bounds.min_y, -204.0);
        assert_eq!(bounds.floor_y, 716.0);
    }
}
