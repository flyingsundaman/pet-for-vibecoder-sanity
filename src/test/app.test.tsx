import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import {
  createInitialPhysicsBody,
  isFastPhysicsActive,
  shouldStepOverlayPhysics,
  stepPetPhysics,
  type DesktopBounds,
} from "../lib/petPhysics";
import { computeSpriteSlice, formatStreakDuration } from "../lib/spriteMath";
import { api } from "../lib/tauriApi";
import { AiTab } from "../hub/AiTab";
import { BindingsTab } from "../hub/BindingsTab";
import { HooksTab } from "../hub/HooksTab";
import { HubApp } from "../hub/HubApp";
import { PetStudioTab } from "../hub/PetStudioTab";
import { OverlayApp } from "../overlay/OverlayApp";
import { SpriteCanvas } from "../overlay/SpriteCanvas";
import { ToyOverlay } from "../overlay/ToyOverlay";
import type { AppConfig, PetManifest } from "../types";

const MOCK_CONFIG: AppConfig = {
  onboardingCompleted: true,
  activePetId: "vibe-cat-default",
  petScale: 2,
  overlayVisible: true,
  hotkey: "CommandOrControl+Shift+P",
  launchAtLogin: false,
  activePets: [
    {
      instanceId: "primary",
      petId: "vibe-cat-default",
      label: "Byte · Antigravity",
      scale: 2,
      boundSource: "antigravity",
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
  ],
  blacklist: ["1Password.exe"],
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

describe("spriteMath utilities", () => {
  it("computes looping and non-looping sprite sheet slices accurately", () => {
    const loopAnim = {
      type: "spritesheet" as const,
      file: "coding.png",
      frameWidth: 64,
      frameHeight: 64,
      frames: 4,
      fps: 4,
      loop: true,
    };
    expect(computeSpriteSlice(loopAnim, 0)).toMatchObject({ sx: 0, frameIndex: 0 });
    expect(computeSpriteSlice(loopAnim, 500)).toMatchObject({ sx: 128, frameIndex: 2 });
    expect(computeSpriteSlice(loopAnim, 1250)).toMatchObject({ sx: 64, frameIndex: 1 });

    const onceAnim = { ...loopAnim, loop: false };
    expect(computeSpriteSlice(onceAnim, 5000)).toMatchObject({ sx: 192, frameIndex: 3 });
  });

  it("formats coding streak durations cleanly", () => {
    expect(formatStreakDuration(0)).toBe("0m");
    expect(formatStreakDuration(1800)).toBe("30m");
    expect(formatStreakDuration(5400)).toBe("1h 30m");
  });
});

describe("BindingsTab", () => {
  it("creates a custom binding rule and appends a blacklist entry", async () => {
    const onSave = vi.fn().mockResolvedValue(undefined);
    render(<BindingsTab config={MOCK_CONFIG} onSave={onSave} />);
    await screen.findByText("Cursor.exe");

    fireEvent.change(screen.getByPlaceholderText(/Process name/i), {
      target: { value: "Figma.exe" },
    });
    fireEvent.change(screen.getByPlaceholderText(/Rule label/i), {
      target: { value: "Figma" },
    });
    fireEvent.click(screen.getByRole("button", { name: /Add Rule/i }));

    await waitFor(() => expect(onSave).toHaveBeenCalledTimes(1));
    const updatedCfg: AppConfig = onSave.mock.calls[0][0];
    expect(updatedCfg.rules[0].match.processName).toBe("Figma.exe");
    expect(updatedCfg.rules[0].name).toBe("Figma");

    fireEvent.change(screen.getByPlaceholderText(/Banking, 1Password/i), {
      target: { value: "Banking" },
    });
    fireEvent.click(screen.getByRole("button", { name: /Add to Blacklist/i }));
    await waitFor(() => expect(onSave).toHaveBeenCalledTimes(2));
    expect(onSave.mock.calls[1][0].blacklist).toContain("Banking");
  });
});

describe("HooksTab", () => {
  it("renders Antigravity & Codex 1-click connectors and creates a custom agent profile", async () => {
    const onSave = vi.fn().mockResolvedValue(undefined);
    render(<HooksTab config={MOCK_CONFIG} onSave={onSave} />);

    expect(await screen.findByText("Google Antigravity (IDE & CLI)")).toBeInTheDocument();
    expect(screen.getByText("OpenAI Codex CLI")).toBeInTheDocument();

    fireEvent.change(screen.getByPlaceholderText(/Agent Name/i), {
      target: { value: "OpenCode" },
    });
    fireEvent.change(screen.getByPlaceholderText(/Webhook source key/i), {
      target: { value: "opencode" },
    });
    fireEvent.click(screen.getByRole("button", { name: /Add Agent Binding/i }));

    await waitFor(() => expect(onSave).toHaveBeenCalledTimes(1));
    const updatedCfg: AppConfig = onSave.mock.calls[0][0];
    expect(updatedCfg.customAgents[0].sourceKey).toBe("opencode");
    expect(updatedCfg.customAgents[0].name).toBe("OpenCode");
  });
});

describe("PetStudioTab Multi-Pet Squad", () => {
  it("lists all 4 built-in mascots and spawns an additional desktop pet", async () => {
    const pets = await api.listPets();
    expect(pets).toHaveLength(4);
    const onSaveConfig = vi.fn().mockResolvedValue(undefined);
    const onRefreshPets = vi.fn().mockResolvedValue(undefined);

    render(
      <PetStudioTab
        config={MOCK_CONFIG}
        pets={pets}
        onSaveConfig={onSaveConfig}
        onRefreshPets={onRefreshPets}
      />,
    );

    expect(screen.getAllByText("Spike the Hedgecoder").length).toBeGreaterThanOrEqual(2);
    expect(screen.getAllByText("Quack the Rubber Duck").length).toBeGreaterThanOrEqual(2);
    expect(screen.getAllByText("Kibo the Shiba").length).toBeGreaterThanOrEqual(2);

    fireEvent.click(screen.getByRole("button", { name: /Add Pet to Desktop/i }));
    await waitFor(() => expect(onSaveConfig).toHaveBeenCalledTimes(1));
    const updated: AppConfig = onSaveConfig.mock.calls[0][0];
    expect(updated.activePets).toHaveLength(2);
    expect(updated.activePets[1].petId).toBe("spike-hedgehog");
  });
});

describe("OverlayApp floating quick menu", () => {
  it("stays clickable when cursor moves from pet onto quick menu and supports right-click pinning", async () => {
    const openHubSpy = vi.spyOn(api, "openHubWindow").mockResolvedValue(undefined);
    render(<OverlayApp />);

    const hoverZone = await screen.findByTestId("pet-hover-zone");
    fireEvent.mouseEnter(hoverZone);

    const quickMenu = await screen.findByTestId("pet-quick-menu");
    expect(quickMenu).toBeInTheDocument();

    // Moving cursor into menu after leaving pet keeps menu open and clickable
    fireEvent.mouseEnter(quickMenu);
    fireEvent.click(screen.getByRole("button", { name: /Open Control Hub/i }));
    expect(openHubSpy).toHaveBeenCalledTimes(1);

    // Right-click pins the menu so mouseLeave does not immediately hide it
    const hitbox = screen.getByTestId("pet-sprite-hitbox");
    fireEvent.contextMenu(hitbox);
    expect(await screen.findByTestId("pet-quick-menu")).toBeInTheDocument();
    fireEvent.mouseLeave(hoverZone);
    expect(screen.getByTestId("pet-quick-menu")).toBeInTheDocument();

    openHubSpy.mockRestore();
  });

  it("registers only mounted interactive DOM rects for click-through hit-testing", async () => {
    const statusSpy = vi.spyOn(api, "getInstanceStatus").mockResolvedValue({
      instanceId: "primary",
      state: "idle",
      bubbleText: null,
      playChime: false,
      chimeKind: null,
      activeApp: null,
      dndActive: false,
      codingStreakSecs: 0,
    });
    const hitSpy = vi.spyOn(api, "setOverlayHitRects").mockResolvedValue(undefined);
    const rectSpy = vi
      .spyOn(HTMLElement.prototype, "getBoundingClientRect")
      .mockImplementation(function (this: HTMLElement) {
        const testId = this.getAttribute("data-testid");
        if (testId === "pet-sprite-hitbox") {
          return { x: 96, y: 204, width: 128, height: 128, top: 204, left: 96, right: 224, bottom: 332, toJSON: () => ({}) } as DOMRect;
        }
        if (testId === "pet-quick-menu") {
          return { x: 92, y: 162, width: 136, height: 42, top: 162, left: 92, right: 228, bottom: 204, toJSON: () => ({}) } as DOMRect;
        }
        return { x: 0, y: 0, width: 0, height: 0, top: 0, left: 0, right: 0, bottom: 0, toJSON: () => ({}) } as DOMRect;
      });

    render(<OverlayApp />);
    const hoverZone = await screen.findByTestId("pet-hover-zone");

    // Idle state (no bubble, no menu, no chat): ONLY the sprite rect is interactive; empty space above is click-through
    await waitFor(() => {
      const lastCall = hitSpy.mock.calls.at(-1);
      expect(lastCall?.[0]).toBe("primary");
      expect(lastCall?.[1]).toEqual([{ x: 96, y: 204, width: 128, height: 128 }]);
    });

    // Hovering mounts quick menu -> hit rects expand to include menu right above sprite
    fireEvent.mouseEnter(hoverZone);
    await screen.findByTestId("pet-quick-menu");
    await waitFor(() => {
      const lastCall = hitSpy.mock.calls.at(-1);
      expect(lastCall?.[1]).toEqual([
        { x: 96, y: 204, width: 128, height: 128 },
        { x: 92, y: 162, width: 136, height: 42 },
      ]);
    });

    rectSpy.mockRestore();
    hitSpy.mockRestore();
    statusSpy.mockRestore();
  });
});

describe("HubApp in-app updater", () => {
  it("shows SHA-256 verified Update & Restart banner when a newer GitHub release is found", async () => {
    const getCfgSpy = vi.spyOn(api, "getConfig").mockResolvedValue(MOCK_CONFIG);
    const checkSpy = vi.spyOn(api, "checkForUpdates").mockResolvedValue({
      currentVersion: "0.4.0",
      latestVersion: "0.5.0",
      updateAvailable: true,
      releaseUrl: "https://github.com/flyingsundaman/pet-for-vibecoder-sanity/releases/tag/v0.5.0",
      releaseNotes: "New features",
      assetName: "VibePet_0.5.0_x64-setup.exe",
      downloadUrl:
        "https://github.com/flyingsundaman/pet-for-vibecoder-sanity/releases/download/v0.5.0/VibePet_0.5.0_x64-setup.exe",
      assetSizeBytes: 3_950_000,
      expectedSha256: "87674fae705bf485b454224e00c940749e7a876ffa9c7f229aa70cfb1567d678",
      canSelfInstall: true,
    });

    render(<HubApp />);
    const checkBtn = await screen.findByRole("button", { name: /Check Updates/i });
    fireEvent.click(checkBtn);

    expect(await screen.findByText(/VibePet v0\.5\.0 is ready/i)).toBeInTheDocument();
    expect(screen.getByText("SHA-256")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Update & Restart/i })).toBeInTheDocument();

    checkSpy.mockRestore();
    getCfgSpy.mockRestore();
  });
});

describe("petPhysics gravity & autonomous roaming", () => {
  const bounds: DesktopBounds = {
    minX: 0,
    maxX: 1000,
    minY: 0,
    floorY: 700,
    scaleFactor: 1,
  };

  it("drops a mid-air pet with gravity until it lands cleanly on the taskbar floor and signals touchdown", () => {
    let body = createInitialPhysicsBody(400, 100, false, () => 0.5);
    let sawBounce = false;
    let sawLanded = false;

    for (let i = 0; i < 120; i++) {
      const res = stepPetPhysics(
        body,
        bounds,
        { gravityEnabled: true, roamingEnabled: false, paused: false },
        0.033,
        () => 0.5,
      );
      body = res.body;
      if (body.vy < 0) sawBounce = true;
      if (res.landed) sawLanded = true;
    }

    expect(sawBounce).toBe(true);
    expect(sawLanded).toBe(true);
    expect(body.grounded).toBe(true);
    expect(body.y).toBe(bounds.floorY);
    expect(body.vy).toBe(0);
  });

  it("strolls autonomously along the floor, turns around at screen edges, and pauses on hover", () => {
    let body = createInitialPhysicsBody(980, 700, true, () => 0.1);
    body.mode = "walk";
    body.modeTimerSecs = 5;
    body.facingLeft = false; // walking toward right edge

    // Walk into right edge -> should clamp and reverse direction to facingLeft=true
    for (let i = 0; i < 30; i++) {
      const res = stepPetPhysics(
        body,
        bounds,
        { gravityEnabled: true, roamingEnabled: true, paused: false },
        0.033,
        () => 0.5,
      );
      body = res.body;
    }
    expect(body.x).toBeLessThanOrEqual(bounds.maxX);
    expect(body.facingLeft).toBe(true);

    // Pause immediately when cursor hovers pet
    const xBeforePause = body.x;
    const pausedStep = stepPetPhysics(
      body,
      bounds,
      { gravityEnabled: true, roamingEnabled: true, paused: true },
      0.033,
      () => 0.5,
    );
    expect(pausedStep.walking).toBe(false);
    expect(pausedStep.body.x).toBe(xBeforePause);
  });

  it("handles high-lift negative window Y smoothly without ceiling snap glitches and chases thrown toys", () => {
    const highLiftBounds: DesktopBounds = {
      ...bounds,
      minY: -204, // transparent headroom above sprite allows pet head to reach top of monitor
    };
    let lifted = createInitialPhysicsBody(400, -190, false, () => 0.5);
    lifted.vx = 420; // tossed to the right

    const firstStep = stepPetPhysics(
      lifted,
      highLiftBounds,
      { gravityEnabled: true, roamingEnabled: true, paused: false },
      0.033,
      () => 0.5,
    );
    // Must stay near -190 on first frame (NO violent teleport down to y=0!)
    expect(firstStep.body.y).toBeLessThan(-150);
    expect(firstStep.body.x).toBeGreaterThan(400);

    // Grounded pet sprints rapidly toward thrown toy target and signals arrival
    let chaser = createInitialPhysicsBody(200, 700, true, () => 0.5);
    let arrived = false;
    for (let i = 0; i < 80; i++) {
      const res = stepPetPhysics(
        chaser,
        highLiftBounds,
        {
          gravityEnabled: true,
          roamingEnabled: true,
          paused: false,
          chaseTarget: { targetX: 600, speedMultiplier: 3.4, stopToleranceLogical: 18 },
        },
        0.033,
        () => 0.5,
      );
      chaser = res.body;
      if (res.arrivedAtChaseTarget) {
        arrived = true;
        break;
      }
    }
    expect(arrived).toBe(true);
    expect(Math.abs(chaser.x - 600)).toBeLessThanOrEqual(20);
  });
});

describe("OverlayApp feeding, petting & fetch play", () => {
  it("opens snack tray to feed pet and triggers desktop toy fetch from floating quick menu", async () => {
    const feedSpy = vi.spyOn(api, "feedPet").mockResolvedValue({
      hunger: 100,
      happiness: 97,
      snacksEaten: 1,
      fetchesPlayed: 0,
      lastUpdatedUnix: 1000,
    });
    const throwSpy = vi.spyOn(api, "throwDesktopToy").mockResolvedValue({
      active: true,
      ownerInstanceId: "primary",
      mode: "toy",
      toyKind: "yarn",
      snackKind: null,
      phase: "flying",
      x: 520,
      y: 680,
      floorY: 700,
      homeX: 200,
      dpr: 1,
      rotation: 0,
      bounces: 0,
      canCatch: false,
      interactive: false,
    });
    const completeSpy = vi.spyOn(api, "completeToyFetch").mockResolvedValue({
      hunger: 96,
      happiness: 100,
      snacksEaten: 1,
      fetchesPlayed: 1,
      lastUpdatedUnix: 1010,
    });

    render(<OverlayApp />);
    const hoverZone = await screen.findByTestId("pet-hover-zone");
    fireEvent.mouseEnter(hoverZone);

    // Hover care bars & Feed button mount
    expect(await screen.findByTestId("pet-care-bars")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /Feed Pet/i }));
    expect(await screen.findByTestId("pet-snack-tray")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Feed Ramen/i }));
    await waitFor(() => expect(feedSpy).toHaveBeenCalledWith("primary", "ramen"));

    // Hover again and trigger Play Fetch
    fireEvent.mouseEnter(hoverZone);
    fireEvent.click(await screen.findByRole("button", { name: /Play Fetch/i }));
    await waitFor(() => expect(throwSpy).toHaveBeenCalledWith("primary", "yarn"));

    feedSpy.mockRestore();
    throwSpy.mockRestore();
    completeSpy.mockRestore();
  });

  it("single-clicking the pet sprite triggers tactile pat without opening menu", async () => {
    const patSpy = vi.spyOn(api, "patPet").mockResolvedValue({
      hunger: 85,
      happiness: 93,
      snacksEaten: 0,
      fetchesPlayed: 0,
      lastUpdatedUnix: 1020,
    });

    render(<OverlayApp />);
    const hitbox = await screen.findByTestId("pet-sprite-hitbox");
    fireEvent.mouseDown(hitbox, { button: 0 });
    await waitFor(() => expect(patSpy).toHaveBeenCalledWith("primary"), { timeout: 1000 });

    patSpy.mockRestore();
  });
});

describe("AiTab active model presets", () => {
  it("populates active non-deprecated Gemini and Anthropic model IDs when selected", async () => {
    const hasKeySpy = vi.spyOn(api, "hasAiApiKey").mockResolvedValue(false);
    const onSave = vi.fn().mockResolvedValue(undefined);
    render(<AiTab config={MOCK_CONFIG} onSave={onSave} />);
    await waitFor(() => expect(hasKeySpy).toHaveBeenCalledWith("ollama"));

    fireEvent.click(screen.getByRole("button", { name: /Google Gemini/i }));
    expect(await screen.findByDisplayValue("gemini-3.5-flash-lite")).toBeInTheDocument();
    await waitFor(() => expect(hasKeySpy).toHaveBeenCalledWith("gemini"));

    fireEvent.click(screen.getByRole("button", { name: /Anthropic Claude/i }));
    expect(await screen.findByDisplayValue("claude-haiku-5-5")).toBeInTheDocument();
    await waitFor(() => expect(hasKeySpy).toHaveBeenCalledWith("anthropic"));

    hasKeySpy.mockRestore();
  });
});

describe("OverlayApp & ToyOverlay stability regressions", () => {
  it("handles inverted desktop bounds and NaN inputs in stepPetPhysics without jitter or NaN output", () => {
    const invertedBounds: DesktopBounds = {
      minX: 300,
      maxX: 100, // intentionally inverted
      minY: 500,
      floorY: 200, // intentionally inverted
      scaleFactor: 0,
    };
    const body = createInitialPhysicsBody(Number.NaN, Number.NaN, false, () => 0.5);
    const res = stepPetPhysics(
      body,
      invertedBounds,
      { gravityEnabled: true, roamingEnabled: true, paused: false },
      Number.NaN,
      () => 0.5,
    );
    expect(Number.isFinite(res.body.x)).toBe(true);
    expect(Number.isFinite(res.body.y)).toBe(true);
    expect(res.body.x).toBe(300);
    expect(res.body.y).toBe(500);
  });

  it("opens Quick Chat on double-click without accidental delayed pat and closes cleanly on Escape", async () => {
    const patSpy = vi.spyOn(api, "patPet").mockResolvedValue({
      hunger: 85,
      happiness: 93,
      snacksEaten: 0,
      fetchesPlayed: 0,
      lastUpdatedUnix: 1020,
    });

    render(<OverlayApp />);
    const hitbox = await screen.findByTestId("pet-sprite-hitbox");
    fireEvent.mouseDown(hitbox, { button: 0 });
    fireEvent.doubleClick(hitbox);

    const chatBox = await screen.findByTestId("pet-quick-chat");
    expect(chatBox).toBeInTheDocument();

    // Wait past the 210ms single-click pat debounce to prove double-click suppressed patPet
    await new Promise((resolve) => setTimeout(resolve, 260));
    expect(patSpy).not.toHaveBeenCalled();

    const input = screen.getByPlaceholderText(/Rubber-duck a bug/i);
    fireEvent.keyDown(input, { key: "Escape" });
    await waitFor(() => {
      expect(screen.queryByTestId("pet-quick-chat")).not.toBeInTheDocument();
    });

    patSpy.mockRestore();
  });

  it("renders ToyOverlay pixel canvas and releases cleanly on blur/pointerup", async () => {
    const releaseSpy = vi.spyOn(api, "releaseDesktopToy").mockResolvedValue(undefined);
    window.location.hash = "#/toy?toy=ball";

    render(<ToyOverlay />);
    expect(await screen.findByTestId("desktop-toy-canvas")).toBeInTheDocument();

    fireEvent.pointerUp(window);
    fireEvent.blur(window);
    await waitFor(() => expect(releaseSpy).toHaveBeenCalledTimes(2));

    window.location.hash = "";
    releaseSpy.mockRestore();
  });
});

describe("WebView2 resource & GPU efficiency regressions", () => {
  it("deduplicates unchanged SpriteCanvas frames and stops timers on single-shot animations", async () => {
    const drawImage = vi.fn();
    const clearRect = vi.fn();
    const getCtxSpy = vi
      .spyOn(HTMLCanvasElement.prototype, "getContext")
      .mockImplementation(
        () =>
          ({
            clearRect,
            drawImage,
            imageSmoothingEnabled: true,
          }) as unknown as CanvasRenderingContext2D,
      );
    const readAssetSpy = vi
      .spyOn(api, "readPetAsset")
      .mockResolvedValue("/builtin-pets/vibe-cat-default/idle.png");

    const OriginalImage = globalThis.Image;
    class InstantMockImage {
      complete = true;
      naturalWidth = 256;
      onload: (() => void) | null = null;
      onerror: (() => void) | null = null;
      private _src = "";
      get src() {
        return this._src;
      }
      set src(val: string) {
        this._src = val;
        queueMicrotask(() => this.onload?.());
      }
    }
    vi.stubGlobal("Image", InstantMockImage as unknown as typeof Image);

    const mockManifest: PetManifest = {
      schemaVersion: 1,
      id: "vibe-cat-default",
      name: "Byte",
      author: "test",
      defaultScale: 2,
      personality: {
        systemPrompt: "",
        cannedResponses: { done: [], error: [], break: [], chat_fallback: [] },
      },
      states: {
        idle: {
          type: "spritesheet",
          file: "idle.png",
          frameWidth: 64,
          frameHeight: 64,
          frames: 4,
          fps: 2,
          loop: true,
        },
        celebrate: {
          type: "spritesheet",
          file: "celebrate.png",
          frameWidth: 64,
          frameHeight: 64,
          frames: 1,
          fps: 8,
          loop: false,
        },
      },
    };

    try {
      const { rerender, unmount } = render(
        <SpriteCanvas petId="vibe-cat-default" manifest={mockManifest} state="idle" />,
      );
      await waitFor(() => expect(drawImage).toHaveBeenCalledTimes(1));

      // Over 140ms of a 2 FPS (500ms/frame) animation, no 60Hz redundant redraws may happen
      await new Promise((resolve) => setTimeout(resolve, 140));
      expect(drawImage).toHaveBeenCalledTimes(1);

      // Single-frame non-looping state renders once and stops scheduling
      drawImage.mockClear();
      rerender(
        <SpriteCanvas petId="vibe-cat-default" manifest={mockManifest} state="celebrate" />,
      );
      await waitFor(() => expect(drawImage).toHaveBeenCalledTimes(1));
      await new Promise((resolve) => setTimeout(resolve, 140));
      expect(drawImage).toHaveBeenCalledTimes(1);

      unmount();
    } finally {
      vi.stubGlobal("Image", OriginalImage);
      getCtxSpy.mockRestore();
      readAssetSpy.mockRestore();
    }
  });

  it("hydrates cached background update info when lazy Control Hub reopens", async () => {
    const cfgSpy = vi.spyOn(api, "getConfig").mockResolvedValue(MOCK_CONFIG);
    const cachedSpy = vi.spyOn(api, "getCachedUpdateInfo").mockResolvedValue({
      currentVersion: "0.5.5",
      latestVersion: "0.5.6",
      updateAvailable: true,
      releaseUrl: "https://github.com/flyingsundaman/pet-for-vibecoder-sanity/releases/latest",
      releaseNotes: "Native Rust 60Hz gravity + Antigravity hooks",
      assetName: "VibePet_0.5.6_x64-setup.exe",
      downloadUrl: "https://example.invalid/setup.exe",
      assetSizeBytes: 1024,
      expectedSha256: null,
      canSelfInstall: true,
    });

    render(<HubApp />);
    expect(
      await screen.findByRole("button", { name: /Update v0\.5\.6/i }),
    ).toBeInTheDocument();

    cachedSpy.mockRestore();
    cfgSpy.mockRestore();
  });

  it("keeps airborne gravity active at 60Hz even when paused by hover/menu or Auto-Walk OFF", () => {
    const bounds: DesktopBounds = {
      minX: 0,
      maxX: 1600,
      minY: -200,
      floorY: 700,
      scaleFactor: 1,
    };
    const airborne = createInitialPhysicsBody(400, 120, false, () => 0.5);

    expect(
      shouldStepOverlayPhysics(
        airborne,
        bounds,
        { gravityEnabled: true, roamingEnabled: true, paused: true },
        "idle",
        false,
      ),
    ).toBe(true);
    expect(
      isFastPhysicsActive(airborne, bounds, { gravityEnabled: true }, "idle"),
    ).toBe(true);

    const groundedIdle = createInitialPhysicsBody(400, 700, true, () => 0.5);
    expect(
      shouldStepOverlayPhysics(
        groundedIdle,
        bounds,
        { gravityEnabled: true, roamingEnabled: true, paused: true },
        "idle",
        false,
      ),
    ).toBe(false);
    expect(
      shouldStepOverlayPhysics(
        groundedIdle,
        bounds,
        { gravityEnabled: true, roamingEnabled: false, paused: false },
        "idle",
        false,
      ),
    ).toBe(false);
    expect(
      isFastPhysicsActive(groundedIdle, bounds, { gravityEnabled: true }, "idle"),
    ).toBe(false);
  });
});

