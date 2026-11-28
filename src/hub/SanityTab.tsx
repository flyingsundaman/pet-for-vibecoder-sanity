import { Bell, HeartPulse, Moon, Power, RotateCcw, Volume2 } from "lucide-react";
import { playGentleChime } from "../lib/sound";
import { formatStreakDuration } from "../lib/spriteMath";
import { api } from "../lib/tauriApi";
import type { AppConfig, PetRuntimeStatus } from "../types";

interface SanityTabProps {
  config: AppConfig;
  status: PetRuntimeStatus;
  onSave: (next: AppConfig) => Promise<void>;
}

export function SanityTab({ config, status, onSave }: SanityTabProps) {
  const updateSanity = (patch: Partial<AppConfig["sanity"]>) =>
    onSave({ ...config, sanity: { ...config.sanity, ...patch } });

  const progressPct = Math.min(
    100,
    Math.round(
      (status.codingStreakSecs / Math.max(60, config.sanity.breakIntervalMins * 60)) *
        100,
    ),
  );

  return (
    <div className="space-y-6">
      {/* Live Focus Streak Card */}
      <section className="rounded-2xl border border-[#252a3b] bg-[#151822] p-5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <HeartPulse className="h-5 w-5 text-[#7be495]" />
            <div>
              <h3 className="text-sm font-semibold text-white">
                Current Coding Streak
              </h3>
              <p className="text-xs text-[#848ea6]">
                Tracks continuous focus inside your bound coding apps.
              </p>
            </div>
          </div>
          <div className="flex items-center gap-3">
            <span className="font-mono text-lg font-bold text-[#7be495]">
              {formatStreakDuration(status.codingStreakSecs)}
            </span>
            <button
              type="button"
              onClick={() => api.resetCodingStreak()}
              className="flex items-center gap-1 rounded-lg border border-[#333950] px-2.5 py-1.5 text-xs text-[#b7c0d6] hover:text-white"
            >
              <RotateCcw className="h-3.5 w-3.5" />
              I took a break
            </button>
          </div>
        </div>

        <div className="mt-4 h-2 w-full overflow-hidden rounded-full bg-[#0e1017]">
          <div
            className="h-full rounded-full bg-gradient-to-r from-[#4fd180] to-[#6ee2f5] transition-all"
            style={{ width: `${progressPct}%` }}
          />
        </div>
        <div className="mt-1.5 flex justify-between font-mono text-[11px] text-[#848ea6]">
          <span>0m</span>
          <span>Next break nudge at {config.sanity.breakIntervalMins}m</span>
        </div>
      </section>

      {/* Break & Hydration Cadence */}
      <section className="rounded-2xl border border-[#252a3b] bg-[#151822] p-5 space-y-4">
        <h3 className="text-sm font-semibold text-white">
          Anti-Burnout &amp; Break Cadence
        </h3>

        <div className="grid grid-cols-1 gap-5 sm:grid-cols-2">
          <div>
            <label className="mb-1 flex justify-between text-xs text-[#9aa3ba]">
              <span>Break / Hydration Nudge Interval</span>
              <span className="font-mono text-[#7be495]">
                {config.sanity.breakIntervalMins} min
              </span>
            </label>
            <input
              type="range"
              min={15}
              max={120}
              step={5}
              value={config.sanity.breakIntervalMins}
              onChange={(e) =>
                updateSanity({ breakIntervalMins: Number(e.target.value) })
              }
              className="w-full accent-[#4fd180]"
            />
          </div>

          <div>
            <label className="mb-1 flex justify-between text-xs text-[#9aa3ba]">
              <span>Auto-Reset Streak After Stepping Away</span>
              <span className="font-mono text-[#6ee2f5]">
                {config.sanity.breakResetIdleMins} min
              </span>
            </label>
            <input
              type="range"
              min={1}
              max={20}
              step={1}
              value={config.sanity.breakResetIdleMins}
              onChange={(e) =>
                updateSanity({ breakResetIdleMins: Number(e.target.value) })
              }
              className="w-full accent-[#6ee2f5]"
            />
          </div>
        </div>
      </section>

      {/* Flow Protection (DND) & Alerts */}
      <section className="rounded-2xl border border-[#252a3b] bg-[#151822] p-5 space-y-3">
        <h3 className="mb-2 text-sm font-semibold text-white">
          Flow Protection &amp; Subtle Audio
        </h3>

        <ToggleRow
          icon={<Moon className="h-4 w-4 text-[#f46b7d]" />}
          title="Do Not Disturb (Manual)"
          desc="Puts your pet to sleep and mutes all nudges & webhook chimes."
          checked={config.sanity.dndManual}
          onChange={(v) => updateSanity({ dndManual: v })}
        />

        <ToggleRow
          icon={<Moon className="h-4 w-4 text-[#f6c967]" />}
          title="Auto-Quiet in Fullscreen / Presentations"
          desc="Uses Win32 notification state to stay completely silent during games or calls."
          checked={config.sanity.autoQuietFullscreen}
          onChange={(v) => updateSanity({ autoQuietFullscreen: v })}
        />

        <ToggleRow
          icon={<Bell className="h-4 w-4 text-[#6ee2f5]" />}
          title="AI Coding Agent Status Alerts"
          desc="Show bubble & animation when Claude Code or CLI fires done/error/needs_approval."
          checked={config.sanity.agentAlertsEnabled}
          onChange={(v) => updateSanity({ agentAlertsEnabled: v })}
        />

        <ToggleRow
          icon={<Volume2 className="h-4 w-4 text-[#7be495]" />}
          title="Gentle Web Audio Chime"
          desc="Soft synthesized chime when agents finish or require approval."
          checked={config.sanity.soundEnabled}
          onChange={(v) => updateSanity({ soundEnabled: v })}
        />

        {config.sanity.soundEnabled && (
          <div className="flex items-center gap-3 rounded-xl border border-[#252a3b] bg-[#0e1017] px-4 py-3">
            <span className="text-xs text-[#9aa3ba]">Volume</span>
            <input
              type="range"
              min={0.1}
              max={1}
              step={0.05}
              value={config.sanity.soundVolume}
              onChange={(e) =>
                updateSanity({ soundVolume: Number(e.target.value) })
              }
              className="flex-1 accent-[#4fd180]"
            />
            <button
              type="button"
              onClick={() => playGentleChime("done", config.sanity.soundVolume)}
              className="rounded-lg border border-[#333950] px-3 py-1 text-xs text-[#dce3f2] hover:border-[#7be495]"
            >
              Test Chime
            </button>
          </div>
        )}

        <ToggleRow
          icon={<Power className="h-4 w-4 text-[#7be495]" />}
          title="Launch VibePet at Windows Login"
          desc="Starts quietly in your system tray when you boot up."
          checked={config.launchAtLogin}
          onChange={(v) => onSave({ ...config, launchAtLogin: v })}
        />
      </section>
    </div>
  );
}

function ToggleRow({
  icon,
  title,
  desc,
  checked,
  onChange,
}: {
  icon: React.ReactNode;
  title: string;
  desc: string;
  checked: boolean;
  onChange: (val: boolean) => void;
}) {
  return (
    <label className="flex cursor-pointer items-center justify-between gap-4 rounded-xl border border-[#252a3b] bg-[#0e1017] px-4 py-3">
      <div className="flex items-center gap-3">
        {icon}
        <div>
          <div className="text-sm font-medium text-white">{title}</div>
          <div className="text-xs text-[#848ea6]">{desc}</div>
        </div>
      </div>
      <input
        type="checkbox"
        checked={checked}
        onChange={(e) => onChange(e.target.checked)}
        className="h-4 w-4 accent-[#4fd180]"
      />
    </label>
  );
}
