import { useEffect, useState } from "react";
import { Bot, CheckCircle2, KeyRound, ShieldCheck, Zap } from "lucide-react";
import { api } from "../lib/tauriApi";
import type { AiProvider, AppConfig } from "../types";

interface AiTabProps {
  config: AppConfig;
  onSave: (next: AppConfig) => Promise<void>;
}

const PROVIDER_PRESETS: Record<
  AiProvider,
  { label: string; desc: string; baseUrl: string; model: string; needsKey: boolean }
> = {
  ollama: {
    label: "Ollama / LM Studio (Local)",
    desc: "100% private, zero API cost, runs locally",
    baseUrl: "http://localhost:11434",
    model: "llama3.2",
    needsKey: false,
  },
  openai_compatible: {
    label: "OpenAI-Compatible",
    desc: "OpenAI, OpenRouter, Groq, DeepSeek, or custom endpoint",
    baseUrl: "https://api.openai.com/v1",
    model: "gpt-4o-mini",
    needsKey: true,
  },
  anthropic: {
    label: "Anthropic Claude",
    desc: "Direct Anthropic Messages API (Claude Haiku 5.5)",
    baseUrl: "https://api.anthropic.com",
    model: "claude-haiku-5-5",
    needsKey: true,
  },
  gemini: {
    label: "Google Gemini",
    desc: "Fast Gemini Flash-Lite (Free Tier) & Gemini 3/4 models",
    baseUrl: "https://generativelanguage.googleapis.com",
    model: "gemini-3.5-flash-lite",
    needsKey: true,
  },
};

export function AiTab({ config, onSave }: AiTabProps) {
  const [draftAi, setDraftAi] = useState(config.ai);
  const [apiKeyInput, setApiKeyInput] = useState("");
  const [hasKey, setHasKey] = useState(false);
  const [testResult, setTestResult] = useState<string | null>(null);
  const [testing, setTesting] = useState(false);
  const [savedNotice, setSavedNotice] = useState(false);

  useEffect(() => {
    setDraftAi(config.ai);
  }, [config.ai]);

  useEffect(() => {
    api.hasAiApiKey(draftAi.provider).then(setHasKey);
  }, [draftAi.provider]);

  const selectProvider = (provider: AiProvider) => {
    const preset = PROVIDER_PRESETS[provider];
    setDraftAi((prev) => ({
      ...prev,
      provider,
      baseUrl: preset.baseUrl,
      model: preset.model,
    }));
  };

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      if (apiKeyInput.trim()) {
        await api.setAiApiKey(draftAi.provider, apiKeyInput.trim());
        setApiKeyInput("");
        setHasKey(true);
      }
      await onSave({ ...config, ai: draftAi });
      setSavedNotice(true);
      setTimeout(() => setSavedNotice(false), 2000);
    } catch (err) {
      setTestResult(`Error: ${String(err)}`);
    }
  };

  const handleTest = async () => {
    setTesting(true);
    setTestResult(null);
    try {
      await onSave({ ...config, ai: draftAi });
      if (apiKeyInput.trim()) {
        await api.setAiApiKey(draftAi.provider, apiKeyInput.trim());
        setApiKeyInput("");
        setHasKey(true);
      }
      const reply = await api.testAiConnection();
      setTestResult(`Success: ${reply}`);
    } catch (err) {
      setTestResult(`Error: ${String(err)}`);
    } finally {
      setTesting(false);
    }
  };

  const preset = PROVIDER_PRESETS[draftAi.provider];

  return (
    <form onSubmit={handleSave} className="space-y-6">
      {/* Master Switch + Privacy Guarantee */}
      <section className="rounded-2xl border border-[#252a3b] bg-[#151822] p-5">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div className="flex items-center gap-3">
            <Bot className="h-5 w-5 text-[#7be495]" />
            <div>
              <h3 className="text-sm font-semibold text-white">
                Interactive AI Companion (BYOK + Local LLM)
              </h3>
              <p className="text-xs text-[#848ea6]">
                When disabled or unconfigured, VibePet automatically uses
                zero-token canned rubber-duck replies.
              </p>
            </div>
          </div>
          <label className="flex cursor-pointer items-center gap-2 text-xs font-medium text-white">
            <input
              type="checkbox"
              checked={draftAi.enabled}
              onChange={(e) =>
                setDraftAi((prev) => ({ ...prev, enabled: e.target.checked }))
              }
              className="h-4 w-4 accent-[#4fd180]"
            />
            Enable AI Responses
          </label>
        </div>

        <div className="mt-4 flex items-center gap-2 rounded-xl border border-[#252a3b] bg-[#0e1017] px-3.5 py-2.5 text-xs text-[#b7c0d6]">
          <ShieldCheck className="h-4 w-4 shrink-0 text-[#7be495]" />
          <span>
            <strong>Text-only privacy scope:</strong> VibePet never takes
            screenshots. It only sends your chat message, non-blacklisted active
            app name, and latest webhook event.
          </span>
        </div>
      </section>

      {/* Provider Selector */}
      <section className="rounded-2xl border border-[#252a3b] bg-[#151822] p-5">
        <h3 className="mb-3 text-sm font-semibold text-white">Provider</h3>
        <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
          {(Object.keys(PROVIDER_PRESETS) as AiProvider[]).map((key) => {
            const p = PROVIDER_PRESETS[key];
            const active = draftAi.provider === key;
            return (
              <button
                key={key}
                type="button"
                onClick={() => selectProvider(key)}
                className={`rounded-xl border p-3.5 text-left transition ${
                  active
                    ? "border-[#7be495] bg-[#4fd180]/10"
                    : "border-[#252a3b] bg-[#0e1017] hover:border-[#333950]"
                }`}
              >
                <div className="text-sm font-medium text-white">{p.label}</div>
                <div className="mt-0.5 text-xs text-[#848ea6]">{p.desc}</div>
              </button>
            );
          })}
        </div>

        <div className="mt-4 grid grid-cols-1 gap-3 sm:grid-cols-2">
          <div>
            <label className="mb-1 block text-xs text-[#9aa3ba]">Base URL</label>
            <input
              value={draftAi.baseUrl}
              onChange={(e) =>
                setDraftAi((prev) => ({ ...prev, baseUrl: e.target.value }))
              }
              className="w-full rounded-lg border border-[#2d3347] bg-[#0e1017] px-3 py-2 font-mono text-xs text-white focus:border-[#7be495] focus:outline-none"
            />
          </div>
          <div>
            <label className="mb-1 block text-xs text-[#9aa3ba]">Model ID</label>
            <input
              value={draftAi.model}
              onChange={(e) =>
                setDraftAi((prev) => ({ ...prev, model: e.target.value }))
              }
              className="w-full rounded-lg border border-[#2d3347] bg-[#0e1017] px-3 py-2 font-mono text-xs text-white focus:border-[#7be495] focus:outline-none"
            />
          </div>
        </div>

        {preset.needsKey && (
          <div className="mt-4">
            <div className="mb-1 flex items-center justify-between">
              <label className="flex items-center gap-1.5 text-xs text-[#9aa3ba]">
                <KeyRound className="h-3.5 w-3.5 text-[#f6c967]" />
                API Key (stored in Windows Credential Manager, never plaintext)
              </label>
              {hasKey && (
                <span className="flex items-center gap-1 font-mono text-[11px] text-[#7be495]">
                  <CheckCircle2 className="h-3.5 w-3.5" />
                  Stored securely
                </span>
              )}
            </div>
            <input
              type="password"
              value={apiKeyInput}
              onChange={(e) => setApiKeyInput(e.target.value)}
              placeholder={
                hasKey
                  ? "•••••••••••• (leave empty to keep existing key)"
                  : "Paste your API key..."
              }
              className="w-full rounded-lg border border-[#2d3347] bg-[#0e1017] px-3 py-2 font-mono text-xs text-white placeholder-[#68718a] focus:border-[#7be495] focus:outline-none"
            />
          </div>
        )}
      </section>

      {/* Guardrails & Persona Override */}
      <section className="rounded-2xl border border-[#252a3b] bg-[#151822] p-5 space-y-4">
        <h3 className="text-sm font-semibold text-white">
          Token Guardrails &amp; Persona
        </h3>

        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <div>
            <label className="mb-1 flex justify-between text-xs text-[#9aa3ba]">
              <span>Max AI Requests / Hour</span>
              <span className="font-mono text-[#7be495]">
                {draftAi.maxRequestsPerHour} req/h
              </span>
            </label>
            <input
              type="range"
              min={5}
              max={120}
              step={5}
              value={draftAi.maxRequestsPerHour}
              onChange={(e) =>
                setDraftAi((prev) => ({
                  ...prev,
                  maxRequestsPerHour: Number(e.target.value),
                }))
              }
              className="w-full accent-[#4fd180]"
            />
          </div>
          <div>
            <label className="mb-1 flex justify-between text-xs text-[#9aa3ba]">
              <span>Proactive Comment Cooldown</span>
              <span className="font-mono text-[#6ee2f5]">
                {Math.round(draftAi.proactiveCooldownSecs / 60)} min
              </span>
            </label>
            <input
              type="range"
              min={60}
              max={1800}
              step={60}
              value={draftAi.proactiveCooldownSecs}
              onChange={(e) =>
                setDraftAi((prev) => ({
                  ...prev,
                  proactiveCooldownSecs: Number(e.target.value),
                }))
              }
              className="w-full accent-[#6ee2f5]"
            />
          </div>
        </div>

        <div>
          <label className="mb-1 block text-xs text-[#9aa3ba]">
            Custom Personality Override (optional — overrides active pet&apos;s default prompt)
          </label>
          <textarea
            rows={3}
            value={draftAi.customSystemPrompt ?? ""}
            onChange={(e) =>
              setDraftAi((prev) => ({
                ...prev,
                customSystemPrompt: e.target.value.trim() ? e.target.value : null,
              }))
            }
            placeholder="e.g. You are a deadpan sarcastic rubber duck who gives razor-sharp debugging hints in 1 sentence."
            className="w-full rounded-lg border border-[#2d3347] bg-[#0e1017] p-2.5 text-xs text-white placeholder-[#68718a] focus:border-[#7be495] focus:outline-none"
          />
        </div>

        <div className="flex flex-wrap items-center justify-between gap-3 pt-1">
          <button
            type="button"
            disabled={testing}
            onClick={handleTest}
            className="flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded-lg border border-[#333950] bg-[#0e1017] px-3.5 py-2 text-xs text-[#6ee2f5] hover:border-[#6ee2f5] disabled:opacity-50"
          >
            <Zap className="h-3.5 w-3.5 shrink-0" />
            {testing ? "Testing..." : "Test Connection"}
          </button>

          <button
            type="submit"
            className="shrink-0 whitespace-nowrap rounded-lg bg-[#4fd180] px-5 py-2 text-xs font-semibold text-[#0e1017] transition hover:bg-[#7be495]"
          >
            {savedNotice ? "Saved!" : "Save AI Settings"}
          </button>
        </div>

        {testResult && (
          <div
            className={`rounded-xl border px-3.5 py-2.5 font-mono text-xs break-words ${
              testResult.startsWith("Error:")
                ? "border-[#f46b7d]/40 bg-[#f46b7d]/10 text-[#f46b7d]"
                : "border-[#4fd180]/40 bg-[#4fd180]/10 text-[#7be495]"
            }`}
          >
            {testResult}
          </div>
        )}
      </section>
    </form>
  );
}
