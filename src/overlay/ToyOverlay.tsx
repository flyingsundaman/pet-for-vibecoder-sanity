import { useEffect, useRef, useState } from "react";
import { api } from "../lib/tauriApi";
import type { ToyKind } from "../types";

const PIXEL_TOY_SPRITES: Record<ToyKind, { grid: string[]; palette: Record<string, string> }> = {
  // Coral-pink yarn ball for Byte the Cat
  yarn: {
    palette: {
      o: "#4a1728",
      m: "#f46b7d",
      l: "#ff9aa8",
      d: "#c94358",
      t: "#ffd6dd",
    },
    grid: [
      "....oooooo......",
      "..oomllllmoo....",
      ".omllmmmddmmo...",
      ".omlmmddmmllmo..",
      "ommmddmmllmmmo..",
      "ommddmllmmmmmo..",
      "ommdmllmmmddmo..",
      "ommmllmmmddmmo..",
      "ommllmmmddmmmo..",
      "omllmmmddmmmmo..",
      ".ommmmddmmmmo...",
      ".ommddmmmmmo....",
      "..oommmmmoot....",
      "....ooooooot....",
      "...........tt...",
      "............tt..",
    ],
  },
  // Golden pixel star for Spike the Hedgecoder
  star: {
    palette: {
      o: "#5e3d06",
      y: "#f6c967",
      l: "#fff2b2",
      d: "#d99b26",
    },
    grid: [
      ".......oo.......",
      "......oyyo......",
      "......ollyo.....",
      ".....ollyyo.....",
      ".ooooolyyydoooo.",
      "ollllllyyyyddddo",
      ".oolllyyyyyddoo.",
      "...olyyyyyddo...",
      "...oyyyyyyddo...",
      "..oyyyddyyyydo..",
      "..oyyddooyyddo..",
      ".oyyddo..oyddo..",
      ".oyddo....oddo..",
      "..ooo......ooo..",
      "................",
      "................",
    ],
  },
  // Iridescent soap bubble for Quack the Duck
  bubble: {
    palette: {
      o: "#2c7da0",
      c: "#6ee2f5",
      l: "#e0fbff",
      m: "#a8f0c6",
    },
    grid: [
      "....oooooooo....",
      "..ooccccccmmoo..",
      ".ocllcccccccmmo.",
      ".oclllccccccmmo.",
      "occlllcccccccmmo",
      "occllccccccccmmo",
      "occcccccccccccmo",
      "occcccccccccccmo",
      "occcccccccccccmo",
      "occccccccccccmmo",
      "ocmcccccccccmmo.",
      ".ocmmccccccmmmo.",
      ".oocmmmmmmmmmoo.",
      "..oocccccccmoo..",
      "....oooooooo....",
      "................",
    ],
  },
  // Bright tennis ball for Kibo the Shiba
  ball: {
    palette: {
      o: "#2d4a11",
      g: "#a3e635",
      l: "#d9f99d",
      d: "#65a30d",
      w: "#f8fafc",
    },
    grid: [
      "....oooooooo....",
      "..oogllgggggoo..",
      ".oglwwggggwwggo.",
      ".oglgwggggwgggo.",
      "oggllgwggwgggggo",
      "ogggggwggwggggdo",
      "ogggggwggwgggddo",
      "oggggwggggwggddo",
      "ogggwggggggwgddo",
      "oggwggggggggwddo",
      "ogwggggggggggddo",
      ".owgggggggggddo.",
      ".ogggggggggdddo.",
      "..oogggggddddo..",
      "....oooooooo....",
      "................",
    ],
  },
};

export function ToyOverlay() {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [toyKind, setToyKind] = useState<ToyKind>("yarn");
  const [rotation, setRotation] = useState(0);

  useEffect(() => {
    document.body.classList.add("overlay-mode");
    document.body.classList.remove("hub-mode");

    let unlisten: (() => void) | undefined;
    api.getDesktopToyState().then((ev) => {
      if (ev?.active) {
        setToyKind(ev.toyKind);
        setRotation(ev.rotation);
      }
    });
    api.onToyState((ev) => {
      if (ev.active) {
        setToyKind(ev.toyKind);
        setRotation(ev.rotation);
      }
    }).then((fn) => (unlisten = fn));

    return () => {
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const spec = PIXEL_TOY_SPRITES[toyKind] ?? PIXEL_TOY_SPRITES.yarn;
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.imageSmoothingEnabled = false;

    const scale = 3; // 16 * 3 = 48px
    for (let row = 0; row < spec.grid.length; row++) {
      const line = spec.grid[row];
      for (let col = 0; col < line.length; col++) {
        const ch = line[col];
        const color = spec.palette[ch];
        if (!color) continue;
        ctx.fillStyle = color;
        ctx.fillRect(col * scale, row * scale, scale, scale);
      }
    }
  }, [toyKind]);

  return (
    <div className="pointer-events-none flex h-full w-full items-center justify-center select-none">
      <canvas
        ref={canvasRef}
        width={48}
        height={48}
        data-testid="desktop-toy-canvas"
        className="pixelated drop-shadow-[0_4px_6px_rgba(0,0,0,0.45)]"
        style={{
          width: 48,
          height: 48,
          transform: `rotate(${Math.round(rotation)}deg)`,
        }}
      />
    </div>
  );
}
