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
    let disposed = false;
    let triedFallback = false;
    let startTime = performance.now();

    const render = (now: number) => {
      if (disposed) return;
      if (img.complete && img.naturalWidth > 0) {
        const slice = computeSpriteSlice(anim, now - startTime);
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
      rafId = requestAnimationFrame(render);
    };

    const startLoop = () => {
      if (disposed || rafId) return;
      startTime = performance.now();
      rafId = requestAnimationFrame(render);
    };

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
      if (rafId) cancelAnimationFrame(rafId);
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
