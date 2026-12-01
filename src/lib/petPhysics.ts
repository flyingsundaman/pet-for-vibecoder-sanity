export interface DesktopBounds {
  minX: number;
  maxX: number;
  minY: number;
  floorY: number;
  scaleFactor: number;
}

export interface PetPhysicsBody {
  x: number;
  y: number;
  vx: number;
  vy: number;
  grounded: boolean;
  mode: "rest" | "walk";
  modeTimerSecs: number;
  facingLeft: boolean;
}

export interface PetPhysicsOptions {
  gravityEnabled: boolean;
  roamingEnabled: boolean;
  paused: boolean;
}

export interface PetPhysicsStepResult {
  body: PetPhysicsBody;
  moved: boolean;
  walking: boolean;
  falling: boolean;
}

const GRAVITY_LOGICAL_PX_S2 = 1850;
const MAX_FALL_SPEED_LOGICAL = 1500;
const WALK_SPEED_LOGICAL = 58;
const BOUNCE_RESTITUTION = 0.22;
const BOUNCE_MIN_IMPACT_LOGICAL = 260;

export function createInitialPhysicsBody(
  x: number,
  y: number,
  grounded = true,
  rng: () => number = Math.random,
): PetPhysicsBody {
  return {
    x,
    y,
    vx: 0,
    vy: 0,
    grounded,
    mode: "rest",
    modeTimerSecs: 2.5 + rng() * 4.5,
    facingLeft: rng() < 0.5,
  };
}

/**
 * Pure physics & autonomous roaming step (30Hz) for desktop pet overlay windows.
 * Handles realistic gravity + taskbar floor landing bounce, and autonomous strolls
 * along the taskbar with automatic edge turnaround.
 */
export function stepPetPhysics(
  prev: PetPhysicsBody,
  bounds: DesktopBounds,
  opts: PetPhysicsOptions,
  dtSecs: number,
  rng: () => number = Math.random,
): PetPhysicsStepResult {
  const dt = Math.min(Math.max(dtSecs, 0.001), 0.1);
  const dpr = Math.max(bounds.scaleFactor || 1, 0.5);
  const next: PetPhysicsBody = { ...prev };

  // Keep X inside monitor horizontal bounds
  if (next.x < bounds.minX) next.x = bounds.minX;
  if (next.x > bounds.maxX) next.x = bounds.maxX;

  let falling = false;

  // 1. Vertical Gravity & Taskbar Landing Bounce
  if (opts.gravityEnabled) {
    if (next.y < bounds.floorY - 0.5 || next.vy < 0) {
      next.grounded = false;
      falling = true;
      next.vy = Math.min(
        next.vy + GRAVITY_LOGICAL_PX_S2 * dpr * dt,
        MAX_FALL_SPEED_LOGICAL * dpr,
      );
      next.y += next.vy * dt;

      if (next.y >= bounds.floorY) {
        next.y = bounds.floorY;
        if (next.vy > BOUNCE_MIN_IMPACT_LOGICAL * dpr) {
          // Cute damped landing bounce
          next.vy = -next.vy * BOUNCE_RESTITUTION;
          next.grounded = false;
        } else {
          next.vy = 0;
          next.grounded = true;
          falling = false;
        }
      }
    } else {
      next.y = bounds.floorY;
      next.vy = 0;
      next.grounded = true;
    }
  } else {
    next.vy = 0;
    next.grounded = true;
  }

  // Clamp top ceiling
  if (next.y < bounds.minY) {
    next.y = bounds.minY;
    if (next.vy < 0) next.vy = 0;
  }

  // 2. Horizontal Autonomous Roaming (only when grounded and not paused)
  let walking = false;
  if (opts.roamingEnabled && !opts.paused && next.grounded) {
    next.modeTimerSecs -= dt;
    if (next.modeTimerSecs <= 0) {
      if (next.mode === "rest") {
        next.mode = "walk";
        next.modeTimerSecs = 2.5 + rng() * 3.8;
        // Prefer walking away from nearby screen edge
        const margin = 90 * dpr;
        if (next.x <= bounds.minX + margin) {
          next.facingLeft = false;
        } else if (next.x >= bounds.maxX - margin) {
          next.facingLeft = true;
        } else {
          next.facingLeft = rng() < 0.5;
        }
      } else {
        next.mode = "rest";
        next.modeTimerSecs = 4.0 + rng() * 6.0;
        next.vx = 0;
      }
    }

    if (next.mode === "walk") {
      const speed = WALK_SPEED_LOGICAL * dpr;
      next.vx = next.facingLeft ? -speed : speed;
      next.x += next.vx * dt;
      walking = true;

      if (next.x <= bounds.minX) {
        next.x = bounds.minX;
        next.facingLeft = false;
        next.vx = speed;
      } else if (next.x >= bounds.maxX) {
        next.x = bounds.maxX;
        next.facingLeft = true;
        next.vx = -speed;
      }
    } else {
      next.vx = 0;
    }
  } else {
    next.vx = 0;
    if (opts.paused && next.mode === "walk") {
      next.mode = "rest";
      next.modeTimerSecs = 2.5;
    }
  }

  const moved =
    Math.round(next.x) !== Math.round(prev.x) ||
    Math.round(next.y) !== Math.round(prev.y);

  return { body: next, moved, walking, falling };
}
