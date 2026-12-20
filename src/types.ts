export type PetState =
  | "idle"
  | "walk"
  | "coding"
  | "thinking"
  | "celebrate"
  | "error"
  | "sleep"
  | "talk";

export const ALL_PET_STATES: PetState[] = [
  "idle",
  "walk",
  "coding",
  "thinking",
  "celebrate",
  "error",
  "sleep",
  "talk",
];

export type StateAnimation =
  | {
      type: "spritesheet";
      file: string;
      frameWidth: number;
      frameHeight: number;
      frames: number;
      fps: number;
      loop?: boolean;
      loop_anim?: boolean;
    }
  | {
      type: "gif";
      file: string;
    };

export interface PetPersonality {
  systemPrompt: string;
  cannedResponses: Record<string, string[]>;
}

export interface PetManifest {
  schemaVersion: number;
  id: string;
  name: string;
  author: string;
  defaultScale: number;
  personality: PetPersonality;
  states: Record<string, StateAnimation>;
}

export interface PetSummary {
  id: string;
  name: string;
  author: string;
  builtin: boolean;
  baseDir: string | null;
  manifest: PetManifest;
}

export interface RuleMatch {
  processName: string;
  titleContains: string | null;
}

export interface RuleAction {
  state: PetState;
  bubbleText: string | null;
  sfx: string | null;
}

export interface BindingRule {
  id: string;
  name: string;
  enabled: boolean;
  isCodingApp: boolean;
  match: RuleMatch;
  action: RuleAction;
  priority: number;
}

export type AiProvider = "openai_compatible" | "anthropic" | "gemini" | "ollama";

export interface AiConfig {
  enabled: boolean;
  provider: AiProvider;
  baseUrl: string;
  model: string;
  maxRequestsPerHour: number;
  proactiveCooldownSecs: number;
  customSystemPrompt: string | null;
}

export interface SanityConfig {
  breakIntervalMins: number;
  breakResetIdleMins: number;
  dndManual: boolean;
  autoQuietFullscreen: boolean;
  soundEnabled: boolean;
  soundVolume: number;
  agentAlertsEnabled: boolean;
}

export interface WebhookConfig {
  port: number;
  authToken: string | null;
}

export interface CustomAgentBinding {
  id: string;
  name: string;
  sourceKey: string;
  enabled: boolean;
  thinkingState: PetState;
  doneState: PetState;
  errorState: PetState;
  approvalState: PetState;
  bubblePrefix: string | null;
}

export interface ActivePetSlot {
  instanceId: string;
  petId: string;
  label: string;
  scale: number;
  boundSource: string;
  enabled: boolean;
}

export interface AppConfig {
  onboardingCompleted: boolean;
  activePetId: string;
  petScale: number;
  overlayVisible: boolean;
  gravityEnabled?: boolean;
  roamingEnabled?: boolean;
  hotkey: string;
  launchAtLogin: boolean;
  activePets: ActivePetSlot[];
  rules: BindingRule[];
  customAgents: CustomAgentBinding[];
  blacklist: string[];
  ai: AiConfig;
  sanity: SanityConfig;
  webhook: WebhookConfig;
  petCare?: Record<string, PetCareState>;
}

export interface ActiveWindowInfo {
  processName: string;
  windowTitle: string;
  isFullscreen: boolean;
}

export interface RunningAppInfo {
  processName: string;
  windowTitle: string;
}

export interface IntegrationStatus {
  id: string;
  name: string;
  category: string;
  description: string;
  detected: boolean;
  connected: boolean;
  configPath: string;
  defaultProcess: string | null;
  defaultTitleHint: string | null;
  defaultState: PetState;
}

export interface IntegrationActionResult {
  id: string;
  connected: boolean;
  message: string;
  configPath: string;
  helperScript: string;
}

export interface PetRuntimeStatus {
  instanceId?: string;
  state: PetState;
  bubbleText: string | null;
  playChime: boolean;
  chimeKind: string | null;
  activeApp: string | null;
  dndActive: boolean;
  codingStreakSecs: number;
}

export interface ChatMessage {
  role: "user" | "assistant";
  content: string;
}

export interface ChatResponse {
  reply: string;
  usedFallback: boolean;
  remainingHourlyBudget: number;
}

export interface HookPresets {
  endpointUrl: string;
  claudeSettingsPath: string;
  claudeSettingsJson: string;
  powershellSnippet: string;
  bashSnippet: string;
}

export type WebhookEventKind =
  | "thinking"
  | "done"
  | "error"
  | "needs_approval"
  | "custom";

export interface WebhookEventPayload {
  source: string;
  event: WebhookEventKind;
  message?: string | null;
  askAi?: boolean;
  customState?: PetState | null;
}

export interface UpdateInfo {
  currentVersion: string;
  latestVersion: string;
  updateAvailable: boolean;
  releaseUrl: string;
  releaseNotes: string;
  assetName: string | null;
  downloadUrl: string | null;
  assetSizeBytes: number | null;
  expectedSha256: string | null;
  canSelfInstall: boolean;
}

export interface UpdateProgressEvent {
  stage: "checking" | "downloading" | "verifying" | "installing" | "error" | string;
  percent: number | null;
  message: string;
}

export interface OverlayHitRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface PetCareState {
  hunger: number;
  happiness: number;
  snacksEaten: number;
  fetchesPlayed: number;
  lastUpdatedUnix: number;
}

export type SnackKind = "fish" | "ramen" | "donut" | "matcha";

export type ToyKind = "yarn" | "star" | "bubble" | "ball";

export type DesktopPropMode = "toy" | "food";

export type ToyPhase =
  | "flying"
  | "settled"
  | "carried"
  | "ready"
  | "grabbed"
  | "eating";

export interface DesktopToyEvent {
  active: boolean;
  ownerInstanceId: string;
  mode: DesktopPropMode;
  toyKind: ToyKind;
  snackKind?: SnackKind | null;
  phase: ToyPhase;
  x: number;
  y: number;
  floorY: number;
  homeX: number;
  dpr: number;
  rotation: number;
  bounces: number;
  canCatch: boolean;
  interactive: boolean;
}

export interface OverlayDragEndedEvent {
  instanceId: string;
  x: number;
  y: number;
  vx: number;
  vy: number;
  moved: boolean;
}

export interface OverlayDragMotionEvent {
  instanceId: string;
  dragging: boolean;
  tiltDeg: number;
  liftedHigh: boolean;
}

export interface PetMotionStateEvent {
  instanceId: string;
  walking: boolean;
  facingLeft: boolean;
  falling: boolean;
  landed: boolean;
  chasing: boolean;
  eating: boolean;
  burstText?: string | null;
  squish?: boolean;
}


