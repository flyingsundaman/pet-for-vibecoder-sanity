import { useState } from "react";
import { ArrowRight, Check, Code2, Sparkles, Terminal } from "lucide-react";
import { SpriteCanvas } from "../overlay/SpriteCanvas";
import type { AppConfig, PetSummary } from "../types";

interface OnboardingWizardProps {
  config: AppConfig;
  pets: PetSummary[];
  onFinish: (updated: AppConfig) => Promise<void>;
  onInstallClaudeHooks: () => Promise<string>;
}

export function OnboardingWizard({
  config,
  pets,
  onFinish,
  onInstallClaudeHooks,
}: OnboardingWizardProps) {
  const [step, setStep] = useState<1 | 2 | 3>(1);
  const [draft, setDraft] = useState<AppConfig>(config);
  const [hookStatus, setHookStatus] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const activePet =
    pets.find((p) => p.id === draft.activePetId) ?? pets[0];

  const toggleRule = (id: string) => {
    setDraft((prev) => ({
      ...prev,
      rules: prev.rules.map((r) =>
        r.id === id ? { ...r, enabled: !r.enabled } : r,
      ),
    }));
  };

  const handleInstallHooks = async () => {
    try {
      const path = await onInstallClaudeHooks();
      setHookStatus(`Installed cleanly at ${path}`);
    } catch (err) {
      setHookStatus(`Error: ${String(err)}`);
    }
  };

  const handleComplete = async () => {
    setSaving(true);
    try {
      await onFinish({ ...draft, onboardingCompleted: true });
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-[#0e1017]/90 p-6 backdrop-blur-md">
      <div className="w-full max-w-2xl overflow-hidden rounded-2xl border border-[#2d3347] bg-[#151822] shadow-2xl">
        {/* Progress Header */}
        <div className="flex items-center justify-between border-b border-[#252a3b] px-6 py-4">
          <div>
            <p className="font-mono text-xs uppercase tracking-wider text-[#7be495]">
              Setup · Step {step} of 3
            </p>
            <h2 className="text-lg font-semibold text-white">
              {step === 1 && "Meet Your Desktop Companion"}
              {step === 2 && "Bind Your Coding Apps"}
              {step === 3 && "Connect AI Coding Agent Hooks"}
            </h2>
          </div>
          <div className="flex gap-1.5">
            {[1, 2, 3].map((n) => (
              <span
                key={n}
                className={`h-2 w-8 rounded-full transition ${
                  n <= step ? "bg-[#4fd180]" : "bg-[#252a3b]"
                }`}
              />
            ))}
          </div>
        </div>

        {/* Step Content */}
        <div className="p-6">
          {step === 1 && activePet && (
            <div className="flex flex-col items-center gap-5 sm:flex-row">
              <div className="flex h-44 w-44 shrink-0 flex-col items-center justify-center rounded-2xl border border-[#252a3b] bg-[#0e1017]">
                <SpriteCanvas
                  petId={activePet.id}
                  manifest={activePet.manifest}
                  state="coding"
                  scale={draft.petScale}
                />
              </div>
              <div className="flex-1 space-y-4">
                <p className="text-sm leading-relaxed text-[#b7c0d6]">
                  <strong className="text-white">{activePet.name}</strong> sits
                  quietly above your taskbar, reacts to your IDE and coding
                  agents, and nudges you to hydrate before burnout hits. You can
                  swap or import custom{" "}
                  <code className="rounded bg-[#252a3b] px-1.5 py-0.5 font-mono text-xs text-[#7be495]">
                    .petpack
                  </code>{" "}
                  sprites anytime in Pet Studio.
                </p>
                <div>
                  <label className="mb-1.5 flex justify-between text-xs text-[#9aa3ba]">
                    <span>Pet Size Scale</span>
                    <span className="font-mono text-[#7be495]">
                      {draft.petScale.toFixed(1)}x
                    </span>
                  </label>
                  <input
                    type="range"
                    min={1}
                    max={3}
                    step={0.25}
                    value={draft.petScale}
                    onChange={(e) =>
                      setDraft((prev) => ({
                        ...prev,
                        petScale: Number(e.target.value),
                      }))
                    }
                    className="w-full accent-[#4fd180]"
                  />
                </div>
              </div>
            </div>
          )}

          {step === 2 && (
            <div className="space-y-3">
              <p className="text-sm text-[#b7c0d6]">
                Pick which apps put your pet into{" "}
                <span className="font-mono text-[#6ee2f5]">coding</span> mode
                and track your focus streak. Password managers &amp; Incognito
                windows are blacklisted by default for privacy.
              </p>
              <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
                {draft.rules.map((rule) => (
                  <button
                    key={rule.id}
                    type="button"
                    onClick={() => toggleRule(rule.id)}
                    className={`flex items-center justify-between rounded-xl border p-3 text-left transition ${
                      rule.enabled
                        ? "border-[#4fd180]/60 bg-[#4fd180]/10 text-white"
                        : "border-[#252a3b] bg-[#0e1017] text-[#848ea6]"
                    }`}
                  >
                    <div className="flex items-center gap-2.5">
                      <Code2 className="h-4 w-4 text-[#7be495]" />
                      <div>
                        <div className="text-sm font-medium">{rule.name}</div>
                        <div className="font-mono text-[11px] opacity-75">
                          {rule.match.processName}
                        </div>
                      </div>
                    </div>
                    <span
                      className={`flex h-5 w-5 items-center justify-center rounded-md border ${
                        rule.enabled
                          ? "border-[#4fd180] bg-[#4fd180] text-[#0e1017]"
                          : "border-[#333950]"
                      }`}
                    >
                      {rule.enabled && <Check className="h-3.5 w-3.5" />}
                    </span>
                  </button>
                ))}
              </div>
            </div>
          )}

          {step === 3 && (
            <div className="space-y-4">
              <p className="text-sm leading-relaxed text-[#b7c0d6]">
                VibePet runs a loopback webhook on{" "}
                <code className="rounded bg-[#252a3b] px-1.5 py-0.5 font-mono text-xs text-[#6ee2f5]">
                  127.0.0.1:{draft.webhook.port}
                </code>{" "}
                so Claude Code or CLI build scripts can wake your pet up when an
                agent finishes or needs approval. Zero cloud account required.
              </p>

              <div className="rounded-xl border border-[#252a3b] bg-[#0e1017] p-4">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div className="flex items-center gap-2.5">
                    <Terminal className="h-5 w-5 text-[#7be495]" />
                    <div>
                      <div className="text-sm font-medium text-white">
                        Claude Code 1-Click Hooks
                      </div>
                      <div className="text-xs text-[#848ea6]">
                        Safely merges into ~/.claude/settings.json
                      </div>
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={handleInstallHooks}
                    className="rounded-lg border border-[#4fd180]/60 bg-[#4fd180]/15 px-3.5 py-2 text-xs font-medium text-[#7be495] transition hover:bg-[#4fd180]/25"
                  >
                    Install Claude Hooks
                  </button>
                </div>
                {hookStatus && (
                  <p className="mt-2.5 font-mono text-xs text-[#7be495]">
                    {hookStatus}
                  </p>
                )}
              </div>

              <div className="flex items-center gap-2.5 rounded-xl border border-[#252a3b] bg-[#1c202e]/60 p-3 text-xs text-[#b7c0d6]">
                <Sparkles className="h-4 w-4 shrink-0 text-[#f6c967]" />
                <span>
                  Want interactive AI rubber-duck chat? Configure Ollama (free
                  local) or your OpenAI / Anthropic / Gemini key in the{" "}
                  <strong className="text-white">AI Pet</strong> tab anytime.
                </span>
              </div>
            </div>
          )}
        </div>

        {/* Footer Actions */}
        <div className="flex items-center justify-between border-t border-[#252a3b] px-6 py-4">
          <button
            type="button"
            onClick={() => (step > 1 ? setStep((s) => (s - 1) as 1 | 2 | 3) : handleComplete())}
            className="text-xs text-[#848ea6] transition hover:text-white"
          >
            {step === 1 ? "Skip wizard" : "Back"}
          </button>

          {step < 3 ? (
            <button
              type="button"
              onClick={() => setStep((s) => (s + 1) as 1 | 2 | 3)}
              className="flex items-center gap-1.5 rounded-lg bg-[#4fd180] px-4 py-2 text-sm font-semibold text-[#0e1017] transition hover:bg-[#7be495]"
            >
              Next
              <ArrowRight className="h-4 w-4" />
            </button>
          ) : (
            <button
              type="button"
              disabled={saving}
              onClick={handleComplete}
              className="flex items-center gap-1.5 rounded-lg bg-[#4fd180] px-5 py-2 text-sm font-semibold text-[#0e1017] transition hover:bg-[#7be495] disabled:opacity-50"
            >
              {saving ? "Launching..." : "Launch VibePet"}
              <Check className="h-4 w-4" />
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
