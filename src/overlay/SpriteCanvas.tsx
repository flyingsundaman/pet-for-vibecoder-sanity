import { useEffect, useRef, useState } from "react";
import { computeSpriteSlice } from "../lib/spriteMath";
import { api } from "../lib/tauriApi";
import type { PetManifest, PetState, StateAnimation } from "../types";

interface SpriteCanvasProps {
  petId: string;
  manifest: PetManifest;
  state: PetState;
  scale?: number;
  className?: string;
}

export function SpriteCanvas({
  petId,
  manifest,
  state,
  scale = 2,
  className = "",
}: SpriteCanvasProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [assetSrc, setAssetSrc] = useState<string>("");

  const anim: StateAnimation | undefined =
    manifest.states[state] ?? manifest.states.idle;

  useEffect(() => {
    let cancelled = false;
    if (!anim) return;
    api
      .readPetAsset(petId, anim.file)
      .then((src) => {
        if (!cancelled) setAssetSrc(src);
      })
      .catch(() => {
        if (!cancelled) setAssetSrc(`/builtin-pets/vibe-cat-default/idle.png`);
      });
    return () => {
      cancelled = true;
    };
  }, [petId, anim?.file]);

  useEffect(() => {
    if (!anim || anim.type !== "spritesheet" || !assetSrc) return;
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const img = new Image();
    let rafId = 0;
    let timerId = 0;
    let disposed = false;
    let triedFallback = false;
    let lastFrameIndex = -1;
    let startTime = performance.now();

    const shouldLoop = anim.loop ?? anim.loop_anim ?? true;
    const totalFrames = Math.max(1, anim.frames);
    const frameDurationMs = 1000 / Math.max(1, anim.fps);

    const clearScheduled = () => {
      if (timerId) {
        window.clearTimeout(timerId);
        timerId = 0;
      }
      if (rafId) {
        cancelAnimationFrame(rafId);
        rafId = 0;
      }
    };

    const drawAndSchedule = (now: number) => {
      if (disposed) return;
      if (typeof document !== "undefined" && document.hidden) {
        return;
      }

      const elapsed = Math.max(0, now - startTime);
      if (img.complete && img.naturalWidth > 0) {
        const slice = computeSpriteSlice(anim, elapsed);
        if (slice.frameIndex !== lastFrameIndex) {
          lastFrameIndex = slice.frameIndex;
          ctx.clearRect(0, 0, canvas.width, canvas.height);
          ctx.imageSmoothingEnabled = false;
          ctx.drawImage(
            img,
            slice.sx,
            slice.sy,
            slice.sw,
            slice.sh,
            0,
            0,
            canvas.width,
            canvas.height,
          );
        }

        if (!shouldLoop && slice.frameIndex >= totalFrames - 1) {
          return;
        }
        if (totalFrames <= 1) {
          return;
        }
      }

      const msUntilNext = Math.max(
        16,
        Math.ceil(frameDurationMs - (elapsed % frameDurationMs)),
      );
      timerId = window.setTimeout(() => {
        timerId = 0;
        if (disposed) return;
        rafId = requestAnimationFrame((ts) => {
          rafId = 0;
          drawAndSchedule(ts);
        });
      }, msUntilNext);
    };

    const startLoop = () => {
      if (disposed || rafId || timerId) return;
      startTime = performance.now();
      drawAndSchedule(startTime);
    };

    const handleVisibilityChange = () => {
      if (disposed) return;
      if (document.hidden) {
        clearScheduled();
      } else if (img.complete && img.naturalWidth > 0) {
        lastFrameIndex = -1;
        startLoop();
      }
    };

    if (typeof document !== "undefined") {
      document.addEventListener("visibilitychange", handleVisibilityChange);
    }

    img.onload = startLoop;
    img.onerror = () => {
      if (disposed || triedFallback) return;
      triedFallback = true;
      img.src = "/builtin-pets/vibe-cat-default/idle.png";
    };
    img.src = assetSrc;

    if (img.complete && img.naturalWidth > 0) {
      startLoop();
    }

    return () => {
      disposed = true;
      img.onload = null;
      img.onerror = null;
      clearScheduled();
      if (typeof document !== "undefined") {
        document.removeEventListener("visibilitychange", handleVisibilityChange);
      }
    };
  }, [anim, assetSrc, scale]);

  if (!anim) {
    return null;
  }

  const displayW = Math.round(
    (anim.type === "spritesheet" ? anim.frameWidth : 64) * scale,
  );
  const displayH = Math.round(
    (anim.type === "spritesheet" ? anim.frameHeight : 64) * scale,
  );

  if (anim.type === "gif") {
    return (
      <img
        src={assetSrc}
        alt={`${manifest.name} (${state})`}
        width={displayW}
        height={displayH}
        draggable={false}
        className={`pixelated select-none object-contain ${className}`}
        style={{ width: displayW, height: displayH }}
      />
    );
  }

  return (
    <canvas
      ref={canvasRef}
      width={displayW}
      height={displayH}
      className={`pixelated select-none ${className}`}
      style={{ width: displayW, height: displayH }}
    />
  );
}
