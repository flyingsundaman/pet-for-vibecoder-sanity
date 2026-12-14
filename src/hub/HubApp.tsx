import { useCallback, useEffect, useState } from "react";
import {
  ArrowDownToLine,
  Bot,
  CheckCircle2,
  Eye,
  EyeOff,
  HeartPulse,
  Layers,
  Moon,
  Palette,
  RefreshCw,
  ShieldCheck,
  Webhook,
  X,
} from "lucide-react";
import { api } from "../lib/tauriApi";
import { SpriteCanvas } from "../overlay/SpriteCanvas";
import type {
  AppConfig,
  PetRuntimeStatus,
  PetSummary,
  UpdateInfo,
  UpdateProgressEvent,
} from "../types";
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
  const [appVersion, setAppVersion] = useState("0.5.4");
  const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(null);
  const [updateBannerDismissed, setUpdateBannerDismissed] = useState(false);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [installingUpdate, setInstallingUpdate] = useState(false);
  const [updateMessage, setUpdateMessage] = useState<string | null>(null);
  const [updateProgress, setUpdateProgress] = useState<UpdateProgressEvent | null>(null);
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
    try {
      setPets(await api.listPets());
    } catch {
      // Keep existing pet list on transient read error
    }
  };

  const handleCheckUpdates = useCallback(async (manual = true) => {
    setCheckingUpdate(true);
    if (manual) setUpdateMessage(null);
    try {
      const info = await api.checkForUpdates();
      setUpdateInfo(info);
      setAppVersion(info.currentVersion);
      if (info.updateAvailable) {
        setUpdateBannerDismissed(false);
        setUpdateMessage(null);
      } else if (manual) {
        setUpdateMessage(`Up to date (v${info.currentVersion})`);
      }
    } catch (err) {
      if (manual) {
        setUpdateMessage(`Update check failed: ${String(err)}`);
      }
    } finally {
      setCheckingUpdate(false);
    }
  }, []);

  const handleInstallUpdate = async () => {
    setInstallingUpdate(true);
    setUpdateMessage(null);
    try {
      const msg = await api.installAppUpdate();
      setUpdateMessage(msg);
    } catch (err) {
      setUpdateMessage(`Update failed: ${String(err)}`);
      setInstallingUpdate(false);
    }
  };

  useEffect(() => {
    document.body.classList.add("hub-mode");
    document.body.classList.remove("overlay-mode");

    let unlistenStatus: (() => void) | undefined;
    let unlistenCfg: (() => void) | undefined;
    let unlistenPets: (() => void) | undefined;
    let unlistenUpdateAvail: (() => void) | undefined;
    let unlistenUpdateProg: (() => void) | undefined;
    let unlistenTriggerUpdate: (() => void) | undefined;

    Promise.all([
      api.getConfig(),
      api.listPets(),
      api.getRuntimeStatus(),
      api.getAppVersion(),
      api.getCachedUpdateInfo(),
    ])
      .then(([cfg, petList, rt, ver, cachedUpdate]) => {
        setConfig(cfg);
        setPets(petList);
        setStatus(rt);
        setAppVersion(ver);
        if (cachedUpdate?.updateAvailable) {
          setUpdateInfo(cachedUpdate);
          setUpdateBannerDismissed(false);
        }
      })
      .catch((err) => {
        setUpdateMessage(`Startup sync failed: ${String(err)}`);
      });

    api
      .onStatusChanged((next) => {
        if ((next.instanceId ?? "primary") === "primary") {
          setStatus(next);
        }
      })
      .then((fn) => (unlistenStatus = fn))
      .catch(() => {});
    api.onConfigUpdated(setConfig).then((fn) => (unlistenCfg = fn)).catch(() => {});
    api.onPetsUpdated(() => refreshPets()).then((fn) => (unlistenPets = fn)).catch(() => {});
    api
      .onUpdateAvailable((info) => {
        setUpdateInfo(info);
        setUpdateBannerDismissed(false);
      })
      .then((fn) => (unlistenUpdateAvail = fn))
      .catch(() => {});
    api
      .onUpdateProgress((ev) => setUpdateProgress(ev))
      .then((fn) => (unlistenUpdateProg = fn))
      .catch(() => {});
    api
      .onTriggerUpdateCheck(() => {
        handleCheckUpdates(true);
      })
      .then((fn) => (unlistenTriggerUpdate = fn))
      .catch(() => {});

    if (window.location.hash.includes("checkUpdates=1")) {
      window.location.hash = "#/hub";
      void handleCheckUpdates(true);
    }

    return () => {
      unlistenStatus?.();
      unlistenCfg?.();
      unlistenPets?.();
      unlistenUpdateAvail?.();
      unlistenUpdateProg?.();
      unlistenTriggerUpdate?.();
    };
  }, [handleCheckUpdates]);

  const handleSaveConfig = async (next: AppConfig) => {
    try {
      const saved = await api.saveConfig(next);
      setConfig(saved);
    } catch (err) {
      setUpdateMessage(`Save failed: ${String(err)}`);
    }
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

  const sizeMb = updateInfo?.assetSizeBytes
    ? `${(updateInfo.assetSizeBytes / 1_000_000).toFixed(2)} MB`
    : null;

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
          {updateInfo?.updateAvailable && (
            <button
              type="button"
              onClick={() => setUpdateBannerDismissed(false)}
              className="flex w-full items-center justify-between rounded-xl border border-[#4fd180]/50 bg-[#4fd180]/15 px-3 py-2 text-xs font-medium text-[#7be495] transition hover:bg-[#4fd180]/25"
            >
              <span className="flex items-center gap-2">
                <ArrowDownToLine className="h-3.5 w-3.5" />
                Update v{updateInfo.latestVersion}
              </span>
              <span className="h-2 w-2 rounded-full bg-[#4fd180]" />
            </button>
          )}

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
          {/* In-App Update Banner */}
          {updateInfo?.updateAvailable && !updateBannerDismissed && (
            <div
              data-testid="update-banner"
              className="mb-5 rounded-2xl border border-[#4fd180]/40 bg-[#4fd180]/10 p-4"
            >
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div className="min-w-0">
                  <div className="flex items-center gap-2 text-sm font-semibold text-white">
                    <ArrowDownToLine className="h-4 w-4 text-[#7be495]" />
                    VibePet v{updateInfo.latestVersion} is ready
                    {sizeMb && (
                      <span className="rounded-md bg-[#0e1017]/80 px-1.5 py-0.5 font-mono text-[10px] text-[#9aa3ba]">
                        {sizeMb}
                      </span>
                    )}
                    {updateInfo.expectedSha256 && (
                      <span className="inline-flex items-center gap-1 rounded-md bg-[#0e1017]/80 px-1.5 py-0.5 font-mono text-[10px] text-[#7be495]">
                        <ShieldCheck className="h-3 w-3" />
                        SHA-256
                      </span>
                    )}
                  </div>
                  <p className="mt-1 text-xs text-[#b5c2db]">
                    {updateProgress?.message ??
                      `You are running v${updateInfo.currentVersion}. Click Update & Restart to silently install and keep all pets & bindings.`}
                  </p>
                </div>

                <div className="flex items-center gap-2">
                  {updateInfo.canSelfInstall ? (
                    <button
                      type="button"
                      disabled={installingUpdate}
                      onClick={handleInstallUpdate}
                      className="inline-flex items-center gap-1.5 rounded-xl bg-[#4fd180] px-3.5 py-2 text-xs font-semibold text-[#0e1017] transition hover:bg-[#7be495] disabled:opacity-60"
                    >
                      <ArrowDownToLine className="h-3.5 w-3.5" />
                      {installingUpdate
                        ? updateProgress?.percent != null
                          ? `Updating ${updateProgress.percent}%...`
                          : "Updating..."
                        : "Update & Restart"}
                    </button>
                  ) : (
                    <a
                      href={updateInfo.releaseUrl}
                      target="_blank"
                      rel="noreferrer"
                      className="inline-flex items-center gap-1.5 rounded-xl bg-[#4fd180] px-3.5 py-2 text-xs font-semibold text-[#0e1017] transition hover:bg-[#7be495]"
                    >
                      Open Release
                    </a>
                  )}
                  {!installingUpdate && (
                    <button
                      type="button"
                      onClick={() => setUpdateBannerDismissed(true)}
                      className="rounded-lg p-1.5 text-[#9aa3ba] hover:bg-[#1c202e] hover:text-white"
                      aria-label="Dismiss update banner"
                    >
                      <X className="h-4 w-4" />
                    </button>
                  )}
                </div>
              </div>

              {installingUpdate && updateProgress?.percent != null && (
                <div className="mt-3 h-1.5 w-full overflow-hidden rounded-full bg-[#0e1017]">
                  <div
                    className="h-full rounded-full bg-[#4fd180] transition-all duration-200"
                    style={{ width: `${updateProgress.percent}%` }}
                  />
                </div>
              )}
            </div>
          )}

          <header className="mb-6 flex flex-wrap items-start justify-between gap-3">
            <div>
              <h1 className="text-xl font-bold tracking-tight text-white">
                {NAV_ITEMS.find((i) => i.id === tab)?.label}
              </h1>
              <p className="mt-1 text-xs text-[#848ea6]">
                Open-source local-first desktop pet for vibecoder sanity · v{appVersion}
              </p>
            </div>

            <div className="flex items-center gap-2">
              {updateMessage && (
                <span
                  className={`inline-flex items-center gap-1 rounded-lg border px-2.5 py-1.5 font-mono text-[11px] ${
                    updateMessage.toLowerCase().includes("failed")
                      ? "border-[#f46b7d]/40 bg-[#f46b7d]/10 text-[#f46b7d]"
                      : "border-[#252a3b] bg-[#151822] text-[#7be495]"
                  }`}
                >
                  <CheckCircle2 className="h-3.5 w-3.5" />
                  {updateMessage}
                </span>
              )}
              <button
                type="button"
                disabled={checkingUpdate || installingUpdate}
                onClick={() => handleCheckUpdates(true)}
                className="inline-flex items-center gap-1.5 rounded-xl border border-[#252a3b] bg-[#151822] px-3 py-1.5 text-xs text-[#dce3f2] transition hover:border-[#4fd180]/60 hover:text-white disabled:opacity-50"
              >
                <RefreshCw
                  className={`h-3.5 w-3.5 text-[#7be495] ${
                    checkingUpdate ? "animate-spin" : ""
                  }`}
                />
                {checkingUpdate ? "Checking..." : "Check Updates"}
              </button>
            </div>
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

