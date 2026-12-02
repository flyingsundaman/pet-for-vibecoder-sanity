import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  currentMonitor,
  getCurrentWindow,
  PhysicalPosition,
} from "@tauri-apps/api/window";
import {
  Gamepad2,
  Heart,
  MessageSquare,
  Moon,
  Send,
  Settings,
  Sparkles,
  Utensils,
  X,
} from "lucide-react";
import {
  createInitialPhysicsBody,
  stepPetPhysics,
  type ChaseTarget,
  type DesktopBounds,
  type PetPhysicsBody,
} from "../lib/petPhysics";
import { playGentleChime } from "../lib/sound";
import { api, isTauriRuntime, toyKindForPet } from "../lib/tauriApi";
import type {
  ActivePetSlot,
  AppConfig,
  ChatMessage,
  DesktopToyEvent,
  OverlayHitRect,
  PetCareState,
  PetRuntimeStatus,
  PetState,
  PetSummary,
  SnackKind,
} from "../types";
import { SpriteCanvas } from "./SpriteCanvas";

const SNACK_MENU: {
  id: SnackKind;
  emoji: string;
  label: string;
  bonus: string;
}[] = [
  { id: "fish", emoji: "🐟", label: "Tuna", bonus: "+28 Full" },
  { id: "ramen", emoji: "🍜", label: "Ramen", bonus: "+35 Full" },
  { id: "donut", emoji: "🍩", label: "Donut", bonus: "+18 Mood" },
  { id: "matcha", emoji: "🍵", label: "Matcha", bonus: "+15 Both" },
];

function parseInstanceIdFromHash(): string {
  const hash = window.location.hash || "";
  const qIdx = hash.indexOf("?");
  if (qIdx === -1) return "primary";
  const params = new URLSearchParams(hash.slice(qIdx + 1));
  return params.get("instance") || "primary";
}

export function OverlayApp() {
  const instanceId = useMemo(() => parseInstanceIdFromHash(), []);
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [pets, setPets] = useState<PetSummary[]>([]);
  const [status, setStatus] = useState<PetRuntimeStatus>({
    instanceId,
    state: "idle",
    bubbleText: null,
    playChime: false,
    chimeKind: null,
    activeApp: null,
    dndActive: false,
    codingStreakSecs: 0,
  });

  const [bubbleVisible, setBubbleVisible] = useState(false);
  const [chatOpen, setChatOpen] = useState(false);
  const [menuOpen, setMenuOpen] = useState(false);
  const [menuPinned, setMenuPinned] = useState(false);
  const [feedTrayOpen, setFeedTrayOpen] = useState(false);
  const [isHovered, setIsHovered] = useState(false);
  const [isWalking, setIsWalking] = useState(false);
  const [isChasing, setIsChasing] = useState(false);
  const [facingLeft, setFacingLeft] = useState(false);
  const [input, setInput] = useState("");
  const [chatHistory, setChatHistory] = useState<ChatMessage[]>([]);
  const [sending, setSending] = useState(false);

  // Cozy play/feed visual FX
  const [careOverride, setCareOverride] = useState<PetCareState | null>(null);
  const [droppingSnack, setDroppingSnack] = useState<{
    id: number;
    emoji: string;
  } | null>(null);
  const [floatingBurst, setFloatingBurst] = useState<{
    id: number;
    text: string;
  } | null>(null);

  const dismissTimer = useRef<number | null>(null);
  const menuCloseTimer = useRef<number | null>(null);
  const fxTimer = useRef<number | null>(null);
  const snackTimer = useRef<number | null>(null);
  const menuPinnedRef = useRef(false);

  // Interactive DOM refs measured for pixel-accurate click-through hit-testing
  const rootRef = useRef<HTMLDivElement | null>(null);
  const spriteHitboxRef = useRef<HTMLDivElement | null>(null);
  const quickMenuRef = useRef<HTMLDivElement | null>(null);
  const bubbleRef = useRef<HTMLDivElement | null>(null);
  const quickChatRef = useRef<HTMLDivElement | null>(null);

  // Physics, drag, and fetch choreography refs (kept out of React render cycle for 0-jank motion)
  const draggingRef = useRef(false);
  const bodyRef = useRef<PetPhysicsBody | null>(null);
  const boundsRef = useRef<DesktopBounds | null>(null);
  const toyRef = useRef<DesktopToyEvent | null>(null);
  const fetchStageRef = useRef<"idle" | "chasing" | "returning">("idle");
  const fetchReturnStartedAtRef = useRef(0);
  const physicsCfgRef = useRef({
    gravityEnabled: true,
    roamingEnabled: true,
    paused: false,
  });

  useEffect(() => {
    menuPinnedRef.current = menuPinned;
  }, [menuPinned]);

  const showFloatingBurst = useCallback((text: string) => {
    setFloatingBurst({ id: Date.now(), text });
    if (fxTimer.current) window.clearTimeout(fxTimer.current);
    fxTimer.current = window.setTimeout(() => {
      setFloatingBurst(null);
    }, 1350);
  }, []);

  const syncHitRects = useCallback(
    (forceInteractive?: boolean) => {
      const nodes = [
        spriteHitboxRef.current,
        quickMenuRef.current,
        bubbleRef.current,
        quickChatRef.current,
      ];
      const rects: OverlayHitRect[] = [];
      for (const el of nodes) {
        if (!el) continue;
        const r = el.getBoundingClientRect();
        if (r.width > 0 && r.height > 0) {
          rects.push({ x: r.x, y: r.y, width: r.width, height: r.height });
        }
      }
      api
        .setOverlayHitRects(
          instanceId,
          rects,
          forceInteractive ?? draggingRef.current,
        )
        .catch(() => {});
    },
    [instanceId],
  );

  const clearMenuCloseTimer = () => {
    if (menuCloseTimer.current) {
      window.clearTimeout(menuCloseTimer.current);
      menuCloseTimer.current = null;
    }
  };

  const handleHoverEnter = () => {
    clearMenuCloseTimer();
    setIsHovered(true);
    if (!chatOpen) {
      setMenuOpen(true);
    }
  };

  const handleHoverLeave = () => {
    setIsHovered(false);
    if (menuPinnedRef.current) return;
    clearMenuCloseTimer();
    menuCloseTimer.current = window.setTimeout(() => {
      if (!menuPinnedRef.current) {
        setMenuOpen(false);
        setFeedTrayOpen(false);
      }
    }, 450);
  };

  const closeMenu = () => {
    clearMenuCloseTimer();
    menuPinnedRef.current = false;
    setMenuPinned(false);
    setMenuOpen(false);
    setFeedTrayOpen(false);
  };

  // Keep live physics pause/toggle flags synced with React state
  useEffect(() => {
    const busyOrAsleep =
      status.dndActive ||
      status.state === "sleep" ||
      status.state === "thinking" ||
      status.state === "celebrate" ||
      status.state === "error" ||
      status.state === "talk";

    physicsCfgRef.current = {
      gravityEnabled: config?.gravityEnabled ?? true,
      roamingEnabled: config?.roamingEnabled ?? true,
      paused: isHovered || menuOpen || menuPinned || chatOpen || busyOrAsleep,
    };
  }, [
    config?.gravityEnabled,
    config?.roamingEnabled,
    isHovered,
    menuOpen,
    menuPinned,
    chatOpen,
    status.dndActive,
    status.state,
  ]);

  useEffect(() => {
    document.body.classList.add("overlay-mode");
    document.body.classList.remove("hub-mode");

    let unlistenStatus: (() => void) | undefined;
    let unlistenCfg: (() => void) | undefined;
    let unlistenPets: (() => void) | undefined;
    let unlistenSummon: (() => void) | undefined;
    let unlistenPointerLeft: (() => void) | undefined;
    let unlistenToy: (() => void) | undefined;

    Promise.all([
      api.getConfig(),
      api.listPets(),
      api.getInstanceStatus(instanceId),
    ]).then(([cfg, petList, rt]) => {
      setConfig(cfg);
      setPets(petList);
      setStatus(rt);
      if (rt.bubbleText) {
        setBubbleVisible(true);
        if (dismissTimer.current) window.clearTimeout(dismissTimer.current);
        dismissTimer.current = window.setTimeout(() => {
          setBubbleVisible(false);
        }, 9000);
      }
    });

    api
      .onStatusChanged((next) => {
        if ((next.instanceId ?? "primary") !== instanceId) return;
        setStatus(next);
        if (next.bubbleText) {
          setBubbleVisible(true);
          if (dismissTimer.current) window.clearTimeout(dismissTimer.current);
          dismissTimer.current = window.setTimeout(() => {
            setBubbleVisible(false);
          }, 9000);
        }
        if (next.playChime) {
          api.getConfig().then((c) => {
            if (c.sanity.soundEnabled) {
              playGentleChime(next.chimeKind, c.sanity.soundVolume);
            }
          });
        }
      })
      .then((fn) => (unlistenStatus = fn));

    api
      .onConfigUpdated((cfg) => {
        setConfig(cfg);
        if (cfg.petCare?.[instanceId]) {
          setCareOverride(cfg.petCare[instanceId]);
        }
      })
      .then((fn) => (unlistenCfg = fn));

    api
      .onPetsUpdated(() => {
        api.listPets().then(setPets);
      })
      .then((fn) => (unlistenPets = fn));

    api
      .onSummonQuickChat(() => {
        if (instanceId === "primary") {
          setChatOpen(true);
          closeMenu();
        }
      })
      .then((fn) => (unlistenSummon = fn));

    api
      .onOverlayPointerLeft((leftInstanceId) => {
        if (leftInstanceId === instanceId) {
          handleHoverLeave();
        }
      })
      .then((fn) => (unlistenPointerLeft = fn));

    api
      .onToyState((ev) => {
        if (ev.ownerInstanceId !== instanceId) return;
        if (!ev.active) {
          toyRef.current = null;
          fetchStageRef.current = "idle";
          setIsChasing(false);
          return;
        }
        toyRef.current = ev;
        if (
          (ev.phase === "flying" || ev.phase === "settled") &&
          fetchStageRef.current === "idle"
        ) {
          fetchStageRef.current = "chasing";
          setIsChasing(true);
        } else if (ev.phase === "carried" && fetchStageRef.current !== "returning") {
          fetchStageRef.current = "returning";
          fetchReturnStartedAtRef.current = performance.now();
          setIsChasing(true);
        }
      })
      .then((fn) => (unlistenToy = fn));

    return () => {
      if (dismissTimer.current) window.clearTimeout(dismissTimer.current);
      if (fxTimer.current) window.clearTimeout(fxTimer.current);
      if (snackTimer.current) window.clearTimeout(snackTimer.current);
      clearMenuCloseTimer();
      unlistenStatus?.();
      unlistenCfg?.();
      unlistenPets?.();
      unlistenSummon?.();
      unlistenPointerLeft?.();
      unlistenToy?.();
    };
  }, [instanceId]);

  // Desktop Gravity, Smooth Rust-Backed Drag Release, Fetch Chase & Taskbar Roaming Loop
  useEffect(() => {
    if (!isTauriRuntime()) return;
    const win = getCurrentWindow();
    let active = true;
    let unlistenDragEnd: (() => void) | undefined;
    let tickInFlight = false;
    let lastTickMs = performance.now();
    let monitorRefreshCounter = 0;

    const refreshMonitorBounds = async () => {
      try {
        const [monitor, size] = await Promise.all([
          currentMonitor(),
          win.outerSize(),
        ]);
        if (!monitor || !active) return;
        const dpr = monitor.scaleFactor || 1;
        const wa = monitor.workArea ?? {
          position: monitor.position,
          size: monitor.size,
        };
        // Account for transparent headroom above the sprite so lifting to top edge (y=0) never glitches!
        const spriteRect = spriteHitboxRef.current?.getBoundingClientRect();
        const spriteTopLogical =
          spriteRect && spriteRect.height > 0 ? spriteRect.y : 204;
        const feetOffset = Math.round(10 * dpr);
        const horizontalMargin = Math.round(16 * dpr);
        boundsRef.current = {
          minX: wa.position.x - horizontalMargin,
          maxX: wa.position.x + wa.size.width - size.width + horizontalMargin,
          minY: wa.position.y - Math.round(spriteTopLogical * dpr),
          floorY: wa.position.y + wa.size.height - size.height + feetOffset,
          scaleFactor: dpr,
        };
      } catch {
        // Ignore transient monitor query failures (e.g., locked desktop / sleep)
      }
    };

    const init = async () => {
      await refreshMonitorBounds();
      try {
        const pos = await win.outerPosition();
        if (!active) return;
        const floorY = boundsRef.current?.floorY ?? pos.y;
        const grounded = pos.y >= floorY - 2;
        bodyRef.current = createInitialPhysicsBody(pos.x, pos.y, grounded);
        setFacingLeft(bodyRef.current.facingLeft);
      } catch {
        // Ignore if window closed during init
      }
    };

    init();

    api
      .onOverlayDragEnded(async (ev) => {
        if (ev.instanceId !== instanceId || !active) return;
        await refreshMonitorBounds();
        if (!active) return;
        const floorY = boundsRef.current?.floorY ?? ev.y;
        const stayedGrounded = !ev.moved && ev.y >= floorY - 4;
        bodyRef.current = {
          ...(bodyRef.current ?? createInitialPhysicsBody(ev.x, ev.y, stayedGrounded)),
          x: ev.x,
          y: ev.y,
          vx: ev.moved ? ev.vx : 0,
          vy: ev.moved ? ev.vy : 0,
          grounded: stayedGrounded,
          mode: "rest",
          modeTimerSecs: 2.2,
        };
        draggingRef.current = false;
        syncHitRects(false);
      })
      .then((fn) => {
        if (active) unlistenDragEnd = fn;
        else fn();
      });

    const intervalId = window.setInterval(async () => {
      if (!active || tickInFlight || draggingRef.current) return;
      const now = performance.now();
      const dt = Math.min((now - lastTickMs) / 1000, 0.08);
      lastTickMs = now;

      monitorRefreshCounter += 1;
      if (monitorRefreshCounter >= 90) {
        monitorRefreshCounter = 0;
        await refreshMonitorBounds();
      }

      if (!bodyRef.current || !boundsRef.current) return;

      // Determine active chase target when playing Throw & Fetch
      let chaseTarget: ChaseTarget | null = null;
      const stage = fetchStageRef.current;
      const toy = toyRef.current;
      const dpr = boundsRef.current.scaleFactor || 1;

      if (stage === "chasing" && toy && toy.active) {
        chaseTarget = {
          targetX: toy.x - 160 * dpr,
          speedMultiplier: 3.4,
          stopToleranceLogical: 22,
        };
      } else if (stage === "returning" && toy && toy.active) {
        chaseTarget = {
          targetX: toy.homeX,
          speedMultiplier: 2.5,
          stopToleranceLogical: 20,
        };
      }

      const step = stepPetPhysics(
        bodyRef.current,
        boundsRef.current,
        {
          ...physicsCfgRef.current,
          chaseTarget,
        },
        dt,
      );
      bodyRef.current = step.body;

      setIsWalking((prev) => (prev === step.walking ? prev : step.walking));
      setFacingLeft((prev) =>
        prev === step.body.facingLeft ? prev : step.body.facingLeft,
      );

      // Advance Fetch Choreography Transitions
      if (stage === "chasing" && toy && toy.active) {
        const petCenterX = step.body.x + 160 * dpr;
        const horizontalClose =
          step.arrivedAtChaseTarget || Math.abs(petCenterX - toy.x) <= 44 * dpr;
        const toyReachable = toy.y >= toy.floorY - 95 * dpr;
        if (horizontalClose && toyReachable) {
          fetchStageRef.current = "returning";
          fetchReturnStartedAtRef.current = now;
          api.catchDesktopToy(instanceId).catch(() => {});
        }
      } else if (stage === "returning" && toy && toy.active) {
        const timedOut = now - fetchReturnStartedAtRef.current > 4500;
        if (step.arrivedAtChaseTarget || timedOut) {
          fetchStageRef.current = "idle";
          toyRef.current = null;
          setIsChasing(false);
          api
            .completeToyFetch(instanceId)
            .then((care) => {
              setCareOverride(care);
              showFloatingBurst("+18 Mood 💖");
            })
            .catch(() => {});
        }
      }

      if (step.moved) {
        tickInFlight = true;
        const targetX = Math.round(step.body.x);
        const targetY = Math.round(step.body.y);
        try {
          await win.setPosition(new PhysicalPosition(targetX, targetY));
        } catch {
          // Ignore if window hidden or closing
        } finally {
          tickInFlight = false;
        }
      }
    }, 33);

    const handleReleaseDrag = () => {
      if (draggingRef.current) {
        api.endOverlayDrag(instanceId).catch(() => {
          draggingRef.current = false;
        });
      }
    };
    window.addEventListener("mouseup", handleReleaseDrag);
    window.addEventListener("blur", handleReleaseDrag);

    return () => {
      active = false;
      window.clearInterval(intervalId);
      window.removeEventListener("mouseup", handleReleaseDrag);
      window.removeEventListener("blur", handleReleaseDrag);
      unlistenDragEnd?.();
    };
  }, [instanceId, showFloatingBurst, syncHitRects]);

  const slot: ActivePetSlot | null = useMemo(() => {
    if (!config) return null;
    const found = (config.activePets ?? []).find(
      (s) => s.instanceId === instanceId,
    );
    if (found) return found;
    return {
      instanceId,
      petId: config.activePetId,
      label: "VibePet",
      scale: config.petScale,
      boundSource: "all",
      enabled: true,
    };
  }, [config, instanceId]);

  const activePet =
    pets.find((p) => p.id === slot?.petId) ?? pets[0] ?? null;

  const careState: PetCareState = careOverride ??
    config?.petCare?.[instanceId] ?? {
      hunger: 85,
      happiness: 85,
      snacksEaten: 0,
      fetchesPlayed: 0,
      lastUpdatedUnix: 0,
    };

  // Report live interactive DOM rects to Rust so empty transparent pixels stay click-through
  useEffect(() => {
    if (!activePet || !config || !slot) return;
    syncHitRects();
    const rafId = window.requestAnimationFrame(() => syncHitRects());
    let observer: ResizeObserver | undefined;
    if (typeof ResizeObserver !== "undefined" && rootRef.current) {
      observer = new ResizeObserver(() => syncHitRects());
      observer.observe(rootRef.current);
    }
    return () => {
      window.cancelAnimationFrame(rafId);
      observer?.disconnect();
    };
  }, [
    syncHitRects,
    activePet,
    config,
    slot,
    menuOpen,
    menuPinned,
    feedTrayOpen,
    chatOpen,
    bubbleVisible,
    status.bubbleText,
  ]);

  const handleDragStart = (e: React.MouseEvent) => {
    if (e.button !== 0 || !isTauriRuntime()) return;
    e.preventDefault();
    draggingRef.current = true;
    setIsWalking(false);
    api.beginOverlayDrag(instanceId).catch(() => {
      draggingRef.current = false;
    });
  };

  const handleToggleDnd = async () => {
    if (!config) return;
    const next: AppConfig = {
      ...config,
      sanity: { ...config.sanity, dndManual: !config.sanity.dndManual },
    };
    const saved = await api.saveConfig(next);
    setConfig(saved);
    closeMenu();
  };

  const handleSendChat = async (e: React.FormEvent) => {
    e.preventDefault();
    const text = input.trim();
    if (!text || sending) return;
    const nextHistory: ChatMessage[] = [
      ...chatHistory,
      { role: "user", content: text },
    ];
    setChatHistory(nextHistory);
    setInput("");
    setSending(true);
    try {
      const res = await api.chatWithPet(nextHistory, instanceId);
      setChatHistory((prev) => [
        ...prev,
        { role: "assistant", content: res.reply },
      ]);
      setStatus((prev) => ({
        ...prev,
        state: "talk",
        bubbleText: res.reply,
      }));
      setBubbleVisible(true);
    } finally {
      setSending(false);
    }
  };

  const handlePatPet = async () => {
    closeMenu();
    const updated = await api.patPet(instanceId);
    setCareOverride(updated);
    showFloatingBurst("+8 Mood 💖");
    if (!isTauriRuntime()) {
      setStatus((prev) => ({
        ...prev,
        state: "celebrate",
        bubbleText: "Purr... keep shipping, you got this!",
      }));
    }
    setBubbleVisible(true);
  };

  const handleFeedSnack = async (snack: (typeof SNACK_MENU)[number]) => {
    closeMenu();
    setDroppingSnack({ id: Date.now(), emoji: snack.emoji });
    if (snackTimer.current) window.clearTimeout(snackTimer.current);
    snackTimer.current = window.setTimeout(() => {
      setDroppingSnack(null);
    }, 900);

    const updated = await api.feedPet(instanceId, snack.id);
    setCareOverride(updated);
    showFloatingBurst(`${snack.emoji} ${snack.bonus} 💖`);
    if (!isTauriRuntime()) {
      setStatus((prev) => ({
        ...prev,
        state: "celebrate",
        bubbleText: `Nom nom! Loved that ${snack.label}!`,
      }));
    }
    setBubbleVisible(true);
  };

  const handleThrowToy = async () => {
    if (!activePet) return;
    closeMenu();
    const toyKind = toyKindForPet(activePet.id);
    if (!isTauriRuntime()) {
      await api.throwDesktopToy(instanceId, toyKind);
      const updated = await api.completeToyFetch(instanceId);
      setCareOverride(updated);
      showFloatingBurst("🎾 Fetch! +18 Mood 💖");
      setStatus((prev) => ({
        ...prev,
        state: "celebrate",
        bubbleText: "Caught it! Best fetch ever — throw again!",
      }));
      setBubbleVisible(true);
      return;
    }
    try {
      await api.throwDesktopToy(instanceId, toyKind);
      showFloatingBurst("🎾 Go fetch!");
    } catch {
      // Ignore if pet window hidden
    }
  };

  if (!activePet || !config || !slot) {
    return null;
  }

  const renderedState: PetState = status.dndActive
    ? "sleep"
    : isWalking &&
        (isChasing || status.state === "idle" || status.state === "coding")
      ? "walk"
      : status.state;

  return (
    <div
      ref={rootRef}
      className="relative flex h-full w-full flex-col items-center justify-end px-3 pt-3 pb-2 select-none"
    >
      {/* Speech Bubble or Inline Quick Chat */}
      {chatOpen ? (
        <div
          ref={quickChatRef}
          data-testid="pet-quick-chat"
          className="mb-2 w-full max-w-[290px] rounded-2xl border border-[#333950] bg-[#151822]/95 p-3 text-[#e6ebf5] shadow-2xl backdrop-blur-md"
        >
          <div className="mb-2 flex items-center justify-between text-xs text-[#9aa3ba]">
            <span className="flex items-center gap-1.5 font-mono text-[#7be495]">
              <Sparkles className="h-3.5 w-3.5" />
              {slot.label || activePet.name}
            </span>
            <button
              onClick={() => setChatOpen(false)}
              className="rounded-md p-1 hover:bg-[#252a3b]"
              aria-label="Close chat"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
          {status.bubbleText && (
            <p className="mb-2 max-h-24 overflow-y-auto rounded-lg bg-[#1c202e] p-2 text-xs leading-relaxed text-[#dce3f2]">
              {status.bubbleText}
            </p>
          )}
          <form onSubmit={handleSendChat} className="flex items-center gap-1.5">
            <input
              value={input}
              onChange={(e) => setInput(e.target.value)}
              placeholder="Rubber-duck a bug..."
              autoFocus
              className="w-full rounded-lg border border-[#333950] bg-[#0e1017] px-2.5 py-1.5 text-xs text-white placeholder-[#68718a] focus:border-[#7be495] focus:outline-none"
            />
            <button
              type="submit"
              disabled={sending}
              className="rounded-lg bg-[#4fd180] p-1.5 text-[#0e1017] transition hover:bg-[#7be495] disabled:opacity-50"
              aria-label="Send message"
            >
              <Send className="h-3.5 w-3.5" />
            </button>
          </form>
        </div>
      ) : (
        bubbleVisible &&
        status.bubbleText && (
          <div
            ref={bubbleRef}
            data-testid="pet-speech-bubble"
            onClick={() => setBubbleVisible(false)}
            title="Click to dismiss"
            className="mb-2 max-w-[270px] cursor-pointer rounded-2xl rounded-bl-sm border border-[#333950] bg-[#151822]/95 px-3 py-2 text-xs leading-relaxed text-[#e6ebf5] shadow-xl backdrop-blur-md transition hover:border-[#7be495]/60"
          >
            {status.bubbleText}
          </div>
        )
      )}

      {/* Unified Hover Wrapper (Menu + Snack Tray + Zero-Gap Bridge + Pet Sprite) */}
      <div
        data-testid="pet-hover-zone"
        onMouseEnter={handleHoverEnter}
        onMouseLeave={handleHoverLeave}
        className="group relative flex flex-col items-center"
      >
        {/* Quick Action Strip + Snack Picker + Compact Hover Care Bars */}
        {(menuOpen || menuPinned) && !chatOpen && (
          <div
            ref={quickMenuRef}
            data-testid="pet-quick-menu"
            onMouseEnter={handleHoverEnter}
            onMouseDown={(e) => e.stopPropagation()}
            className="flex flex-col items-center pb-2"
          >
            {/* Inline Snack Picker Tray (mounted only when Feed toggled) */}
            {feedTrayOpen && (
              <div
                data-testid="pet-snack-tray"
                className="mb-1.5 flex items-center gap-1 rounded-xl border border-[#333950] bg-[#151822]/95 px-1.5 py-1 shadow-xl backdrop-blur-md"
              >
                {SNACK_MENU.map((snack) => (
                  <button
                    key={snack.id}
                    type="button"
                    onClick={() => handleFeedSnack(snack)}
                    title={`Feed ${snack.label} (${snack.bonus})`}
                    aria-label={`Feed ${snack.label}`}
                    className="flex cursor-pointer flex-col items-center rounded-lg px-2 py-1 text-[10px] text-[#dce3f2] transition hover:bg-[#252a3b]"
                  >
                    <span className="text-sm leading-none">{snack.emoji}</span>
                    <span className="mt-0.5 font-mono text-[9px] text-[#9aa3ba]">
                      {snack.label}
                    </span>
                  </button>
                ))}
              </div>
            )}

            <div className="rounded-2xl border border-[#333950] bg-[#151822]/95 px-2 py-1.5 shadow-xl backdrop-blur-md">
              <div className="flex items-center justify-center gap-0.5">
                <button
                  type="button"
                  onClick={handleThrowToy}
                  className="cursor-pointer rounded-full p-1.5 text-[#4fd180] transition hover:bg-[#252a3b]"
                  title="Throw Toy & Play Fetch"
                  aria-label="Play Fetch"
                >
                  <Gamepad2 className="h-3.5 w-3.5" />
                </button>
                <button
                  type="button"
                  onClick={() => setFeedTrayOpen((v) => !v)}
                  className={`cursor-pointer rounded-full p-1.5 transition hover:bg-[#252a3b] ${
                    feedTrayOpen
                      ? "bg-[#f6c967]/20 text-[#f6c967]"
                      : "text-[#f6c967]"
                  }`}
                  title="Feed Pet Snack"
                  aria-label="Feed Pet"
                >
                  <Utensils className="h-3.5 w-3.5" />
                </button>
                <button
                  type="button"
                  onClick={handlePatPet}
                  className="cursor-pointer rounded-full p-1.5 text-[#f46b7d] transition hover:bg-[#252a3b]"
                  title="Pat Pet (+8 Mood)"
                  aria-label="Pat Pet"
                >
                  <Heart className="h-3.5 w-3.5" />
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setChatOpen((v) => !v);
                    closeMenu();
                  }}
                  className="cursor-pointer rounded-full p-1.5 text-[#7be495] transition hover:bg-[#252a3b]"
                  title="Quick Chat"
                  aria-label="Quick Chat"
                >
                  <MessageSquare className="h-3.5 w-3.5" />
                </button>
                <button
                  type="button"
                  onClick={handleToggleDnd}
                  className={`cursor-pointer rounded-full p-1.5 transition hover:bg-[#252a3b] ${
                    status.dndActive ? "text-[#f46b7d]" : "text-[#9aa3ba]"
                  }`}
                  title={
                    status.dndActive
                      ? "Disable Do Not Disturb"
                      : "Enable Do Not Disturb"
                  }
                  aria-label="Toggle Do Not Disturb"
                >
                  <Moon className="h-3.5 w-3.5" />
                </button>
                <button
                  type="button"
                  onClick={() => {
                    closeMenu();
                    api.openHubWindow();
                  }}
                  className="cursor-pointer rounded-full p-1.5 text-[#6ee2f5] transition hover:bg-[#252a3b]"
                  title="Open Control Hub"
                  aria-label="Open Control Hub"
                >
                  <Settings className="h-3.5 w-3.5" />
                </button>
              </div>

              {/* Compact Cozy Care Bars (visible ONLY while hovering/pinned) */}
              <div
                data-testid="pet-care-bars"
                className="mt-1 grid grid-cols-2 gap-2 border-t border-[#252a3b] pt-1 font-mono text-[9px] text-[#9aa3ba]"
              >
                <div className="flex items-center gap-1" title={`Fullness: ${careState.hunger}%`}>
                  <span>🐟</span>
                  <div className="h-1.5 flex-1 overflow-hidden rounded-full bg-[#0e1017]">
                    <div
                      className="h-full rounded-full bg-[#f6c967] transition-all"
                      style={{ width: `${careState.hunger}%` }}
                    />
                  </div>
                </div>
                <div className="flex items-center gap-1" title={`Mood: ${careState.happiness}%`}>
                  <span>💖</span>
                  <div className="h-1.5 flex-1 overflow-hidden rounded-full bg-[#0e1017]">
                    <div
                      className="h-full rounded-full bg-[#f46b7d] transition-all"
                      style={{ width: `${careState.happiness}%` }}
                    />
                  </div>
                </div>
              </div>
            </div>
          </div>
        )}

        {/* Interactive Pet Sprite */}
        <div
          ref={spriteHitboxRef}
          data-testid="pet-sprite-hitbox"
          onMouseDown={handleDragStart}
          onDoubleClick={() => {
            setChatOpen((v) => !v);
            closeMenu();
          }}
          onContextMenu={(e) => {
            e.preventDefault();
            clearMenuCloseTimer();
            setMenuPinned((prev) => {
              const next = !prev;
              menuPinnedRef.current = next;
              setMenuOpen(next);
              if (!next) setFeedTrayOpen(false);
              return next;
            });
          }}
          title="Drag & drop anywhere • Hover to Play Fetch & Feed • Double-click to chat • Right-click to pin menu"
          className="relative flex cursor-grab flex-col items-center active:cursor-grabbing"
        >
          {/* Non-interactive falling snack & floating mood burst particles */}
          {droppingSnack && (
            <span
              key={droppingSnack.id}
              className="animate-snack-drop pointer-events-none absolute -top-2 z-20 text-2xl drop-shadow"
            >
              {droppingSnack.emoji}
            </span>
          )}
          {floatingBurst && (
            <span
              key={floatingBurst.id}
              className="animate-float-heart pointer-events-none absolute -top-5 z-20 whitespace-nowrap rounded-full bg-[#151822]/90 px-2 py-0.5 font-mono text-[10px] font-semibold text-[#ffd6dd] shadow"
            >
              {floatingBurst.text}
            </span>
          )}

          <div
            className={`transition-transform duration-150 ${
              facingLeft && isWalking ? "-scale-x-100" : ""
            }`}
          >
            <SpriteCanvas
              petId={activePet.id}
              manifest={activePet.manifest}
              state={renderedState}
              scale={slot.scale}
            />
          </div>
          <span className="pointer-events-none absolute -bottom-1 whitespace-nowrap rounded-full bg-[#0e1017]/90 px-2 py-0.5 font-mono text-[10px] text-[#9aa3ba] opacity-0 transition group-hover:opacity-100">
            {slot.boundSource !== "all" ? `${slot.boundSource} · ` : ""}
            {status.dndActive ? "dnd · sleep" : renderedState}
          </span>
        </div>
      </div>
    </div>
  );
}
