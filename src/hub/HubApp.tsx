import { useEffect, useState } from "react";
import {
  Bot,
  Eye,
  EyeOff,
  HeartPulse,
  Layers,
  Moon,
  Palette,
  Webhook,
} from "lucide-react";
import { api } from "../lib/tauriApi";
import { SpriteCanvas } from "../overlay/SpriteCanvas";
import type { AppConfig, PetRuntimeStatus, PetSummary } from "../types";
import { AiTab } from "./AiTab";
import { BindingsTab } from "./BindingsTab";
import { HooksTab } from "./HooksTab";
import { OnboardingWizard } from "./OnboardingWizard";
import { PetStudioTab } from "./PetStudioTab";
import { SanityTab } from "./SanityTab";

type HubTab = "bindings" | "hooks" | "studio" | "ai" | "sanity";

const NAV_ITEMS: { id: HubTab; label: string; icon: React.ReactNode }[] = [
  { id: "hooks", label: "AI Agents & Hooks", icon: <Webhook className="h-4 w-4" /> },
  { id: "bindings", label: "App Bindings", icon: <Layers className="h-4 w-4" /> },
  { id: "studio", label: "Pet Studio", icon: <Palette className="h-4 w-4" /> },
  { id: "ai", label: "AI Pet (BYOK)", icon: <Bot className="h-4 w-4" /> },
  { id: "sanity", label: "Sanity & Flow", icon: <HeartPulse className="h-4 w-4" /> },
];

export function HubApp() {
  const [tab, setTab] = useState<HubTab>("hooks");
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [pets, setPets] = useState<PetSummary[]>([]);
  const [status, setStatus] = useState<PetRuntimeStatus>({
    state: "idle",
    bubbleText: null,
    playChime: false,
    chimeKind: null,
    activeApp: null,
    dndActive: false,
    codingStreakSecs: 0,
  });

  const refreshPets = async () => {
    setPets(await api.listPets());
  };

  useEffect(() => {
    document.body.classList.add("hub-mode");
    document.body.classList.remove("overlay-mode");

    let unlistenStatus: (() => void) | undefined;
    let unlistenCfg: (() => void) | undefined;
    let unlistenPets: (() => void) | undefined;

    Promise.all([
      api.getConfig(),
      api.listPets(),
      api.getRuntimeStatus(),
    ]).then(([cfg, petList, rt]) => {
      setConfig(cfg);
      setPets(petList);
      setStatus(rt);
    });

    api.onStatusChanged(setStatus).then((fn) => (unlistenStatus = fn));
    api.onConfigUpdated(setConfig).then((fn) => (unlistenCfg = fn));
    api.onPetsUpdated(() => refreshPets()).then((fn) => (unlistenPets = fn));

    return () => {
      unlistenStatus?.();
      unlistenCfg?.();
      unlistenPets?.();
    };
  }, []);

  const handleSaveConfig = async (next: AppConfig) => {
    const saved = await api.saveConfig(next);
    setConfig(saved);
  };

  if (!config) {
    return (
      <div className="flex h-full items-center justify-center bg-[#0e1017] font-mono text-xs text-[#848ea6]">
        Booting VibePet Control Hub...
      </div>
    );
  }

  const activePet =
    pets.find((p) => p.id === config.activePetId) ?? pets[0] ?? null;

  return (
    <div className="flex h-full w-full bg-[#0e1017] text-[#e6ebf5]">
      {!config.onboardingCompleted && pets.length > 0 && (
        <OnboardingWizard
          config={config}
          pets={pets}
          onFinish={handleSaveConfig}
        />
      )}

      {/* Sidebar */}
      <aside className="flex w-60 shrink-0 flex-col justify-between border-r border-[#202433] bg-[#12151f] p-4">
        <div>
          {/* Brand + Live Pet Card */}
          <div className="mb-5 rounded-2xl border border-[#252a3b] bg-[#151822] p-3.5">
            <div className="flex items-center gap-3">
              <div className="flex h-12 w-12 items-center justify-center rounded-xl bg-[#0e1017]">
                {activePet && (
                  <SpriteCanvas
                    petId={activePet.id}
                    manifest={activePet.manifest}
                    state={status.dndActive ? "sleep" : status.state}
                    scale={0.7}
                  />
                )}
              </div>
              <div className="min-w-0">
                <div className="truncate text-sm font-bold tracking-tight text-white">
                  VibePet
                </div>
                <div className="flex items-center gap-1.5 font-mono text-[11px] text-[#7be495]">
                  <span className="h-1.5 w-1.5 rounded-full bg-[#4fd180]" />
                  {status.dndActive ? "dnd · quiet" : status.state}
                </div>
              </div>
            </div>
            <div className="mt-2.5 flex items-center justify-between gap-1 rounded-lg bg-[#0e1017] px-2 py-1 font-mono text-[10px] text-[#848ea6]">
              <span className="truncate">
                {status.activeApp ? `active: ${status.activeApp}` : "ready"}
              </span>
              <span className="shrink-0 text-[#7be495]">
                {(config.activePets ?? []).filter((s) => s.enabled).length || 1} pet
                {((config.activePets ?? []).filter((s) => s.enabled).length || 1) > 1 ? "s" : ""}
              </span>
            </div>
          </div>

          {/* Navigation */}
          <nav className="space-y-1">
            {NAV_ITEMS.map((item) => (
              <button
                key={item.id}
                type="button"
                onClick={() => setTab(item.id)}
                className={`flex w-full items-center gap-2.5 rounded-xl px-3 py-2.5 text-left text-xs font-medium transition ${
                  tab === item.id
                    ? "bg-[#4fd180]/15 text-[#7be495]"
                    : "text-[#9aa3ba] hover:bg-[#1c202e] hover:text-white"
                }`}
              >
                {item.icon}
                {item.label}
              </button>
            ))}
          </nav>
        </div>

        {/* Bottom Quick Controls */}
        <div className="space-y-2 border-t border-[#202433] pt-3">
          <button
            type="button"
            onClick={() =>
              handleSaveConfig({
                ...config,
                overlayVisible: !config.overlayVisible,
              })
            }
            className="flex w-full items-center justify-between rounded-xl border border-[#252a3b] bg-[#151822] px-3 py-2 text-xs text-[#dce3f2] transition hover:border-[#333950]"
          >
            <span className="flex items-center gap-2">
              {config.overlayVisible ? (
                <Eye className="h-3.5 w-3.5 text-[#7be495]" />
              ) : (
                <EyeOff className="h-3.5 w-3.5 text-[#848ea6]" />
              )}
              Pet Overlay
            </span>
            <span className="font-mono text-[10px] text-[#848ea6]">
              {config.overlayVisible ? "ON" : "OFF"}
            </span>
          </button>

          <button
            type="button"
            onClick={() =>
              handleSaveConfig({
                ...config,
                sanity: { ...config.sanity, dndManual: !config.sanity.dndManual },
              })
            }
            className={`flex w-full items-center justify-between rounded-xl border px-3 py-2 text-xs transition ${
              config.sanity.dndManual
                ? "border-[#f46b7d]/50 bg-[#f46b7d]/10 text-[#f46b7d]"
                : "border-[#252a3b] bg-[#151822] text-[#dce3f2] hover:border-[#333950]"
            }`}
          >
            <span className="flex items-center gap-2">
              <Moon className="h-3.5 w-3.5" />
              Do Not Disturb
            </span>
            <span className="font-mono text-[10px]">
              {config.sanity.dndManual ? "ON" : "OFF"}
            </span>
          </button>

          <p className="px-1 text-center font-mono text-[10px] text-[#68718a]">
            Quick Chat: {config.hotkey}
          </p>
        </div>
      </aside>

      {/* Main Content */}
      <main className="flex-1 overflow-y-auto p-6">
        <div className="mx-auto max-w-4xl">
          <header className="mb-6">
            <h1 className="text-xl font-bold tracking-tight text-white">
              {NAV_ITEMS.find((i) => i.id === tab)?.label}
            </h1>
            <p className="mt-1 text-xs text-[#848ea6]">
              Open-source local-first desktop pet for vibecoder sanity · v0.3.0
            </p>
          </header>

          {tab === "bindings" && (
            <BindingsTab config={config} onSave={handleSaveConfig} />
          )}
          {tab === "hooks" && (
            <HooksTab config={config} onSave={handleSaveConfig} />
          )}
          {tab === "studio" && (
            <PetStudioTab
              config={config}
              pets={pets}
              onSaveConfig={handleSaveConfig}
              onRefreshPets={refreshPets}
            />
          )}
          {tab === "ai" && <AiTab config={config} onSave={handleSaveConfig} />}
          {tab === "sanity" && (
            <SanityTab
              config={config}
              status={status}
              onSave={handleSaveConfig}
            />
          )}
        </div>
      </main>
    </div>
  );
}
