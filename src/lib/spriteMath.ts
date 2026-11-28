import type { StateAnimation } from "../types";

export interface SpriteFrameSlice {
  sx: number;
  sy: number;
  sw: number;
  sh: number;
  frameIndex: number;
}

/**
 * Pure frame math for horizontal sprite sheets (unit-tested).
 */
export function computeSpriteSlice(
  anim: Extract<StateAnimation, { type: "spritesheet" }>,
  elapsedMs: number,
): SpriteFrameSlice {
  const totalFrames = Math.max(1, anim.frames);
  const fps = Math.max(1, anim.fps);
  const shouldLoop = anim.loop ?? anim.loop_anim ?? true;
  const rawIndex = Math.floor((elapsedMs / 1000) * fps);
  const frameIndex = shouldLoop
    ? rawIndex % totalFrames
    : Math.min(rawIndex, totalFrames - 1);

  return {
    sx: frameIndex * anim.frameWidth,
    sy: 0,
    sw: anim.frameWidth,
    sh: anim.frameHeight,
    frameIndex,
  };
}

export function formatStreakDuration(totalSecs: number): string {
  const hrs = Math.floor(totalSecs / 3600);
  const mins = Math.floor((totalSecs % 3600) / 60);
  if (hrs > 0) return `${hrs}h ${mins}m`;
  return `${mins}m`;
}
