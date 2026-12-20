import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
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
import { playGentleChime } from "../lib/sound";
import { api, isTauriRuntime, toyKindForPet } from "../lib/tauriApi";
import type {
  ActivePetSlot,
  AppConfig,
  ChatMessage,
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
  const [isEating, setIsEating] = useState(false);
  const [facingLeft, setFacingLeft] = useState(false);
  const [input, setInput] = useState("");
  const [chatHistory, setChatHistory] = useState<ChatMessage[]>([]);
  const [sending, setSending] = useState(false);

  // Expressive tactile animations & cozy FX
  const [careOverride, setCareOverride] = useState<PetCareState | null>(null);
  const [isDragging, setIsDragging] = useState(false);
  const [dragTiltDeg, setDragTiltDeg] = useState(0);
  const [liftedHigh, setLiftedHigh] = useState(false);
  const [motionAnim, setMotionAnim] = useState<"squish" | "land" | null>(null);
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
  const clickPatTimer = useRef<number | null>(null);
  const eatFinishTimer = useRef<number | null>(null);
  const motionAnimTimer = useRef<number | null>(null);
  const menuPinnedRef = useRef(false);

  // Interactive DOM refs measured for pixel-accurate click-through hit-testing
  const rootRef = useRef<HTMLDivElement | null>(null);
  const spriteHitboxRef = useRef<HTMLDivElement | null>(null);
  const quickMenuRef = useRef<HTMLDivElement | null>(null);
  const bubbleRef = useRef<HTMLDivElement | null>(null);
  const quickChatRef = useRef<HTMLDivElement | null>(null);

  // Drag tracking refs (kept out of React render cycle for 0-jank motion)
  const draggingRef = useRef(false);
  const lastDoubleClickAtRef = useRef(0);

  useEffect(() => {
    menuPinnedRef.current = menuPinned;
  }, [menuPinned]);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    const win = getCurrentWindow();
    if (chatOpen) {
      win
        .setFocusable(true)
        .then(() => win.setFocus())
        .catch(() => {});
    } else {
      win.setFocusable(false).catch(() => {});
    }
  }, [chatOpen]);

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

  const clearMenuCloseTimer = useCallback(() => {
    if (menuCloseTimer.current) {
      window.clearTimeout(menuCloseTimer.current);
      menuCloseTimer.current = null;
    }
  }, []);

  const closeMenu = useCallback(() => {
    clearMenuCloseTimer();
    menuPinnedRef.current = false;
    setMenuPinned(false);
    setMenuOpen(false);
    setFeedTrayOpen(false);
  }, [clearMenuCloseTimer]);

  const handleHoverEnter = () => {
    if (draggingRef.current) return;
    clearMenuCloseTimer();
    setIsHovered(true);
    if (!chatOpen) {
      setMenuOpen(true);
    }
  };

  const handleHoverLeave = useCallback(() => {
    setIsHovered(false);
    if (menuPinnedRef.current) return;
    clearMenuCloseTimer();
    menuCloseTimer.current = window.setTimeout(() => {
      if (!menuPinnedRef.current) {
        setMenuOpen(false);
        setFeedTrayOpen(false);
      }
    }, 550);
  }, [clearMenuCloseTimer]);

  const triggerMotionAnim = useCallback((kind: "squish" | "land") => {
    setMotionAnim(kind);
    if (motionAnimTimer.current) window.clearTimeout(motionAnimTimer.current);
    motionAnimTimer.current = window.setTimeout(
      () => {
        setMotionAnim(null);
        motionAnimTimer.current = null;
      },
      kind === "squish" ? 430 : 370,
    );
  }, []);

  const triggerPatAction = useCallback(async () => {
    triggerMotionAnim("squish");
    showFloatingBurst("💖 +8 Mood");
    try {
      const updated = await api.patPet(instanceId);
      setCareOverride(updated);
      if (!isTauriRuntime()) {
        setStatus((prev) => ({
          ...prev,
          state: "celebrate",
          bubbleText: "Purr... keep shipping, you got this!",
        }));
      }
      setBubbleVisible(true);
    } catch {
      // Keep optimistic visual pat feedback even if persistence had a hiccup
    }
  }, [instanceId, showFloatingBurst, triggerMotionAnim]);

  // Forward UI hover/menu/chat pause flag to Rust's native 60Hz loop (never pauses airborne gravity!)
  useEffect(() => {
    const paused = isHovered || menuOpen || menuPinned || chatOpen || isEating;
    api.setPetMotionPaused(instanceId, paused).catch(() => {});
  }, [instanceId, isHovered, menuOpen, menuPinned, chatOpen, isEating]);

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
    ])
      .then(([cfg, petList, rt]) => {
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
      })
      .catch(() => {});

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
          api
            .getConfig()
            .then((c) => {
              if (c.sanity.soundEnabled) {
                playGentleChime(next.chimeKind, c.sanity.soundVolume);
              }
            })
            .catch(() => {});
        }
      })
      .then((fn) => (unlistenStatus = fn))
      .catch(() => {});

    api
      .onConfigUpdated((cfg) => {
        setConfig(cfg);
        if (cfg.petCare?.[instanceId]) {
          setCareOverride(cfg.petCare[instanceId]);
        }
      })
      .then((fn) => (unlistenCfg = fn))
      .catch(() => {});

    api
      .onPetsUpdated(() => {
        api.listPets().then(setPets).catch(() => {});
      })
      .then((fn) => (unlistenPets = fn))
      .catch(() => {});

    api
      .onSummonQuickChat(() => {
        if (instanceId === "primary") {
          setChatOpen(true);
          closeMenu();
        }
      })
      .then((fn) => (unlistenSummon = fn))
      .catch(() => {});

    api
      .onOverlayPointerLeft((leftInstanceId) => {
        if (leftInstanceId === instanceId) {
          handleHoverLeave();
        }
      })
      .then((fn) => (unlistenPointerLeft = fn))
      .catch(() => {});

    api
      .onToyState((ev) => {
        if (ev.ownerInstanceId !== instanceId || !ev.active) {
          setIsChasing(false);
          setIsEating(false);
          return;
        }
        if (ev.phase === "eating") {
          setIsChasing(false);
          setIsEating(true);
        } else if (ev.phase === "ready" || ev.phase === "grabbed") {
          setIsChasing(false);
          setIsEating(false);
        }
      })
      .then((fn) => (unlistenToy = fn))
      .catch(() => {});

    return () => {
      if (dismissTimer.current) window.clearTimeout(dismissTimer.current);
      if (fxTimer.current) window.clearTimeout(fxTimer.current);
      if (snackTimer.current) window.clearTimeout(snackTimer.current);
      if (clickPatTimer.current) window.clearTimeout(clickPatTimer.current);
      if (eatFinishTimer.current) window.clearTimeout(eatFinishTimer.current);
      if (motionAnimTimer.current) window.clearTimeout(motionAnimTimer.current);
      clearMenuCloseTimer();
      unlistenStatus?.();
      unlistenCfg?.();
      unlistenPets?.();
      unlistenSummon?.();
      unlistenPointerLeft?.();
      unlistenToy?.();
    };
  }, [clearMenuCloseTimer, closeMenu, handleHoverLeave, instanceId]);

  // Listen to native Rust 60Hz drag, gravity landing, roaming, and atomic fetch/eat motion states
  useEffect(() => {
    if (!isTauriRuntime()) return;
    let active = true;
    let unlistenDragEnd: (() => void) | undefined;
    let unlistenDragMotion: (() => void) | undefined;
    let unlistenMotionState: (() => void) | undefined;

    api
      .onPetMotionState((ev) => {
        if (ev.instanceId !== instanceId || !active) return;
        setIsWalking((prev) => (prev === ev.walking ? prev : ev.walking));
        setFacingLeft((prev) => (prev === ev.facingLeft ? prev : ev.facingLeft));
        setIsChasing((prev) => (prev === ev.chasing ? prev : ev.chasing));
        setIsEating((prev) => (prev === ev.eating ? prev : ev.eating));
        if (ev.landed) {
          triggerMotionAnim("land");
        } else if (ev.squish) {
          triggerMotionAnim("squish");
        }
        if (ev.burstText) {
          showFloatingBurst(ev.burstText);
        }
      })
      .then((fn) => {
        if (active) unlistenMotionState = fn;
        else fn();
      })
      .catch(() => {});

    api
      .onOverlayDragMotion((ev) => {
        if (ev.instanceId !== instanceId || !active) return;
        if (ev.dragging) {
          closeMenu();
          setIsDragging(true);
          setDragTiltDeg(ev.tiltDeg);
          setLiftedHigh(ev.liftedHigh);
        } else {
          setIsDragging(false);
          setDragTiltDeg(0);
          setLiftedHigh(false);
        }
      })
      .then((fn) => {
        if (active) unlistenDragMotion = fn;
        else fn();
      })
      .catch(() => {});

    api
      .onOverlayDragEnded((ev) => {
        if (ev.instanceId !== instanceId || !active) return;
        setIsDragging(false);
        setDragTiltDeg(0);
        setLiftedHigh(false);
        draggingRef.current = false;
        syncHitRects(false);

        // Single-click (without drag or recent double-click) = instant tactile pet squish & hearts!
        // Delayed 210ms so double-clicking for Quick Chat cleanly cancels the pat.
        if (!ev.moved && Date.now() - lastDoubleClickAtRef.current >= 450) {
          if (clickPatTimer.current) window.clearTimeout(clickPatTimer.current);
          clickPatTimer.current = window.setTimeout(() => {
            clickPatTimer.current = null;
            if (Date.now() - lastDoubleClickAtRef.current < 450) return;
            triggerPatAction();
          }, 210);
        }
      })
      .then((fn) => {
        if (active) unlistenDragEnd = fn;
        else fn();
      })
      .catch(() => {});

    const handleReleaseDrag = () => {
      if (draggingRef.current) {
        api.endOverlayDrag(instanceId).catch(() => {
          draggingRef.current = false;
          setIsDragging(false);
        });
      }
    };
    window.addEventListener("mouseup", handleReleaseDrag);

    return () => {
      active = false;
      window.removeEventListener("mouseup", handleReleaseDrag);
      unlistenDragEnd?.();
      unlistenDragMotion?.();
      unlistenMotionState?.();
    };
  }, [
    closeMenu,
    instanceId,
    showFloatingBurst,
    syncHitRects,
    triggerMotionAnim,
    triggerPatAction,
  ]);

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

  // Re-report live sprite hit rect whenever the pet sprite mounts or scale changes so Rust bounds/mouth match
  useEffect(() => {
    if (!activePet || !slot) return;
    const rafId = window.requestAnimationFrame(() => {
      syncHitRects();
    });
    return () => window.cancelAnimationFrame(rafId);
  }, [activePet?.id, slot?.scale, syncHitRects]);

  // Synchronously report live interactive DOM rects to Rust so hover menu/snack tray never flickers
  useLayoutEffect(() => {
    if (!activePet || !config || !slot) return;
    syncHitRects();
    const rafId = window.requestAnimationFrame(() => syncHitRects());
    let observer: ResizeObserver | undefined;
    if (typeof ResizeObserver !== "undefined") {
      observer = new ResizeObserver(() => syncHitRects());
      const targets = [
        spriteHitboxRef.current,
        quickMenuRef.current,
        bubbleRef.current,
        quickChatRef.current,
      ];
      for (const el of targets) {
        if (el) observer.observe(el);
      }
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
    if (e.button !== 0) return;
    if (!isTauriRuntime()) {
      // Browser preview: single-click still triggers cute squish + pat!
      if (clickPatTimer.current) window.clearTimeout(clickPatTimer.current);
      clickPatTimer.current = window.setTimeout(() => {
        clickPatTimer.current = null;
        if (Date.now() - lastDoubleClickAtRef.current < 450) return;
        triggerPatAction();
      }, 210);
      return;
    }
    e.preventDefault();
    draggingRef.current = true;
    setIsWalking(false);
    api.beginOverlayDrag(instanceId).catch(() => {
      draggingRef.current = false;
      setIsDragging(false);
    });
  };

  const handleToggleDnd = async () => {
    if (!config) return;
    const next: AppConfig = {
      ...config,
      sanity: { ...config.sanity, dndManual: !config.sanity.dndManual },
    };
    try {
      const saved = await api.saveConfig(next);
      setConfig(saved);
    } catch {
      showFloatingBurst("Couldn't save DND");
    } finally {
      closeMenu();
    }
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
    } catch (err) {
      const msg = `Oops, couldn't reach AI: ${String(err)}`;
      setStatus((prev) => ({
        ...prev,
        state: "error",
        bubbleText: msg,
      }));
      setBubbleVisible(true);
    } finally {
      setSending(false);
    }
  };

  const handlePatPet = async () => {
    closeMenu();
    await triggerPatAction();
  };

  const handleFeedSnack = async (snack: (typeof SNACK_MENU)[number]) => {
    closeMenu();

    // In desktop app: drop physical pixel-art food onto the taskbar so pet runs over & munches it!
    if (isTauriRuntime()) {
      try {
        await api.dropPetFood(instanceId, snack.id);
        showFloatingBurst(`${snack.emoji} Snack dropped!`);
        return;
      } catch {
        // Fall back gracefully to direct feed if desktop window query failed
      }
    }

    setDroppingSnack({ id: Date.now(), emoji: snack.emoji });
    if (snackTimer.current) window.clearTimeout(snackTimer.current);
    snackTimer.current = window.setTimeout(() => {
      setDroppingSnack(null);
    }, 900);

    try {
      const updated = await api.feedPet(instanceId, snack.id);
      setCareOverride(updated);
      triggerMotionAnim("squish");
      showFloatingBurst(`${snack.emoji} ${snack.bonus} 💖`);
      if (!isTauriRuntime()) {
        setStatus((prev) => ({
          ...prev,
          state: "celebrate",
          bubbleText: `Nom nom! Loved that ${snack.label}!`,
        }));
      }
      setBubbleVisible(true);
    } catch {
      showFloatingBurst("Snack dropped!");
    }
  };

  const handleThrowToy = async () => {
    if (!activePet) return;
    closeMenu();
    const toyKind = toyKindForPet(activePet.id);
    if (!isTauriRuntime()) {
      await api.throwDesktopToy(instanceId, toyKind);
      const updated = await api.completeToyFetch(instanceId);
      setCareOverride(updated);
      triggerMotionAnim("squish");
      showFloatingBurst("🎾 Fetch! +18 Mood 💖");
      setStatus((prev) => ({
        ...prev,
        state: "celebrate",
        bubbleText: "Caught it! Grab & fling it again!",
      }));
      setBubbleVisible(true);
      return;
    }
    try {
      await api.throwDesktopToy(instanceId, toyKind);
      showFloatingBurst("🎾 Go fetch!");
    } catch {
      showFloatingBurst("Let's play again!");
    }
  };

  if (!activePet || !config || !slot) {
    return null;
  }

  const renderedState: PetState = status.dndActive
    ? "sleep"
    : isEating
      ? "celebrate"
      : isWalking &&
          (isChasing || status.state === "idle" || status.state === "coding")
        ? "walk"
        : status.state;

  const spriteAnimClass = isEating
    ? "animate-pet-munch"
    : motionAnim === "squish"
      ? "animate-pet-squish"
      : motionAnim === "land"
        ? "animate-pet-land"
        : "";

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
          className="mb-2 w-full max-w-[290px] rounded-2xl border border-[#333950] bg-[#151822]/95 p-3 text-[#e6ebf5] shadow-2xl"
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
              onKeyDown={(e) => {
                if (e.key === "Escape") {
                  e.preventDefault();
                  setChatOpen(false);
                }
              }}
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
        !isDragging &&
        bubbleVisible &&
        status.bubbleText && (
          <div
            ref={bubbleRef}
            data-testid="pet-speech-bubble"
            onClick={() => setBubbleVisible(false)}
            title="Click to dismiss"
            className="mb-2 max-w-[270px] cursor-pointer rounded-2xl rounded-bl-sm border border-[#333950] bg-[#151822]/95 px-3 py-2 text-xs leading-relaxed text-[#e6ebf5] shadow-xl transition hover:border-[#7be495]/60"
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
        {(menuOpen || menuPinned) && !chatOpen && !isDragging && (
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
                className="mb-1.5 flex items-center gap-1 rounded-xl border border-[#333950] bg-[#151822]/95 px-1.5 py-1 shadow-xl"
              >
                {SNACK_MENU.map((snack) => (
                  <button
                    key={snack.id}
                    type="button"
                    onClick={() => handleFeedSnack(snack)}
                    title={`Drop ${snack.label} (${snack.bonus})`}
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

            <div className="rounded-2xl border border-[#333950] bg-[#151822]/95 px-2 py-1.5 shadow-xl">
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
                  title="Drop Pet Snack"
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
                    api.openHubWindow().catch(() => {});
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
                <div
                  className="flex items-center gap-1"
                  title={`Fullness: ${careState.hunger}%`}
                >
                  <span>🐟</span>
                  <div className="h-1.5 flex-1 overflow-hidden rounded-full bg-[#0e1017]">
                    <div
                      className="h-full rounded-full bg-[#f6c967] transition-all"
                      style={{ width: `${careState.hunger}%` }}
                    />
                  </div>
                </div>
                <div
                  className="flex items-center gap-1"
                  title={`Mood: ${careState.happiness}%`}
                >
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
            lastDoubleClickAtRef.current = Date.now();
            if (clickPatTimer.current) {
              window.clearTimeout(clickPatTimer.current);
              clickPatTimer.current = null;
            }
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
          title="Click to pet 💖 • Drag & toss anywhere • Hover to Play Fetch & Feed • Double-click to chat"
          className="relative flex cursor-grab flex-col items-center active:cursor-grabbing"
        >
          {/* Floating Wheee badge when lifted high */}
          {isDragging && liftedHigh && (
            <span className="pointer-events-none absolute -top-5 z-20 whitespace-nowrap rounded-full border border-[#6ee2f5]/50 bg-[#151822]/95 px-2 py-0.5 font-mono text-[10px] font-semibold text-[#6ee2f5] shadow">
              Wheee! ✨
            </span>
          )}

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

          {/* Smooth carry tilt + elastic squish/land/munch wrapper */}
          <div
            style={{
              transform: isDragging
                ? `rotate(${dragTiltDeg.toFixed(1)}deg) scale(1.04)`
                : undefined,
              transition: isDragging
                ? "transform 60ms linear"
                : "transform 160ms ease-out",
            }}
          >
            <div className={spriteAnimClass}>
              <div
                className={`transition-transform duration-150 ${
                  facingLeft && (isWalking || isEating) ? "-scale-x-100" : ""
                }`}
              >
                <SpriteCanvas
                  petId={activePet.id}
                  manifest={activePet.manifest}
                  state={renderedState}
                  scale={slot.scale}
                />
              </div>
            </div>
          </div>

          <span className="pointer-events-none absolute -bottom-1 whitespace-nowrap rounded-full bg-[#0e1017]/90 px-2 py-0.5 font-mono text-[10px] text-[#9aa3ba] opacity-0 transition group-hover:opacity-100">
            {slot.boundSource !== "all" ? `${slot.boundSource} · ` : ""}
            {status.dndActive
              ? "dnd · sleep"
              : isDragging
                ? "wheee!"
                : isEating
                  ? "munching"
                  : renderedState}
          </span>
        </div>
      </div>
    </div>
  );
}
