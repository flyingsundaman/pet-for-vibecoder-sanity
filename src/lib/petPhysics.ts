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
  const dt = Number.isFinite(dtSecs) ? Math.min(Math.max(dtSecs, 0.001), 0.1) : 0.033;
  const rawDpr = Number.isFinite(bounds.scaleFactor) ? bounds.scaleFactor : 1;
  const dpr = Math.max(rawDpr || 1, 0.5);
  const minX = Number.isFinite(bounds.minX) ? bounds.minX : 0;
  const maxX = Number.isFinite(bounds.maxX) ? Math.max(minX, bounds.maxX) : minX;
  const minY = Number.isFinite(bounds.minY) ? bounds.minY : 0;
  const floorY = Number.isFinite(bounds.floorY) ? Math.max(minY, bounds.floorY) : minY;

  const next: PetPhysicsBody = {
    ...prev,
    x: Number.isFinite(prev.x) ? prev.x : minX,
    y: Number.isFinite(prev.y) ? prev.y : floorY,
    vx: Number.isFinite(prev.vx) ? prev.vx : 0,
    vy: Number.isFinite(prev.vy) ? prev.vy : 0,
  };

  // Keep X inside monitor horizontal bounds
  if (next.x < minX) next.x = minX;
  if (next.x > maxX) next.x = maxX;

  let falling = false;
  let landed = false;

  // 1. Vertical Gravity, Airborne Toss Momentum & Taskbar Landing Bounce
  if (opts.gravityEnabled) {
    if (next.y < floorY - 0.5 || next.vy < 0) {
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
        if (next.x <= minX) {
          next.x = minX;
          next.vx = Math.abs(next.vx) * 0.48;
          next.facingLeft = false;
        } else if (next.x >= maxX) {
          next.x = maxX;
          next.vx = -Math.abs(next.vx) * 0.48;
          next.facingLeft = true;
        }
      }

      if (next.y >= floorY) {
        const impactSpeed = next.vy;
        next.y = floorY;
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
      next.y = floorY;
      next.vy = 0;
      next.grounded = true;
    }
  } else {
    next.vy = 0;
    next.vx = 0;
    next.grounded = true;
  }

  // Clamp top ceiling (supports negative minY matching transparent headroom above sprite)
  if (next.y < minY) {
    next.y = minY;
    if (next.vy < 0) next.vy = 0;
  }

  // 2. Active Fetch Chase / Return Steering OR Horizontal Autonomous Roaming
  let walking = false;
  let arrivedAtChaseTarget = false;

  if (opts.chaseTarget && next.grounded) {
    const safeTargetX = Number.isFinite(opts.chaseTarget.targetX)
      ? opts.chaseTarget.targetX
      : next.x;
    const clampedTarget = Math.min(Math.max(safeTargetX, minX), maxX);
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
        if (next.x <= minX + margin) {
          next.facingLeft = false;
        } else if (next.x >= maxX - margin) {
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

      if (next.x <= minX) {
        next.x = minX;
        next.facingLeft = false;
        next.vx = speed;
      } else if (next.x >= maxX) {
        next.x = maxX;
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

/**
 * Determines whether the overlay physics loop needs to step this tick.
 * Airborne gravity and active velocity NEVER pause just because the cursor
 * hovers over the pet, the quick menu is open, or Auto-Walk is turned off.
 */
export function shouldStepOverlayPhysics(
  body: PetPhysicsBody,
  bounds: DesktopBounds,
  opts: Pick<PetPhysicsOptions, "gravityEnabled" | "roamingEnabled" | "paused">,
  fetchStage: "idle" | "chasing" | "returning" | "eating",
  toyActive: boolean,
): boolean {
  if (fetchStage !== "idle" || toyActive) {
    return true;
  }

  const airborneOrMoving =
    !body.grounded ||
    Math.abs(body.vx) >= 0.5 ||
    Math.abs(body.vy) >= 0.5 ||
    (opts.gravityEnabled && bounds.floorY - body.y > 1.5);

  if (airborneOrMoving) {
    return true;
  }

  return opts.roamingEnabled && !opts.paused;
}

/**
 * True during falling, bouncing, tossed flight, or fetch sprints where 60Hz RAF pacing applies.
 */
export function isFastPhysicsActive(
  body: PetPhysicsBody,
  bounds: DesktopBounds,
  opts: Pick<PetPhysicsOptions, "gravityEnabled">,
  fetchStage: "idle" | "chasing" | "returning" | "eating",
): boolean {
  if (fetchStage === "chasing" || fetchStage === "returning") {
    return true;
  }

  return (
    !body.grounded ||
    Math.abs(body.vx) >= 0.5 ||
    Math.abs(body.vy) >= 0.5 ||
    (opts.gravityEnabled && bounds.floorY - body.y > 1.5)
  );
}

