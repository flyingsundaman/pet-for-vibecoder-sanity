import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { computeSpriteSlice, formatStreakDuration } from "../lib/spriteMath";
import { BindingsTab } from "../hub/BindingsTab";
import type { AppConfig } from "../types";

const MOCK_CONFIG: AppConfig = {
  onboardingCompleted: true,
  activePetId: "vibe-cat-default",
  petScale: 2,
  overlayVisible: true,
  hotkey: "CommandOrControl+Shift+P",
  launchAtLogin: false,
  rules: [
    {
      id: "rule-vscode",
      name: "VS Code",
      enabled: true,
      isCodingApp: true,
      match: { processName: "Code.exe", titleContains: null },
      action: { state: "coding", bubbleText: null, sfx: null },
      priority: 20,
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
