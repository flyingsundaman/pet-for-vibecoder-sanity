import { useEffect, useRef, useState } from "react";
import { api } from "../lib/tauriApi";
import type { DesktopPropMode, SnackKind, ToyKind, ToyPhase } from "../types";

type PropSpriteKey = ToyKind | SnackKind;

interface PixelSpriteSpec {
  grid: string[];
  palette: Record<string, string>;
}

const PIXEL_PROP_SPRITES: Record<PropSpriteKey, PixelSpriteSpec> = {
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
  // Fresh Tuna fish snack
  fish: {
    palette: {
      o: "#163047",
      b: "#5eb5f7",
      l: "#b9e5ff",
      d: "#2d7ec2",
      w: "#ffffff",
      p: "#f472b6",
    },
    grid: [
      "................",
      "................",
      ".......oooo.....",
      ".....oobllboo...",
      "....obllllbbbo..",
      ".oo.oblwobbbddo.",
      "obboobllbbbbdddo",
      "obbbobbbbbbpdddo",
      "obbbobbbbbddddd.",
      "obboobbbbdddddo.",
      ".oo..obbbddddo..",
      "......oodddoo...",
      ".......oooo.....",
      "................",
      "................",
      "................",
    ],
  },
  // Steaming Ramen bowl snack
  ramen: {
    palette: {
      o: "#3a1d14",
      r: "#e85d5d",
      d: "#b53636",
      y: "#f6c967",
      n: "#fde68a",
      w: "#f8fafc",
      g: "#4fd180",
    },
    grid: [
      "....w....w......",
      ".....w....w.....",
      "....w....w......",
      "..oooooooooooo..",
      ".onyynnggnyynno.",
      ".oynnyyggyynnyo.",
      "ooorrrrrrrrrrooo",
      "orrrwwwwwwwwrrro",
      "orrrrrrrrrrrrrro",
      ".orrrddddddrrro.",
      "..orrrddddrrro..",
      "...orrrrrrrro...",
      "....ooddddoo....",
      "....oooooooo....",
      "................",
      "................",
    ],
  },
  // Pink-glazed Sprinkle Donut snack
  donut: {
    palette: {
      o: "#4a2511",
      p: "#f472b6",
      l: "#fbcfe8",
      b: "#d99b52",
      d: "#b0722c",
      y: "#fef08a",
      c: "#6ee2f5",
    },
    grid: [
      "................",
      "....oooooooo....",
      "..oopplppcppoo..",
      ".opplppppyppppo.",
      ".oppplppppppppo.",
      "oppppypooopcpppo",
      "opppppoo.ooppppo",
      "obppppoo.oopppbo",
      "obbpppbooopppdbo",
      "obbbppbbbbppddbo",
      ".obbbbbbbbbbddo.",
      ".oobbbbbbbbddoo.",
      "..ooobbbbbddoo..",
      "....oooooooo....",
      "................",
      "................",
    ],
  },
  // Iced Matcha latte cup snack
  matcha: {
    palette: {
      o: "#1f3a2a",
      g: "#4fd180",
      l: "#a7f3d0",
      d: "#2f9e5d",
      w: "#f8fafc",
      s: "#f6c967",
    },
    grid: [
      ".........ss.....",
      "........ss......",
      ".......ss.......",
      "...oooooooooo...",
      "..owwwwwwwwwwo..",
      "...ooollllooo...",
      "...ogllgglggo...",
      "...ogggggggdo...",
      "...oggglgggdo...",
      "...ogggggggdo...",
      "...oggggggddo...",
      "....oggggddo....",
      "....ogggdddo....",
      "....oooooooo....",
      "................",
      "................",
    ],
  },
};

function initialQueryProp(): { mode: DesktopPropMode; key: PropSpriteKey } {
  const hash = window.location.hash || "";
  const qIdx = hash.indexOf("?");
  if (qIdx !== -1) {
    const params = new URLSearchParams(hash.slice(qIdx + 1));
    const snack = params.get("snack") as SnackKind | null;
    if (snack && snack in PIXEL_PROP_SPRITES) {
      return { mode: "food", key: snack };
    }
    const toy = params.get("toy") as ToyKind | null;
    if (toy && toy in PIXEL_PROP_SPRITES) {
      return { mode: "toy", key: toy };
    }
  }
  return { mode: "toy", key: "yarn" };
}

export function ToyOverlay() {
  const initial = initialQueryProp();
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [mode, setMode] = useState<DesktopPropMode>(initial.mode);
  const [spriteKey, setSpriteKey] = useState<PropSpriteKey>(initial.key);
  const [phase, setPhase] = useState<ToyPhase>("flying");
  const [rotation, setRotation] = useState(0);

  useEffect(() => {
    document.body.classList.add("overlay-mode");
    document.body.classList.remove("hub-mode");

    let unlisten: (() => void) | undefined;
    const applyEvent = (
      ev: {
        active: boolean;
        mode: DesktopPropMode;
        toyKind: ToyKind;
        snackKind?: SnackKind | null;
        phase: ToyPhase;
        rotation: number;
      } | null,
    ) => {
      if (!ev?.active) {
        setPhase("flying");
        setRotation(0);
        return;
      }
      setMode(ev.mode);
      setPhase(ev.phase);
      setRotation(ev.rotation);
      if (ev.mode === "food" && ev.snackKind) {
        setSpriteKey(ev.snackKind);
      } else {
        setSpriteKey(ev.toyKind);
      }
    };

    api
      .getDesktopToyState()
      .then(applyEvent)
      .catch(() => {});
    api
      .onToyState(applyEvent)
      .then((fn) => (unlisten = fn))
      .catch(() => {});

    const handleRelease = () => {
      api.releaseDesktopToy().catch(() => {});
    };
    window.addEventListener("mouseup", handleRelease);
    window.addEventListener("pointerup", handleRelease);
    window.addEventListener("blur", handleRelease);

    return () => {
      unlisten?.();
      window.removeEventListener("mouseup", handleRelease);
      window.removeEventListener("pointerup", handleRelease);
      window.removeEventListener("blur", handleRelease);
    };
  }, []);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const spec = PIXEL_PROP_SPRITES[spriteKey] ?? PIXEL_PROP_SPRITES.yarn;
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
  }, [spriteKey]);

  const interactive = mode === "toy" && (phase === "ready" || phase === "grabbed");
  const isEating = mode === "food" && phase === "eating";

  const handleMouseDown = (e: React.MouseEvent) => {
    if (e.button !== 0 || !interactive) return;
    e.preventDefault();
    api.grabDesktopToy().catch(() => {});
  };

  return (
    <div
      data-testid="desktop-toy-root"
      data-prop-mode={mode}
      data-prop-key={spriteKey}
      onMouseDown={handleMouseDown}
      title={interactive ? "Click or drag & fling to play fetch!" : undefined}
      className={`relative flex h-full w-full flex-col items-center justify-center select-none ${
        phase === "grabbed"
          ? "cursor-grabbing"
          : interactive
            ? "cursor-grab"
            : "pointer-events-none"
      }`}
    >
      {phase === "ready" && mode === "toy" && (
        <span className="pointer-events-none absolute top-0.5 rounded-full border border-[#4fd180]/60 bg-[#151822]/90 px-1.5 py-0.5 font-mono text-[8px] font-semibold text-[#7be495] shadow">
          fling!
        </span>
      )}
      <div
        className={`flex items-center justify-center rounded-full transition-transform duration-100 ${
          phase === "grabbed"
            ? "scale-110"
            : phase === "ready" && mode === "toy"
              ? "ring-2 ring-[#4fd180]/55 ring-offset-2 ring-offset-transparent"
              : ""
        } ${isEating ? "animate-toy-nibble" : ""}`}
      >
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
    </div>
  );
}
