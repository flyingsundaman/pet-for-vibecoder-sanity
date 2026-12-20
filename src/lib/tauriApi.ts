import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  ActiveWindowInfo,
  AiProvider,
  AppConfig,
  ChatMessage,
  ChatResponse,
  DesktopToyEvent,
  HookPresets,
  IntegrationActionResult,
  IntegrationStatus,
  OverlayDragEndedEvent,
  OverlayDragMotionEvent,
  OverlayHitRect,
  PetCareState,
  PetManifest,
  PetMotionStateEvent,
  PetRuntimeStatus,
  PetState,
  PetSummary,
  RunningAppInfo,
  SnackKind,
  StateAnimation,
  ToyKind,
  UpdateInfo,
  UpdateProgressEvent,
  WebhookEventPayload,
} from "../types";

export const BUILTIN_PET_IDS = new Set([
  "vibe-cat-default",
  "spike-hedgehog",
  "mizu-duck",
  "pixel-shiba",
]);

export function toyKindForPet(petId: string): ToyKind {
  switch (petId) {
    case "spike-hedgehog":
      return "star";
    case "mizu-duck":
      return "bubble";
    case "pixel-shiba":
      return "ball";
    default:
      return "yarn";
  }
}

export const isTauriRuntime = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

function standardStates(): Record<string, StateAnimation> {
  return {
    idle: { type: "spritesheet", file: "idle.png", frameWidth: 64, frameHeight: 64, frames: 4, fps: 4, loop: true },
    walk: { type: "spritesheet", file: "walk.png", frameWidth: 64, frameHeight: 64, frames: 4, fps: 7, loop: true },
    coding: { type: "spritesheet", file: "coding.png", frameWidth: 64, frameHeight: 64, frames: 4, fps: 8, loop: true },
    thinking: { type: "spritesheet", file: "thinking.png", frameWidth: 64, frameHeight: 64, frames: 4, fps: 5, loop: true },
    celebrate: { type: "spritesheet", file: "celebrate.png", frameWidth: 64, frameHeight: 64, frames: 4, fps: 8, loop: false },
    error: { type: "spritesheet", file: "error.png", frameWidth: 64, frameHeight: 64, frames: 4, fps: 7, loop: false },
    sleep: { type: "spritesheet", file: "sleep.png", frameWidth: 64, frameHeight: 64, frames: 2, fps: 2, loop: true },
    talk: { type: "spritesheet", file: "talk.png", frameWidth: 64, frameHeight: 64, frames: 2, fps: 6, loop: true },
  };
}

const BROWSER_BUILTIN_PETS: PetSummary[] = [
  {
    id: "vibe-cat-default",
    name: "Byte the Vibe Cat",
    author: "flyingsundaman",
    builtin: true,
    baseDir: null,
    manifest: {
      schemaVersion: 1,
      id: "vibe-cat-default",
      name: "Byte the Vibe Cat",
      author: "flyingsundaman",
      defaultScale: 2.0,
      personality: {
        systemPrompt: "You are Byte, a calm, witty senior-dev cat desktop pet. Reply in 1-2 short sentences.",
        cannedResponses: {
          done: ["Ship it! Agent wrapped up."],
          error: ["Oof, red text. Breathe & check the stack trace."],
          break: ["Drink water & look 20ft away for 20s!"],
          chat_fallback: ["Configure Ollama or an API key in Control Hub -> AI to chat!"],
        },
      },
      states: standardStates(),
    },
  },
  {
    id: "spike-hedgehog",
    name: "Spike the Hedgecoder",
    author: "flyingsundaman",
    builtin: true,
    baseDir: null,
    manifest: {
      schemaVersion: 1,
      id: "spike-hedgehog",
      name: "Spike the Hedgecoder",
      author: "flyingsundaman",
      defaultScale: 2.0,
      personality: {
        systemPrompt: "You are Spike, a sharp, upbeat pixel hedgehog terminal companion wearing a cyan bowtie.",
        cannedResponses: {
          done: ["Clean run! All quills aligned — ready to review."],
          error: ["Prickly stack trace! Let's isolate the smallest repro."],
          break: ["Uncurl from the keyboard! Hydrate & stretch."],
          chat_fallback: ["Tell me what you expected vs what actually happened!"],
        },
      },
      states: standardStates(),
    },
  },
  {
    id: "mizu-duck",
    name: "Quack the Rubber Duck",
    author: "flyingsundaman",
    builtin: true,
    baseDir: null,
    manifest: {
      schemaVersion: 1,
      id: "mizu-duck",
      name: "Quack the Rubber Duck",
      author: "flyingsundaman",
      defaultScale: 2.0,
      personality: {
        systemPrompt: "You are Quack, a deadpan rubber-duck debugger wearing pixel shades.",
        cannedResponses: {
          done: ["Quack! Agent finished. Trust, but verify the diff."],
          error: ["Classic bug. Explain your assumption to the duck."],
          break: ["Even rubber ducks float away sometimes. Drink water!"],
          chat_fallback: ["Quack! Explain the bug line by line — you'll spot it."],
        },
      },
      states: standardStates(),
    },
  },
  {
    id: "pixel-shiba",
    name: "Kibo the Shiba",
    author: "flyingsundaman",
    builtin: true,
    baseDir: null,
    manifest: {
      schemaVersion: 1,
      id: "pixel-shiba",
      name: "Kibo the Shiba",
      author: "flyingsundaman",
      defaultScale: 2.0,
      personality: {
        systemPrompt: "You are Kibo, an enthusiastic, loyal pixel Shiba Inu coding buddy wearing a red scarf.",
        cannedResponses: {
          done: ["Much green! Very ship! Agent is done!"],
          error: ["Ruff build! We'll squash this bug together."],
          break: ["Walkies time! Stand up, stretch, and sip water."],
          chat_fallback: ["Woof! Tell Kibo what's stuck — I'm all ears!"],
        },
      },
      states: standardStates(),
    },
  },
];

const BROWSER_DEFAULT_CONFIG: AppConfig = {
  onboardingCompleted: false,
  activePetId: "vibe-cat-default",
  petScale: 2.0,
  overlayVisible: true,
  gravityEnabled: true,
  roamingEnabled: true,
  hotkey: "CommandOrControl+Shift+P",
  launchAtLogin: false,
  activePets: [
    {
      instanceId: "primary",
      petId: "vibe-cat-default",
      label: "Byte · Antigravity",
      scale: 2.0,
      boundSource: "antigravity",
      enabled: true,
    },
    {
      instanceId: "pet-codex",
      petId: "spike-hedgehog",
      label: "Spike · Codex",
      scale: 2.0,
      boundSource: "codex",
      enabled: true,
    },
  ],
  rules: [
    {
      id: "rule-antigravity",
      name: "Google Antigravity",
      enabled: true,
      isCodingApp: true,
      match: { processName: "Antigravity.exe", titleContains: null },
      action: { state: "coding", bubbleText: null, sfx: null },
      priority: 25,
    },
    {
      id: "rule-codex-term",
      name: "Codex CLI (Terminal)",
      enabled: true,
      isCodingApp: true,
      match: { processName: "*", titleContains: "codex" },
      action: { state: "coding", bubbleText: null, sfx: null },
      priority: 22,
    },
    {
      id: "rule-vscode",
      name: "VS Code",
      enabled: true,
      isCodingApp: true,
      match: { processName: "Code.exe", titleContains: null },
      action: { state: "coding", bubbleText: null, sfx: null },
      priority: 20,
    },
    {
      id: "rule-cursor",
      name: "Cursor",
      enabled: true,
      isCodingApp: true,
      match: { processName: "Cursor.exe", titleContains: null },
      action: { state: "coding", bubbleText: null, sfx: null },
      priority: 20,
    },
    {
      id: "rule-terminal",
      name: "Windows Terminal",
      enabled: true,
      isCodingApp: true,
      match: { processName: "WindowsTerminal.exe", titleContains: null },
      action: { state: "coding", bubbleText: null, sfx: null },
      priority: 15,
    },
  ],
  customAgents: [
    {
      id: "agent-antigravity",
      name: "Antigravity",
      sourceKey: "antigravity",
      enabled: true,
      thinkingState: "thinking",
      doneState: "celebrate",
      errorState: "error",
      approvalState: "talk",
      bubblePrefix: "[Antigravity]",
    },
    {
      id: "agent-codex",
      name: "OpenAI Codex",
      sourceKey: "codex",
      enabled: true,
      thinkingState: "thinking",
      doneState: "celebrate",
      errorState: "error",
      approvalState: "talk",
      bubblePrefix: "[Codex]",
    },
    {
      id: "agent-claude",
      name: "Claude Code",
      sourceKey: "claude-code",
      enabled: true,
      thinkingState: "thinking",
      doneState: "celebrate",
      errorState: "error",
      approvalState: "talk",
      bubblePrefix: "[Claude]",
    },
  ],
  blacklist: ["1Password.exe", "KeePassXC.exe", "Bitwarden.exe", "Incognito"],
  ai: {
    enabled: false,
    provider: "ollama",
    baseUrl: "http://localhost:11434",
    model: "llama3.2",
    maxRequestsPerHour: 30,
    proactiveCooldownSecs: 300,
    customSystemPrompt: null,
  },
  sanity: {
    breakIntervalMins: 60,
    breakResetIdleMins: 5,
    dndManual: false,
    autoQuietFullscreen: true,
    soundEnabled: true,
    soundVolume: 0.45,
    agentAlertsEnabled: true,
  },
  webhook: {
    port: 47890,
    authToken: null,
  },
};

const BROWSER_INTEGRATIONS: IntegrationStatus[] = [
  {
    id: "antigravity",
    name: "Google Antigravity (IDE & CLI)",
    category: "IDE + Agent",
    description: "Binds Antigravity.exe + native hooks (PreInvocation, PreToolUse ask_question, Stop) in ~/.gemini/config/hooks.json.",
    detected: true,
    connected: false,
    configPath: "~/.gemini/config/hooks.json",
    defaultProcess: "Antigravity.exe",
    defaultTitleHint: "Antigravity",
    defaultState: "coding",
  },
  {
    id: "codex",
    name: "OpenAI Codex CLI",
    category: "CLI Agent",
    description: "Installs Codex notify hook in ~/.codex/config.toml.",
    detected: true,
    connected: false,
    configPath: "~/.codex/config.toml",
    defaultProcess: "WindowsTerminal.exe",
    defaultTitleHint: "codex",
    defaultState: "coding",
  },
  {
    id: "claude_code",
    name: "Claude Code",
    category: "CLI Agent",
    description: "Installs UserPromptSubmit, Stop, and Notification hooks.",
    detected: true,
    connected: false,
    configPath: "~/.claude/settings.json",
    defaultProcess: "WindowsTerminal.exe",
    defaultTitleHint: "claude",
    defaultState: "coding",
  },
  {
    id: "cursor",
    name: "Cursor (IDE & CLI)",
    category: "IDE + Agent",
    description: "Installs beforeSubmitPrompt & stop hooks in ~/.cursor/hooks.json.",
    detected: false,
    connected: false,
    configPath: "~/.cursor/hooks.json",
    defaultProcess: "Cursor.exe",
    defaultTitleHint: null,
    defaultState: "coding",
  },
  {
    id: "gemini_cli",
    name: "Gemini CLI",
    category: "CLI Agent",
    description: "Installs BeforeAgent, AfterAgent & Notification hooks.",
    detected: false,
    connected: false,
    configPath: "~/.gemini/settings.json",
    defaultProcess: "WindowsTerminal.exe",
    defaultTitleHint: "gemini",
    defaultState: "coding",
  },
];

export const api = {
  async getConfig(): Promise<AppConfig> {
    if (!isTauriRuntime()) return structuredClone(BROWSER_DEFAULT_CONFIG);
    return invoke<AppConfig>("get_config");
  },

  async saveConfig(newConfig: AppConfig): Promise<AppConfig> {
    if (!isTauriRuntime()) return newConfig;
    return invoke<AppConfig>("save_app_config", { newConfig });
  },

  async getRuntimeStatus(): Promise<PetRuntimeStatus> {
    if (!isTauriRuntime()) {
      return {
        instanceId: "primary",
        state: "coding",
        bubbleText: "[Antigravity] Watching your workspace...",
        playChime: false,
        chimeKind: null,
        activeApp: "Antigravity.exe",
        dndActive: false,
        codingStreakSecs: 420,
      };
    }
    return invoke<PetRuntimeStatus>("get_runtime_status");
  },

  async getInstanceStatus(instanceId: string): Promise<PetRuntimeStatus> {
    if (!isTauriRuntime()) {
      return {
        instanceId,
        state: instanceId === "primary" ? "coding" : "celebrate",
        bubbleText:
          instanceId === "primary"
            ? "[Antigravity] Watching Antigravity.exe"
            : "[Codex] 15 tests passed! Ready to review.",
        playChime: false,
        chimeKind: null,
        activeApp: "Antigravity.exe",
        dndActive: false,
        codingStreakSecs: 420,
      };
    }
    return invoke<PetRuntimeStatus>("get_instance_status", { instanceId });
  },

  async listRunningApps(): Promise<RunningAppInfo[]> {
    if (!isTauriRuntime()) {
      return [
        { processName: "Antigravity.exe", windowTitle: "pet-for-vibecoder-sanity — Google Antigravity" },
        { processName: "Code.exe", windowTitle: "Visual Studio Code" },
        { processName: "Cursor.exe", windowTitle: "Cursor IDE" },
        { processName: "WindowsTerminal.exe", windowTitle: "codex — PowerShell 7" },
      ];
    }
    return invoke<RunningAppInfo[]>("list_running_apps");
  },

  async captureWindowAfterDelay(delaySecs = 3): Promise<ActiveWindowInfo> {
    if (!isTauriRuntime()) {
      return {
        processName: "Antigravity.exe",
        windowTitle: "Google Antigravity IDE",
        isFullscreen: false,
      };
    }
    return invoke<ActiveWindowInfo>("capture_window_after_delay", { delaySecs });
  },

  async detectIntegrations(): Promise<IntegrationStatus[]> {
    if (!isTauriRuntime()) return structuredClone(BROWSER_INTEGRATIONS);
    return invoke<IntegrationStatus[]>("detect_ai_integrations");
  },

  async connectIntegration(integrationId: string): Promise<IntegrationActionResult> {
    if (!isTauriRuntime()) {
      return {
        id: integrationId,
        connected: true,
        message: `Connected ${integrationId} (preview)`,
        configPath: "~/.vibepet",
        helperScript: "~/.vibepet/notify.ps1",
      };
    }
    return invoke<IntegrationActionResult>("connect_ai_integration", { integrationId });
  },

  async disconnectIntegration(integrationId: string): Promise<IntegrationActionResult> {
    if (!isTauriRuntime()) {
      return {
        id: integrationId,
        connected: false,
        message: `Disconnected ${integrationId} (preview)`,
        configPath: "~/.vibepet",
        helperScript: "",
      };
    }
    return invoke<IntegrationActionResult>("disconnect_ai_integration", { integrationId });
  },

  async connectAllDetected(): Promise<IntegrationActionResult[]> {
    if (!isTauriRuntime()) {
      return BROWSER_INTEGRATIONS.filter((i) => i.detected).map((i) => ({
        id: i.id,
        connected: true,
        message: `Connected ${i.name}`,
        configPath: i.configPath,
        helperScript: "~/.vibepet/notify.ps1",
      }));
    }
    return invoke<IntegrationActionResult[]>("connect_all_detected_integrations");
  },

  async getCustomAgentCommand(
    sourceKey: string,
    event: string,
    message: string,
  ): Promise<string> {
    if (!isTauriRuntime()) {
      return `powershell -NoProfile -ExecutionPolicy Bypass -File "$HOME\\.vibepet\\notify.ps1" -Source "${sourceKey}" -Event "${event}" -Message "${message}"`;
    }
    return invoke<string>("get_custom_agent_command", { sourceKey, event, message });
  },

  async listPets(): Promise<PetSummary[]> {
    if (!isTauriRuntime()) return structuredClone(BROWSER_BUILTIN_PETS);
    return invoke<PetSummary[]>("list_pets");
  },

  async importPetpack(zipPath: string): Promise<PetSummary> {
    return invoke<PetSummary>("import_petpack_file", { zipPath });
  },

  async exportPetpack(petId: string, destZip: string): Promise<string> {
    return invoke<string>("export_petpack_file", { petId, destZip });
  },

  async saveCustomPet(manifest: PetManifest): Promise<PetSummary> {
    return invoke<PetSummary>("save_custom_pet", { manifest });
  },

  async uploadPetStateAsset(petId: string, filename: string, dataBase64: string): Promise<string> {
    return invoke<string>("upload_pet_state_asset", { petId, filename, dataBase64 });
  },

  async readPetAsset(petId: string, filename: string): Promise<string> {
    if (BUILTIN_PET_IDS.has(petId)) {
      return `/builtin-pets/${petId}/${filename}`;
    }
    if (!isTauriRuntime()) {
      return `/builtin-pets/vibe-cat-default/${filename}`;
    }
    return invoke<string>("read_pet_asset", { petId, filename });
  },

  async setAiApiKey(provider: AiProvider, apiKey: string): Promise<void> {
    if (!isTauriRuntime()) return;
    return invoke("set_ai_api_key", { provider, apiKey });
  },

  async hasAiApiKey(provider: AiProvider): Promise<boolean> {
    if (!isTauriRuntime()) return false;
    return invoke<boolean>("has_ai_api_key", { provider });
  },

  async testAiConnection(): Promise<string> {
    if (!isTauriRuntime()) return "Connected! (Browser preview)";
    return invoke<string>("test_ai_connection");
  },

  async chatWithPet(history: ChatMessage[], instanceId = "primary"): Promise<ChatResponse> {
    if (!isTauriRuntime()) {
      return {
        reply: "Rubber-duck preview: walk me through the bug line by line!",
        usedFallback: true,
        remainingHourlyBudget: 30,
      };
    }
    return invoke<ChatResponse>("chat_with_pet", { history, instanceId });
  },

  async getHookPresets(): Promise<HookPresets> {
    if (!isTauriRuntime()) {
      return {
        endpointUrl: "http://127.0.0.1:47890/event",
        claudeSettingsPath: "~/.claude/settings.json",
        claudeSettingsJson: JSON.stringify({ hooks: { Stop: [] } }, null, 2),
        powershellSnippet: "pet-notify done 'Tests passed!'",
        bashSnippet: "pet-notify done 'Tests passed!'",
      };
    }
    return invoke<HookPresets>("get_hook_presets");
  },

  async installClaudeHooks(): Promise<string> {
    if (!isTauriRuntime()) return "~/.claude/settings.json (preview)";
    return invoke<string>("install_claude_hooks");
  },

  async triggerTestWebhook(payload: WebhookEventPayload): Promise<void> {
    if (!isTauriRuntime()) return;
    return invoke("trigger_test_webhook", { payload });
  },

  async triggerManualState(
    petState: PetState,
    bubbleText?: string,
    instanceId = "primary",
  ): Promise<void> {
    if (!isTauriRuntime()) return;
    return invoke("trigger_manual_state", {
      petState,
      bubbleText: bubbleText ?? null,
      instanceId,
    });
  },

  async resetCodingStreak(): Promise<void> {
    if (!isTauriRuntime()) return;
    return invoke("reset_coding_streak");
  },

  async openHubWindow(): Promise<void> {
    if (!isTauriRuntime()) return;
    return invoke("open_hub_window");
  },

  async setOverlayHitRects(
    instanceId: string,
    rects: OverlayHitRect[],
    forceInteractive = false,
  ): Promise<void> {
    if (!isTauriRuntime()) return;
    return invoke("set_overlay_hit_rects", {
      instanceId,
      rects,
      forceInteractive,
    });
  },

  async beginOverlayDrag(instanceId: string): Promise<void> {
    if (!isTauriRuntime()) return;
    return invoke("begin_overlay_drag", { instanceId });
  },

  async endOverlayDrag(instanceId: string): Promise<void> {
    if (!isTauriRuntime()) return;
    return invoke("end_overlay_drag", { instanceId });
  },

  async feedPet(instanceId: string, snack: SnackKind): Promise<PetCareState> {
    if (!isTauriRuntime()) {
      const gains: Record<SnackKind, [number, number]> = {
        fish: [28, 8],
        ramen: [35, 12],
        donut: [18, 18],
        matcha: [15, 15],
      };
      const [h, m] = gains[snack];
      return {
        hunger: Math.min(100, 72 + h),
        happiness: Math.min(100, 82 + m),
        snacksEaten: 1,
        fetchesPlayed: 0,
        lastUpdatedUnix: Math.floor(Date.now() / 1000),
      };
    }
    return invoke<PetCareState>("feed_pet", { instanceId, snack });
  },

  async patPet(instanceId: string): Promise<PetCareState> {
    if (!isTauriRuntime()) {
      return {
        hunger: 85,
        happiness: 93,
        snacksEaten: 0,
        fetchesPlayed: 0,
        lastUpdatedUnix: Math.floor(Date.now() / 1000),
      };
    }
    return invoke<PetCareState>("pat_pet", { instanceId });
  },

  async getDesktopToyState(): Promise<DesktopToyEvent | null> {
    if (!isTauriRuntime()) return null;
    return invoke<DesktopToyEvent | null>("get_desktop_toy_state");
  },

  async throwDesktopToy(instanceId: string, toyKind: ToyKind): Promise<DesktopToyEvent> {
    if (!isTauriRuntime()) {
      return {
        active: true,
        ownerInstanceId: instanceId,
        mode: "toy",
        toyKind,
        snackKind: null,
        phase: "flying",
        x: 520,
        y: 680,
        floorY: 700,
        homeX: 200,
        dpr: 1,
        rotation: 45,
        bounces: 0,
        canCatch: false,
        interactive: false,
      };
    }
    return invoke<DesktopToyEvent>("throw_desktop_toy", { instanceId, toyKind });
  },

  async dropPetFood(instanceId: string, snack: SnackKind): Promise<DesktopToyEvent> {
    if (!isTauriRuntime()) {
      return {
        active: true,
        ownerInstanceId: instanceId,
        mode: "food",
        toyKind: "yarn",
        snackKind: snack,
        phase: "flying",
        x: 420,
        y: 680,
        floorY: 700,
        homeX: 220,
        dpr: 1,
        rotation: 0,
        bounces: 0,
        canCatch: false,
        interactive: false,
      };
    }
    return invoke<DesktopToyEvent>("drop_pet_food", { instanceId, snack });
  },

  async catchDesktopToy(instanceId: string): Promise<void> {
    if (!isTauriRuntime()) return;
    return invoke("catch_desktop_toy", { instanceId });
  },

  async startEatingFood(instanceId: string): Promise<void> {
    if (!isTauriRuntime()) return;
    return invoke("start_eating_food", { instanceId });
  },

  async completeFoodEat(instanceId: string): Promise<PetCareState> {
    if (!isTauriRuntime()) {
      return {
        hunger: 100,
        happiness: 95,
        snacksEaten: 1,
        fetchesPlayed: 0,
        lastUpdatedUnix: Math.floor(Date.now() / 1000),
      };
    }
    return invoke<PetCareState>("complete_food_eat", { instanceId });
  },

  async completeToyFetch(instanceId: string): Promise<PetCareState> {
    if (!isTauriRuntime()) {
      return {
        hunger: 81,
        happiness: 100,
        snacksEaten: 0,
        fetchesPlayed: 1,
        lastUpdatedUnix: Math.floor(Date.now() / 1000),
      };
    }
    return invoke<PetCareState>("complete_toy_fetch", { instanceId });
  },

  async grabDesktopToy(): Promise<void> {
    if (!isTauriRuntime()) return;
    return invoke("grab_desktop_toy");
  },

  async releaseDesktopToy(): Promise<void> {
    if (!isTauriRuntime()) return;
    return invoke("release_desktop_toy");
  },

  async getAppVersion(): Promise<string> {
    if (!isTauriRuntime()) return "0.5.5";
    return invoke<string>("get_app_version");
  },

  async getCachedUpdateInfo(): Promise<UpdateInfo | null> {
    if (!isTauriRuntime()) return null;
    return invoke<UpdateInfo | null>("get_cached_update_info");
  },

  async checkForUpdates(): Promise<UpdateInfo> {
    if (!isTauriRuntime()) {
      return {
        currentVersion: "0.5.5",
        latestVersion: "0.5.5",
        updateAvailable: false,
        releaseUrl: "https://github.com/flyingsundaman/pet-for-vibecoder-sanity/releases/latest",
        releaseNotes: "",
        assetName: null,
        downloadUrl: null,
        assetSizeBytes: null,
        expectedSha256: null,
        canSelfInstall: false,
      };
    }
    return invoke<UpdateInfo>("check_for_updates");
  },

  async installAppUpdate(): Promise<string> {
    if (!isTauriRuntime()) {
      return "In-app installer is available in the Windows desktop app.";
    }
    return invoke<string>("install_app_update");
  },

  async onStatusChanged(cb: (status: PetRuntimeStatus) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<PetRuntimeStatus>("pet-status-changed", (e) => cb(e.payload));
  },

  async onConfigUpdated(cb: (cfg: AppConfig) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<AppConfig>("config-updated", (e) => cb(e.payload));
  },

  async onPetsUpdated(cb: () => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen("pets-updated", () => cb());
  },

  async onSummonQuickChat(cb: () => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen("summon-quick-chat", () => cb());
  },

  async onOverlayPointerLeft(cb: (instanceId: string) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<string>("overlay-pointer-left", (e) => cb(e.payload));
  },

  async onOverlayDragEnded(cb: (ev: OverlayDragEndedEvent) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<OverlayDragEndedEvent>("overlay-drag-ended", (e) => cb(e.payload));
  },

  async onOverlayDragMotion(cb: (ev: OverlayDragMotionEvent) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<OverlayDragMotionEvent>("overlay-drag-motion", (e) => cb(e.payload));
  },

  async onToyState(cb: (ev: DesktopToyEvent) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<DesktopToyEvent>("toy-state", (e) => cb(e.payload));
  },

  async setPetMotionPaused(instanceId: string, paused: boolean): Promise<void> {
    if (!isTauriRuntime()) return;
    return invoke("set_pet_motion_paused", { instanceId, paused });
  },

  async onPetMotionState(cb: (ev: PetMotionStateEvent) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<PetMotionStateEvent>("pet-motion-state", (e) => cb(e.payload));
  },

  async onUpdateAvailable(cb: (info: UpdateInfo) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<UpdateInfo>("update-available", (e) => cb(e.payload));
  },

  async onUpdateProgress(cb: (ev: UpdateProgressEvent) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<UpdateProgressEvent>("update-progress", (e) => cb(e.payload));
  },

  async onTriggerUpdateCheck(cb: () => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen("trigger-update-check", () => cb());
  },
};
