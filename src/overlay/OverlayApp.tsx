import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  currentMonitor,
  getCurrentWindow,
  PhysicalPosition,
} from "@tauri-apps/api/window";
import {
  MessageSquare,
  Moon,
  Send,
  Settings,
  Sparkles,
  X,
} from "lucide-react";
import {
  createInitialPhysicsBody,
  stepPetPhysics,
  type DesktopBounds,
  type PetPhysicsBody,
} from "../lib/petPhysics";
import { playGentleChime } from "../lib/sound";
import { api, isTauriRuntime } from "../lib/tauriApi";
import type {
  ActivePetSlot,
  AppConfig,
  ChatMessage,
  OverlayHitRect,
  PetRuntimeStatus,
  PetState,
  PetSummary,
} from "../types";
import { SpriteCanvas } from "./SpriteCanvas";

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
  const [isHovered, setIsHovered] = useState(false);
  const [isWalking, setIsWalking] = useState(false);
  const [facingLeft, setFacingLeft] = useState(false);
  const [input, setInput] = useState("");
  const [chatHistory, setChatHistory] = useState<ChatMessage[]>([]);
  const [sending, setSending] = useState(false);

  const dismissTimer = useRef<number | null>(null);
  const menuCloseTimer = useRef<number | null>(null);
  const menuPinnedRef = useRef(false);

  // Interactive DOM refs measured for pixel-accurate click-through hit-testing
  const rootRef = useRef<HTMLDivElement | null>(null);
  const spriteHitboxRef = useRef<HTMLDivElement | null>(null);
  const quickMenuRef = useRef<HTMLDivElement | null>(null);
  const bubbleRef = useRef<HTMLDivElement | null>(null);
  const quickChatRef = useRef<HTMLDivElement | null>(null);

  // Physics loop refs (kept out of React render cycle for 0-jank 30Hz motion)
  const draggingRef = useRef(false);
  const dragMovedAtRef = useRef(0);
  const lastProgrammaticPosRef = useRef<{ x: number; y: number } | null>(null);
  const bodyRef = useRef<PetPhysicsBody | null>(null);
  const boundsRef = useRef<DesktopBounds | null>(null);
  const physicsCfgRef = useRef({
    gravityEnabled: true,
    roamingEnabled: true,
    paused: false,
  });

  useEffect(() => {
    menuPinnedRef.current = menuPinned;
  }, [menuPinned]);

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
      }
    }, 450);
  };

  const closeMenu = () => {
    clearMenuCloseTimer();
    menuPinnedRef.current = false;
    setMenuPinned(false);
    setMenuOpen(false);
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

    api.onStatusChanged((next) => {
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
    }).then((fn) => (unlistenStatus = fn));

    api.onConfigUpdated((cfg) => setConfig(cfg)).then((fn) => (unlistenCfg = fn));
    api.onPetsUpdated(() => {
      api.listPets().then(setPets);
    }).then((fn) => (unlistenPets = fn));

    api.onSummonQuickChat(() => {
      if (instanceId === "primary") {
        setChatOpen(true);
        closeMenu();
      }
    }).then((fn) => (unlistenSummon = fn));

    api.onOverlayPointerLeft((leftInstanceId) => {
      if (leftInstanceId === instanceId) {
        handleHoverLeave();
      }
    }).then((fn) => (unlistenPointerLeft = fn));

    return () => {
      if (dismissTimer.current) window.clearTimeout(dismissTimer.current);
      clearMenuCloseTimer();
      unlistenStatus?.();
      unlistenCfg?.();
      unlistenPets?.();
      unlistenSummon?.();
      unlistenPointerLeft?.();
    };
  }, [instanceId]);

  // Desktop Gravity & Autonomous Taskbar Roaming Loop (Tauri desktop runtime only)
  useEffect(() => {
    if (!isTauriRuntime()) return;
    const win = getCurrentWindow();
    let active = true;
    let unlistenMoved: (() => void) | undefined;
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
        // Window has pb-2 (8px logical) beneath feet; slight offset seats feet flush on taskbar
        const feetOffset = Math.round(10 * dpr);
        const horizontalMargin = Math.round(16 * dpr);
        boundsRef.current = {
          minX: wa.position.x - horizontalMargin,
          maxX: wa.position.x + wa.size.width - size.width + horizontalMargin,
          minY: wa.position.y,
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

    win
      .onMoved(({ payload }) => {
        const lastProg = lastProgrammaticPosRef.current;
        const wasProgrammatic =
          lastProg !== null &&
          Math.abs(payload.x - lastProg.x) <= 2 &&
          Math.abs(payload.y - lastProg.y) <= 2;

        if (!wasProgrammatic) {
          dragMovedAtRef.current = performance.now();
          if (bodyRef.current) {
            bodyRef.current = {
              ...bodyRef.current,
              x: payload.x,
              y: payload.y,
              vx: 0,
              vy: 0,
              grounded: false,
            };
          }
        }
      })
      .then((fn) => {
        if (active) unlistenMoved = fn;
        else fn();
      });

    const intervalId = window.setInterval(async () => {
      if (!active || tickInFlight) return;
      const now = performance.now();
      const dt = Math.min((now - lastTickMs) / 1000, 0.08);
      lastTickMs = now;

      // Refresh monitor bounds periodically in case user moves pet across monitors or docks taskbar
      monitorRefreshCounter += 1;
      if (monitorRefreshCounter >= 90) {
        monitorRefreshCounter = 0;
        await refreshMonitorBounds();
      }

      if (!bodyRef.current || !boundsRef.current) return;

      // Release drag lock once OS drag settles
      if (draggingRef.current) {
        if (now - dragMovedAtRef.current > 180) {
          try {
            const actual = await win.outerPosition();
            if (!active) return;
            await refreshMonitorBounds();
            if (bodyRef.current) {
              bodyRef.current = {
                ...bodyRef.current,
                x: actual.x,
                y: actual.y,
                vx: 0,
                vy: 0,
                grounded: false,
                mode: "rest",
                modeTimerSecs: 2.2,
              };
            }
          } catch {
            // Ignore transient read error
          }
          draggingRef.current = false;
          syncHitRects(false);
        } else {
          return;
        }
      }

      const step = stepPetPhysics(
        bodyRef.current,
        boundsRef.current,
        physicsCfgRef.current,
        dt,
      );
      bodyRef.current = step.body;

      setIsWalking((prev) => (prev === step.walking ? prev : step.walking));
      setFacingLeft((prev) =>
        prev === step.body.facingLeft ? prev : step.body.facingLeft,
      );

      if (step.moved) {
        tickInFlight = true;
        const targetX = Math.round(step.body.x);
        const targetY = Math.round(step.body.y);
        lastProgrammaticPosRef.current = { x: targetX, y: targetY };
        try {
          await win.setPosition(new PhysicalPosition(targetX, targetY));
        } catch {
          // Ignore if window hidden or closing
        } finally {
          tickInFlight = false;
        }
      }
    }, 33);

    const handleWindowMouseUp = () => {
      if (draggingRef.current) {
        draggingRef.current = false;
        syncHitRects(false);
      }
    };
    window.addEventListener("mouseup", handleWindowMouseUp);

    return () => {
      active = false;
      window.clearInterval(intervalId);
      window.removeEventListener("mouseup", handleWindowMouseUp);
      unlistenMoved?.();
    };
  }, [syncHitRects]);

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
    chatOpen,
    bubbleVisible,
    status.bubbleText,
  ]);

  const handleDragStart = (e: React.MouseEvent) => {
    if (e.button !== 0 || !isTauriRuntime()) return;
    draggingRef.current = true;
    dragMovedAtRef.current = performance.now();
    setIsWalking(false);
    syncHitRects(true);
    getCurrentWindow()
      .startDragging()
      .catch(() => {
        draggingRef.current = false;
        syncHitRects(false);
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

  const handlePatPet = () => {
    api.triggerManualState(
      "celebrate",
      "Purr... keep shipping, you got this!",
      instanceId,
    );
    setBubbleVisible(true);
    closeMenu();
  };

  if (!activePet || !config || !slot) {
    return null;
  }

  const renderedState: PetState = status.dndActive
    ? "sleep"
    : isWalking && (status.state === "idle" || status.state === "coding")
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

      {/* Unified Hover Wrapper (Menu + Zero-Gap Bridge + Pet Sprite) */}
      <div
        data-testid="pet-hover-zone"
        onMouseEnter={handleHoverEnter}
        onMouseLeave={handleHoverLeave}
        className="group relative flex flex-col items-center"
      >
        {/* Quick Action Strip with zero-gap pb-2 hover bridge */}
        {(menuOpen || menuPinned) && !chatOpen && (
          <div
            ref={quickMenuRef}
            data-testid="pet-quick-menu"
            onMouseEnter={handleHoverEnter}
            onMouseDown={(e) => e.stopPropagation()}
            className="pb-2"
          >
            <div className="flex items-center gap-1 rounded-full border border-[#333950] bg-[#151822]/95 px-2 py-1 shadow-xl backdrop-blur-md">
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
                onClick={handlePatPet}
                className="cursor-pointer rounded-full p-1.5 text-[#f6c967] transition hover:bg-[#252a3b]"
                title="Pat Pet"
                aria-label="Pat Pet"
              >
                <Sparkles className="h-3.5 w-3.5" />
              </button>
              <button
                type="button"
                onClick={handleToggleDnd}
                className={`cursor-pointer rounded-full p-1.5 transition hover:bg-[#252a3b] ${
                  status.dndActive ? "text-[#f46b7d]" : "text-[#9aa3ba]"
                }`}
                title={status.dndActive ? "Disable Do Not Disturb" : "Enable Do Not Disturb"}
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
              return next;
            });
          }}
          title="Drag & drop (with gravity!) • Double-click to chat • Hover or Right-click to pin menu"
          className="relative flex cursor-grab flex-col items-center active:cursor-grabbing"
        >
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
