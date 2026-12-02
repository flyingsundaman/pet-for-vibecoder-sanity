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

export interface ChaseTarget {
  /** Target window physical X position to run toward. */
  targetX: number;
  /** Speed multiplier over regular strolling (default 3.2x). */
  speedMultiplier?: number;
  /** Stop tolerance in logical pixels (default 14). */
  stopToleranceLogical?: number;
}

export interface PetPhysicsOptions {
  gravityEnabled: boolean;
  roamingEnabled: boolean;
  paused: boolean;
  chaseTarget?: ChaseTarget | null;
}

export interface PetPhysicsStepResult {
  body: PetPhysicsBody;
  moved: boolean;
  walking: boolean;
  falling: boolean;
  landed: boolean;
  arrivedAtChaseTarget: boolean;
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
 * Pure physics, toss momentum, chase-fetch steering, and autonomous roaming step (30Hz).
 * Supports negative `bounds.minY` (transparent headroom above the pet sprite) so lifting
 * the pet flush to the top of the monitor never triggers ceiling snap-back glitches.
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
  let landed = false;

  // 1. Vertical Gravity, Airborne Toss Momentum & Taskbar Landing Bounce
  if (opts.gravityEnabled) {
    if (next.y < bounds.floorY - 0.5 || next.vy < 0) {
      next.grounded = false;
      falling = true;
      next.vy = Math.min(
        next.vy + GRAVITY_LOGICAL_PX_S2 * dpr * dt,
        MAX_FALL_SPEED_LOGICAL * dpr,
      );
      next.y += next.vy * dt;

      // Apply playful horizontal toss momentum while airborne
      if (Math.abs(next.vx) > 2) {
        next.x += next.vx * dt;
        next.vx *= 0.985;
        if (next.x <= bounds.minX) {
          next.x = bounds.minX;
          next.vx = Math.abs(next.vx) * 0.48;
          next.facingLeft = false;
        } else if (next.x >= bounds.maxX) {
          next.x = bounds.maxX;
          next.vx = -Math.abs(next.vx) * 0.48;
          next.facingLeft = true;
        }
      }

      if (next.y >= bounds.floorY) {
        const impactSpeed = next.vy;
        next.y = bounds.floorY;
        if (impactSpeed > BOUNCE_MIN_IMPACT_LOGICAL * dpr) {
          // Cute damped landing bounce + touchdown squash trigger
          next.vy = -impactSpeed * BOUNCE_RESTITUTION;
          next.vx *= 0.55;
          next.grounded = false;
          landed = true;
        } else {
          next.vy = 0;
          next.vx = 0;
          next.grounded = true;
          falling = false;
          if (!prev.grounded && impactSpeed > 90 * dpr) {
            landed = true;
          }
        }
      }
    } else {
      next.y = bounds.floorY;
      next.vy = 0;
      next.grounded = true;
    }
  } else {
    next.vy = 0;
    next.vx = 0;
    next.grounded = true;
  }

  // Clamp top ceiling (supports negative minY matching transparent headroom above sprite)
  if (next.y < bounds.minY) {
    next.y = bounds.minY;
    if (next.vy < 0) next.vy = 0;
  }

  // 2. Active Fetch Chase / Return Steering OR Horizontal Autonomous Roaming
  let walking = false;
  let arrivedAtChaseTarget = false;

  if (opts.chaseTarget && next.grounded) {
    const clampedTarget = Math.min(
      Math.max(opts.chaseTarget.targetX, bounds.minX),
      bounds.maxX,
    );
    const delta = clampedTarget - next.x;
    const tol = (opts.chaseTarget.stopToleranceLogical ?? 14) * dpr;
    if (Math.abs(delta) <= tol) {
      next.vx = 0;
      next.mode = "rest";
      arrivedAtChaseTarget = true;
    } else {
      const mult = opts.chaseTarget.speedMultiplier ?? 3.2;
      const speed = WALK_SPEED_LOGICAL * mult * dpr;
      const stepDist = Math.min(Math.abs(delta), speed * dt);
      next.facingLeft = delta < 0;
      next.vx = delta < 0 ? -speed : speed;
      next.x += delta < 0 ? -stepDist : stepDist;
      next.mode = "walk";
      walking = true;
    }
  } else if (opts.roamingEnabled && !opts.paused && next.grounded) {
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
    if (next.grounded) {
      next.vx = 0;
    }
    if (opts.paused && next.mode === "walk") {
      next.mode = "rest";
      next.modeTimerSecs = 2.5;
    }
  }

  const moved =
    Math.round(next.x) !== Math.round(prev.x) ||
    Math.round(next.y) !== Math.round(prev.y);

  return { body: next, moved, walking, falling, landed, arrivedAtChaseTarget };
}
