import { useEffect, useMemo, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  MessageSquare,
  Moon,
  Send,
  Settings,
  Sparkles,
  X,
} from "lucide-react";
import { playGentleChime } from "../lib/sound";
import { api, isTauriRuntime } from "../lib/tauriApi";
import type {
  ActivePetSlot,
  AppConfig,
  ChatMessage,
  PetRuntimeStatus,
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
  const [input, setInput] = useState("");
  const [chatHistory, setChatHistory] = useState<ChatMessage[]>([]);
  const [sending, setSending] = useState(false);
  const dismissTimer = useRef<number | null>(null);
  const menuCloseTimer = useRef<number | null>(null);

  const clearMenuCloseTimer = () => {
    if (menuCloseTimer.current) {
      window.clearTimeout(menuCloseTimer.current);
      menuCloseTimer.current = null;
    }
  };

  const handleHoverEnter = () => {
    clearMenuCloseTimer();
    if (!chatOpen) {
      setMenuOpen(true);
    }
  };

  const handleHoverLeave = () => {
    if (menuPinned) return;
    clearMenuCloseTimer();
    menuCloseTimer.current = window.setTimeout(() => {
      setMenuOpen(false);
    }, 450);
  };

  const closeMenu = () => {
    clearMenuCloseTimer();
    setMenuPinned(false);
    setMenuOpen(false);
  };

  useEffect(() => {
    document.body.classList.add("overlay-mode");
    document.body.classList.remove("hub-mode");

    let unlistenStatus: (() => void) | undefined;
    let unlistenCfg: (() => void) | undefined;
    let unlistenPets: (() => void) | undefined;
    let unlistenSummon: (() => void) | undefined;

    Promise.all([
      api.getConfig(),
      api.listPets(),
      api.getInstanceStatus(instanceId),
    ]).then(([cfg, petList, rt]) => {
      setConfig(cfg);
      setPets(petList);
      setStatus(rt);
      if (rt.bubbleText) setBubbleVisible(true);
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

    return () => {
      if (dismissTimer.current) window.clearTimeout(dismissTimer.current);
      clearMenuCloseTimer();
      unlistenStatus?.();
      unlistenCfg?.();
      unlistenPets?.();
      unlistenSummon?.();
    };
  }, [instanceId]);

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

  const handleDragStart = (e: React.MouseEvent) => {
    if (e.button !== 0 || !isTauriRuntime()) return;
    getCurrentWindow().startDragging().catch(() => {});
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

  return (
    <div className="relative flex h-full w-full flex-col items-center justify-end p-3 select-none">
      {/* Speech Bubble or Inline Quick Chat */}
      {chatOpen ? (
        <div className="mb-2 w-full max-w-[290px] rounded-2xl border border-[#333950] bg-[#151822]/95 p-3 text-[#e6ebf5] shadow-2xl backdrop-blur-md">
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
              setMenuOpen(next);
              return next;
            });
          }}
          title="Drag to move • Double-click to chat • Hover or Right-click to pin quick menu"
          className="flex cursor-grab flex-col items-center active:cursor-grabbing"
        >
          <SpriteCanvas
            petId={activePet.id}
            manifest={activePet.manifest}
            state={status.dndActive ? "sleep" : status.state}
            scale={slot.scale}
          />
          <span className="mt-0.5 rounded-full bg-[#0e1017]/85 px-2 py-0.5 font-mono text-[10px] text-[#9aa3ba] opacity-0 transition group-hover:opacity-100">
            {slot.boundSource !== "all" ? `${slot.boundSource} · ` : ""}
            {status.dndActive ? "dnd · sleep" : status.state}
          </span>
        </div>
      </div>
    </div>
  );
}

