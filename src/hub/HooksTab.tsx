import { useEffect, useState } from "react";
import { Check, Copy, Play, Terminal, Webhook } from "lucide-react";
import { api } from "../lib/tauriApi";
import type { AppConfig, HookPresets, WebhookEventKind } from "../types";

interface HooksTabProps {
  config: AppConfig;
  onSave: (next: AppConfig) => Promise<void>;
}

export function HooksTab({ config, onSave }: HooksTabProps) {
  const [presets, setPresets] = useState<HookPresets | null>(null);
  const [tokenInput, setTokenInput] = useState(config.webhook.authToken ?? "");
  const [installMsg, setInstallMsg] = useState<string | null>(null);
  const [copiedKey, setCopiedKey] = useState<string | null>(null);

  useEffect(() => {
    api.getHookPresets().then(setPresets);
  }, [config.webhook.port, config.webhook.authToken]);

  const handleSaveToken = async (e: React.FormEvent) => {
    e.preventDefault();
    await onSave({
      ...config,
      webhook: {
        ...config.webhook,
        authToken: tokenInput.trim() ? tokenInput.trim() : null,
      },
    });
  };

  const handleInstallClaude = async () => {
    try {
      const path = await api.installClaudeHooks();
      setInstallMsg(`Successfully patched ${path}`);
    } catch (err) {
      setInstallMsg(`Install failed: ${String(err)}`);
    }
  };

  const handleCopy = async (key: string, text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopiedKey(key);
      setTimeout(() => setCopiedKey(null), 1800);
    } catch {
      // Clipboard may be unavailable in headless tests
    }
  };

  const fireTest = (event: WebhookEventKind, message: string) => {
    api.triggerTestWebhook({
      source: "vibepet-tester",
      event,
      message,
    });
  };

  return (
    <div className="space-y-6">
      {/* Endpoint & Interactive Tester */}
      <section className="rounded-2xl border border-[#252a3b] bg-[#151822] p-5">
        <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <Webhook className="h-5 w-5 text-[#7be495]" />
            <div>
              <h3 className="text-sm font-semibold text-white">
                Local Agent Webhook Server
              </h3>
              <p className="font-mono text-xs text-[#6ee2f5]">
                POST {presets?.endpointUrl ?? `http://127.0.0.1:${config.webhook.port}/event`}
              </p>
            </div>
          </div>
          <span className="rounded-full bg-[#4fd180]/15 px-3 py-1 font-mono text-xs text-[#7be495]">
            loopback only
          </span>
        </div>

        <div className="mb-4 flex flex-wrap gap-2">
          <button
            type="button"
            onClick={() => fireTest("thinking", "Agent is analyzing your repo...")}
            className="flex items-center gap-1.5 rounded-lg border border-[#333950] bg-[#0e1017] px-3 py-1.5 text-xs text-[#6ee2f5] transition hover:border-[#6ee2f5]"
          >
            <Play className="h-3.5 w-3.5" />
            Test Thinking
          </button>
          <button
            type="button"
            onClick={() => fireTest("done", "Build & tests green! Ready for review.")}
            className="flex items-center gap-1.5 rounded-lg border border-[#333950] bg-[#0e1017] px-3 py-1.5 text-xs text-[#7be495] transition hover:border-[#7be495]"
          >
            <Play className="h-3.5 w-3.5" />
            Test Done
          </button>
          <button
            type="button"
            onClick={() => fireTest("needs_approval", "Agent is waiting for tool approval!")}
            className="flex items-center gap-1.5 rounded-lg border border-[#333950] bg-[#0e1017] px-3 py-1.5 text-xs text-[#f6c967] transition hover:border-[#f6c967]"
          >
            <Play className="h-3.5 w-3.5" />
            Test Needs Approval
          </button>
          <button
            type="button"
            onClick={() => fireTest("error", "Test suite failed with 2 errors.")}
            className="flex items-center gap-1.5 rounded-lg border border-[#333950] bg-[#0e1017] px-3 py-1.5 text-xs text-[#f46b7d] transition hover:border-[#f46b7d]"
          >
            <Play className="h-3.5 w-3.5" />
            Test Error
          </button>
        </div>

        <form onSubmit={handleSaveToken} className="flex flex-wrap items-center gap-2">
          <input
            value={tokenInput}
            onChange={(e) => setTokenInput(e.target.value)}
            placeholder="Optional X-Pet-Token secret (leave empty for frictionless localhost)"
            className="flex-1 rounded-lg border border-[#2d3347] bg-[#0e1017] px-3 py-2 font-mono text-xs text-white placeholder-[#68718a] focus:border-[#7be495] focus:outline-none"
          />
          <button
            type="submit"
            className="rounded-lg bg-[#252a3b] px-4 py-2 text-xs font-medium text-white transition hover:bg-[#333950]"
          >
            Save Token
          </button>
        </form>
      </section>

      {/* 1-Click Claude Code Hook Installer */}
      <section className="rounded-2xl border border-[#252a3b] bg-[#151822] p-5">
        <div className="mb-3 flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <Terminal className="h-5 w-5 text-[#7be495]" />
            <div>
              <h3 className="text-sm font-semibold text-white">
                Claude Code 1-Click Preset
              </h3>
              <p className="text-xs text-[#848ea6]">
                Auto-merges UserPromptSubmit, Stop, and Notification hooks into{" "}
                <code className="font-mono text-[#dce3f2]">
                  {presets?.claudeSettingsPath ?? "~/.claude/settings.json"}
                </code>
              </p>
            </div>
          </div>
          <div className="flex gap-2">
            <button
              type="button"
              onClick={handleInstallClaude}
              className="rounded-lg bg-[#4fd180] px-4 py-2 text-xs font-semibold text-[#0e1017] transition hover:bg-[#7be495]"
            >
              1-Click Install Hooks
            </button>
            {presets && (
              <button
                type="button"
                onClick={() => handleCopy("claude", presets.claudeSettingsJson)}
                className="flex items-center gap-1 rounded-lg border border-[#333950] px-3 py-2 text-xs text-[#b7c0d6] hover:text-white"
              >
                {copiedKey === "claude" ? (
                  <Check className="h-3.5 w-3.5 text-[#7be495]" />
                ) : (
                  <Copy className="h-3.5 w-3.5" />
                )}
                Copy JSON
              </button>
            )}
          </div>
        </div>

        {installMsg && (
          <p className="mb-3 rounded-lg bg-[#4fd180]/10 px-3 py-2 font-mono text-xs text-[#7be495]">
            {installMsg}
          </p>
        )}

        <pre className="max-h-52 overflow-auto rounded-xl border border-[#252a3b] bg-[#0e1017] p-3 font-mono text-[11px] leading-relaxed text-[#b7c0d6]">
          {presets?.claudeSettingsJson ?? "Loading preset..."}
        </pre>
      </section>

      {/* PowerShell & Bash CLI Helpers */}
      {presets && (
        <section className="grid grid-cols-1 gap-4 lg:grid-cols-2">
          <div className="rounded-2xl border border-[#252a3b] bg-[#151822] p-5">
            <div className="mb-2 flex items-center justify-between">
              <h4 className="text-xs font-semibold uppercase tracking-wider text-[#6ee2f5]">
                Windows PowerShell Helper
              </h4>
              <button
                type="button"
                onClick={() => handleCopy("ps", presets.powershellSnippet)}
                className="flex items-center gap-1 text-xs text-[#848ea6] hover:text-white"
              >
                {copiedKey === "ps" ? <Check className="h-3.5 w-3.5 text-[#7be495]" /> : <Copy className="h-3.5 w-3.5" />}
                Copy
              </button>
            </div>
            <pre className="overflow-x-auto rounded-xl border border-[#252a3b] bg-[#0e1017] p-3 font-mono text-[11px] text-[#dce3f2]">
              {presets.powershellSnippet}
            </pre>
          </div>

          <div className="rounded-2xl border border-[#252a3b] bg-[#151822] p-5">
            <div className="mb-2 flex items-center justify-between">
              <h4 className="text-xs font-semibold uppercase tracking-wider text-[#7be495]">
                Bash / WSL Helper
              </h4>
              <button
                type="button"
                onClick={() => handleCopy("sh", presets.bashSnippet)}
                className="flex items-center gap-1 text-xs text-[#848ea6] hover:text-white"
              >
                {copiedKey === "sh" ? <Check className="h-3.5 w-3.5 text-[#7be495]" /> : <Copy className="h-3.5 w-3.5" />}
                Copy
              </button>
            </div>
            <pre className="overflow-x-auto rounded-xl border border-[#252a3b] bg-[#0e1017] p-3 font-mono text-[11px] text-[#dce3f2]">
              {presets.bashSnippet}
            </pre>
          </div>
        </section>
      )}
    </div>
  );
}
