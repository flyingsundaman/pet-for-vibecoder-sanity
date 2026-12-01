import { useEffect, useState } from "react";
import { ArrowRight, Check, Code2, Link2, Sparkles } from "lucide-react";
import { api } from "../lib/tauriApi";
import { SpriteCanvas } from "../overlay/SpriteCanvas";
import type { AppConfig, IntegrationStatus, PetSummary } from "../types";

interface OnboardingWizardProps {
  config: AppConfig;
  pets: PetSummary[];
  onFinish: (updated: AppConfig) => Promise<void>;
}

export function OnboardingWizard({
  config,
  pets,
  onFinish,
}: OnboardingWizardProps) {
  const [step, setStep] = useState<1 | 2 | 3>(1);
  const [draft, setDraft] = useState<AppConfig>(config);
  const [integrations, setIntegrations] = useState<IntegrationStatus[]>([]);
  const [hookStatus, setHookStatus] = useState<string | null>(null);
  const [connecting, setConnecting] = useState(false);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    api.detectIntegrations().then(setIntegrations);
  }, []);

  // Keep any auto-added rules from Step 3 1-click Connect synced without losing user Step 2 toggles
  useEffect(() => {
    setDraft((prev) => {
      const existingIds = new Set(prev.rules.map((r) => r.id));
      const added = config.rules.filter((r) => !existingIds.has(r.id));
      if (added.length === 0) return prev;
      return { ...prev, rules: [...added, ...prev.rules] };
    });
  }, [config.rules]);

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

  const handleConnectAll = async () => {
    setConnecting(true);
    try {
      const results = await api.connectAllDetected();
      setHookStatus(
        results.length > 0
          ? `Connected ${results.length} tool(s): ${results.map((r) => r.id).join(", ")}`
          : "No tool configs found yet — click any tool below to pre-connect it.",
      );
      setIntegrations(await api.detectIntegrations());
    } catch (err) {
      setHookStatus(`Error: ${String(err)}`);
    } finally {
      setConnecting(false);
    }
  };

  const handleToggleSingle = async (item: IntegrationStatus) => {
    setConnecting(true);
    try {
      const res = item.connected
        ? await api.disconnectIntegration(item.id)
        : await api.connectIntegration(item.id);
      setHookStatus(res.message);
      setIntegrations(await api.detectIntegrations());
    } catch (err) {
      setHookStatus(`Error: ${String(err)}`);
    } finally {
      setConnecting(false);
    }
  };

  const handleComplete = async () => {
    setSaving(true);
    try {
      const existingIds = new Set(draft.rules.map((r) => r.id));
      const mergedRules = [
        ...config.rules.filter((r) => !existingIds.has(r.id)),
        ...draft.rules,
      ];
      await onFinish({ ...draft, rules: mergedRules, onboardingCompleted: true });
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
              {step === 3 && "1-Click Connect AI Agents (Antigravity, Codex, Claude...)"}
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
            <div className="space-y-4">
              <p className="text-xs leading-relaxed text-[#b7c0d6]">
                Pick your starter companion below (you can spawn{" "}
                <strong className="text-white">up to 6 pets at once</strong> and
                assign each one to Antigravity, Codex, Claude Code, or import custom{" "}
                <code className="rounded bg-[#252a3b] px-1.5 py-0.5 font-mono text-[#7be495]">
                  .petpack
                </code>{" "}
                pets anytime in Pet Studio).
              </p>
              <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-4">
                {pets.slice(0, 4).map((pet) => {
                  const chosen = draft.activePetId === pet.id;
                  return (
                    <button
                      key={pet.id}
                      type="button"
                      onClick={() =>
                        setDraft((prev) => ({
                          ...prev,
                          activePetId: pet.id,
                          activePets: (prev.activePets?.length
                            ? prev.activePets
                            : [
                                {
                                  instanceId: "primary",
                                  petId: pet.id,
                                  label: `${pet.name.split(" ")[0]} (All)`,
                                  scale: prev.petScale,
                                  boundSource: "all",
                                  enabled: true,
                                },
                              ]
                          ).map((s) =>
                            s.instanceId === "primary"
                              ? { ...s, petId: pet.id, label: `${pet.name.split(" ")[0]} (All)` }
                              : s,
                          ),
                        }))
                      }
                      className={`flex flex-col items-center rounded-xl border p-3 transition ${
                        chosen
                          ? "border-[#4fd180] bg-[#4fd180]/10 text-white"
                          : "border-[#252a3b] bg-[#0e1017] text-[#9aa3ba] hover:border-[#333950]"
                      }`}
                    >
                      <SpriteCanvas
                        petId={pet.id}
                        manifest={pet.manifest}
                        state={chosen ? "coding" : "idle"}
                        scale={1.2}
                      />
                      <span className="mt-2 truncate text-xs font-semibold">
                        {pet.name.split(" ")[0]}
                      </span>
                    </button>
                  );
                })}
              </div>
              <div>
                <label className="mb-1 flex justify-between text-xs text-[#9aa3ba]">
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
                  onChange={(e) => {
                    const sc = Number(e.target.value);
                    setDraft((prev) => ({
                      ...prev,
                      petScale: sc,
                      activePets: (prev.activePets ?? []).map((s) =>
                        s.instanceId === "primary" ? { ...s, scale: sc } : s,
                      ),
                    }));
                  }}
                  className="w-full accent-[#4fd180]"
                />
              </div>
            </div>
          )}

          {step === 2 && (
            <div className="space-y-3">
              <p className="text-sm text-[#b7c0d6]">
                Choose apps that put {activePet?.name.split(" ")[0] ?? "your pet"} in{" "}
                <span className="font-mono text-[#6ee2f5]">coding</span> mode.
                You can also use the 3-second{" "}
                <strong className="text-white">Pick Active Window</strong>{" "}
                tool later to bind any custom app.
              </p>
              <div className="grid max-h-60 grid-cols-1 gap-2 overflow-y-auto sm:grid-cols-2">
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
                    <div className="flex items-center gap-2.5 min-w-0">
                      <Code2 className="h-4 w-4 shrink-0 text-[#7be495]" />
                      <div className="min-w-0">
                        <div className="truncate text-sm font-medium">{rule.name}</div>
                        <div className="truncate font-mono text-[11px] opacity-75">
                          {rule.match.processName}
                          {rule.match.titleContains ? ` · ${rule.match.titleContains}` : ""}
                        </div>
                      </div>
                    </div>
                    <span
                      className={`flex h-5 w-5 shrink-0 items-center justify-center rounded-md border ${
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
            <div className="space-y-3.5">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <p className="text-xs leading-relaxed text-[#b7c0d6]">
                  Connect your installed AI coding tools in 1 click so{" "}
                  {activePet?.name.split(" ")[0] ?? "your pet"} reacts live when
                  agents think, finish, or ask approval:
                </p>
                <button
                  type="button"
                  disabled={connecting}
                  onClick={handleConnectAll}
                  className="flex items-center gap-1.5 rounded-lg bg-[#4fd180] px-3.5 py-1.5 text-xs font-semibold text-[#0e1017] hover:bg-[#7be495] disabled:opacity-60"
                >
                  <Link2 className="h-3.5 w-3.5" />
                  Connect All Detected
                </button>
              </div>

              {hookStatus && (
                <p className="rounded-lg bg-[#4fd180]/10 px-3 py-2 font-mono text-xs text-[#7be495]">
                  {hookStatus}
                </p>
              )}

              <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                {integrations.map((item) => (
                  <button
                    key={item.id}
                    type="button"
                    disabled={connecting}
                    onClick={() => handleToggleSingle(item)}
                    className={`flex items-center justify-between rounded-xl border p-3 text-left transition ${
                      item.connected
                        ? "border-[#4fd180]/60 bg-[#4fd180]/10 text-white"
                        : "border-[#252a3b] bg-[#0e1017] text-[#dce3f2] hover:border-[#333950]"
                    }`}
                  >
                    <div className="min-w-0">
                      <div className="truncate text-xs font-semibold">{item.name}</div>
                      <div className="font-mono text-[10px] text-[#848ea6]">
                        {item.connected
                          ? "Connected"
                          : item.detected
                            ? "Detected · click to connect"
                            : "Click to pre-connect"}
                      </div>
                    </div>
                    <span
                      className={`ml-2 flex h-5 w-5 shrink-0 items-center justify-center rounded-md border ${
                        item.connected
                          ? "border-[#4fd180] bg-[#4fd180] text-[#0e1017]"
                          : "border-[#333950]"
                      }`}
                    >
                      {item.connected && <Check className="h-3.5 w-3.5" />}
                    </span>
                  </button>
                ))}
              </div>

              <div className="flex items-center gap-2 rounded-xl border border-[#252a3b] bg-[#1c202e]/60 p-2.5 text-xs text-[#b7c0d6]">
                <Sparkles className="h-4 w-4 shrink-0 text-[#f6c967]" />
                <span>
                  Custom agents (OpenCode, Aider, scripts) &amp; BYOK/Ollama AI
                  chat can be added anytime in Control Hub.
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
