import { useEffect, useState } from "react";
import {
  Check,
  Copy,
  Link2,
  Play,
  Plus,
  RefreshCw,
  Sparkles,
  Trash2,
  Unlink,
  Webhook,
} from "lucide-react";
import { api } from "../lib/tauriApi";
import {
  ALL_PET_STATES,
  type AppConfig,
  type CustomAgentBinding,
  type HookPresets,
  type IntegrationStatus,
  type PetState,
  type WebhookEventKind,
} from "../types";

interface HooksTabProps {
  config: AppConfig;
  onSave: (next: AppConfig) => Promise<void>;
}

export function HooksTab({ config, onSave }: HooksTabProps) {
  const [integrations, setIntegrations] = useState<IntegrationStatus[]>([]);
  const [presets, setPresets] = useState<HookPresets | null>(null);
  const [tokenInput, setTokenInput] = useState(config.webhook.authToken ?? "");
  const [actionMsg, setActionMsg] = useState<string | null>(null);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [copiedKey, setCopiedKey] = useState<string | null>(null);

  // Custom agent creator state
  const [agentName, setAgentName] = useState("");
  const [agentSource, setAgentSource] = useState("");
  const [agentPrefix, setAgentPrefix] = useState("");
  const [agentThinking, setAgentThinking] = useState<PetState>("thinking");
  const [agentDone, setAgentDone] = useState<PetState>("celebrate");
  const [agentError, setAgentError] = useState<PetState>("error");
  const [agentApproval, setAgentApproval] = useState<PetState>("talk");

  const refreshAll = async () => {
    const [list, presetData] = await Promise.all([
      api.detectIntegrations(),
      api.getHookPresets(),
    ]);
    setIntegrations(list);
    setPresets(presetData);
  };

  useEffect(() => {
    setTokenInput(config.webhook.authToken ?? "");
    refreshAll();
  }, [config.webhook.port, config.webhook.authToken]);

  const handleToggleIntegration = async (item: IntegrationStatus) => {
    setBusyId(item.id);
    setActionMsg(null);
    try {
      const res = item.connected
        ? await api.disconnectIntegration(item.id)
        : await api.connectIntegration(item.id);
      setActionMsg(res.message);
      await refreshAll();
    } catch (err) {
      setActionMsg(`Error: ${String(err)}`);
    } finally {
      setBusyId(null);
    }
  };

  const handleConnectAll = async () => {
    setBusyId("all");
    setActionMsg(null);
    try {
      const results = await api.connectAllDetected();
      setActionMsg(
        results.length > 0
          ? `Connected ${results.length} detected AI tool(s): ${results.map((r) => r.id).join(", ")}`
          : "No installed AI tools detected automatically — click Connect on any card below to pre-wire it.",
      );
      await refreshAll();
    } catch (err) {
      setActionMsg(`Error: ${String(err)}`);
    } finally {
      setBusyId(null);
    }
  };

  const handleSaveToken = async (e: React.FormEvent) => {
    e.preventDefault();
    await onSave({
      ...config,
      webhook: {
        ...config.webhook,
        authToken: tokenInput.trim() ? tokenInput.trim() : null,
      },
    });
    setActionMsg("Saved webhook token. Re-click Connect on hooked tools to update their scripts.");
  };

  const handleAddCustomAgent = async (e: React.FormEvent) => {
    e.preventDefault();
    const src = agentSource.trim().toLowerCase().replace(/\s+/g, "-");
    if (!src) return;
    const binding: CustomAgentBinding = {
      id: `agent-${Date.now()}`,
      name: agentName.trim() || src,
      sourceKey: src,
      enabled: true,
      thinkingState: agentThinking,
      doneState: agentDone,
      errorState: agentError,
      approvalState: agentApproval,
      bubblePrefix: agentPrefix.trim() ? agentPrefix.trim() : `[${agentName.trim() || src}]`,
    };
    await onSave({
      ...config,
      customAgents: [binding, ...(config.customAgents ?? [])],
    });
    setAgentName("");
    setAgentSource("");
    setAgentPrefix("");
    setActionMsg(`Added custom agent profile "${binding.name}" (source="${binding.sourceKey}").`);
  };

  const updateAgentField = async (
    id: string,
    patch: Partial<CustomAgentBinding>,
  ) => {
    await onSave({
      ...config,
      customAgents: (config.customAgents ?? []).map((a) =>
        a.id === id ? { ...a, ...patch } : a,
      ),
    });
  };

  const deleteAgent = async (id: string) => {
    await onSave({
      ...config,
      customAgents: (config.customAgents ?? []).filter((a) => a.id !== id),
    });
  };

  const handleCopyCustomCmd = async (agent: CustomAgentBinding) => {
    try {
      const cmd = await api.getCustomAgentCommand(
        agent.sourceKey,
        "done",
        `${agent.name} finished!`,
      );
      await navigator.clipboard.writeText(cmd);
      setCopiedKey(agent.id);
      setTimeout(() => setCopiedKey(null), 1800);
    } catch {
      // Clipboard may be unavailable in headless tests
    }
  };

  const handleCopy = async (key: string, text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopiedKey(key);
      setTimeout(() => setCopiedKey(null), 1800);
    } catch {
      // Ignore in headless tests
    }
  };

  const fireTest = (source: string, event: WebhookEventKind, message: string) => {
    api.triggerTestWebhook({ source, event, message });
  };

  const detectedCount = integrations.filter((i) => i.detected).length;

  return (
    <div className="space-y-6">
      {/* 1-Click AI Tool Auto-Connector */}
      <section className="rounded-2xl border border-[#252a3b] bg-[#151822] p-5">
        <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
          <div>
            <div className="flex items-center gap-2">
              <Sparkles className="h-4 w-4 text-[#7be495]" />
              <h3 className="text-sm font-semibold text-white">
                1-Click AI Agent Integrations
              </h3>
            </div>
            <p className="mt-0.5 text-xs text-[#848ea6]">
              Auto-detects Antigravity, OpenAI Codex CLI, Claude Code, Cursor &amp;
              Gemini CLI and safely wires native Windows PowerShell / Unix hooks.
            </p>
          </div>
          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              onClick={handleConnectAll}
              disabled={busyId !== null}
              className="flex items-center gap-1.5 rounded-lg bg-[#4fd180] px-4 py-2 text-xs font-semibold text-[#0e1017] transition hover:bg-[#7be495] disabled:opacity-60"
            >
              <Link2 className="h-3.5 w-3.5" />
              {busyId === "all"
                ? "Connecting..."
                : `Connect All Detected (${detectedCount})`}
            </button>
            <button
              type="button"
              onClick={refreshAll}
              className="flex items-center gap-1.5 rounded-lg border border-[#333950] px-3 py-2 text-xs text-[#b7c0d6] hover:text-white"
            >
              <RefreshCw className="h-3.5 w-3.5" />
              Rescan
            </button>
          </div>
        </div>

        {actionMsg && (
          <p className="mb-4 rounded-lg bg-[#4fd180]/10 px-3 py-2 font-mono text-xs text-[#7be495]">
            {actionMsg}
          </p>
        )}

        <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
          {integrations.map((item) => (
            <div
              key={item.id}
              className={`flex flex-col justify-between rounded-xl border p-4 transition ${
                item.connected
                  ? "border-[#4fd180]/50 bg-[#4fd180]/5"
                  : "border-[#252a3b] bg-[#0e1017]"
              }`}
            >
              <div>
                <div className="flex items-center justify-between gap-2">
                  <span className="text-sm font-semibold text-white">
                    {item.name}
                  </span>
                  <div className="flex items-center gap-1.5">
                    {item.connected ? (
                      <span className="rounded-full bg-[#4fd180]/20 px-2 py-0.5 font-mono text-[10px] text-[#7be495]">
                        connected
                      </span>
                    ) : item.detected ? (
                      <span className="rounded-full bg-[#6ee2f5]/15 px-2 py-0.5 font-mono text-[10px] text-[#6ee2f5]">
                        detected
                      </span>
                    ) : (
                      <span className="rounded-full bg-[#252a3b] px-2 py-0.5 font-mono text-[10px] text-[#848ea6]">
                        ready
                      </span>
                    )}
                  </div>
                </div>
                <p className="mt-1.5 text-xs leading-relaxed text-[#9aa3ba]">
                  {item.description}
                </p>
                <p className="mt-1.5 truncate font-mono text-[10px] text-[#68718a]">
                  {item.configPath}
                </p>
              </div>

              <div className="mt-3 flex items-center justify-between gap-2 pt-2 border-t border-[#202433]">
                <button
                  type="button"
                  onClick={() =>
                    fireTest(
                      item.id === "claude_code" ? "claude-code" : item.id,
                      "done",
                      `${item.name} test event!`,
                    )
                  }
                  className="flex items-center gap-1 text-xs text-[#6ee2f5] hover:underline"
                >
                  <Play className="h-3 w-3" />
                  Test Pet
                </button>
                <button
                  type="button"
                  disabled={busyId === item.id}
                  onClick={() => handleToggleIntegration(item)}
                  className={`flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium transition ${
                    item.connected
                      ? "border border-[#f46b7d]/40 bg-[#f46b7d]/10 text-[#f46b7d] hover:bg-[#f46b7d]/20"
                      : "bg-[#252a3b] text-white hover:bg-[#4fd180] hover:text-[#0e1017]"
                  }`}
                >
                  {item.connected ? (
                    <>
                      <Unlink className="h-3.5 w-3.5" />
                      Disconnect
                    </>
                  ) : (
                    <>
                      <Link2 className="h-3.5 w-3.5" />
                      Connect
                    </>
                  )}
                </button>
              </div>
            </div>
          ))}
        </div>
      </section>

      {/* Custom Agent & CLI Behavior Profiles */}
      <section className="rounded-2xl border border-[#252a3b] bg-[#151822] p-5">
        <div className="mb-3">
          <h3 className="text-sm font-semibold text-white">
            Custom Agent &amp; CLI Bindings
          </h3>
          <p className="text-xs text-[#848ea6]">
            Customize exact pet reactions for Antigravity, Codex, Claude Code, or
            bind any other CLI tool (OpenCode, Aider, custom build script).
          </p>
        </div>

        <form
          onSubmit={handleAddCustomAgent}
          className="mb-4 grid grid-cols-1 gap-2.5 md:grid-cols-4"
        >
          <input
            value={agentName}
            onChange={(e) => setAgentName(e.target.value)}
            placeholder="Agent Name (e.g. OpenCode)"
            className="rounded-lg border border-[#2d3347] bg-[#0e1017] px-3 py-2 text-xs text-white placeholder-[#68718a] focus:border-[#7be495] focus:outline-none"
          />
          <input
            value={agentSource}
            onChange={(e) => setAgentSource(e.target.value)}
            placeholder="Webhook source key (e.g. opencode)"
            required
            className="rounded-lg border border-[#2d3347] bg-[#0e1017] px-3 py-2 font-mono text-xs text-white placeholder-[#68718a] focus:border-[#7be495] focus:outline-none"
          />
          <input
            value={agentPrefix}
            onChange={(e) => setAgentPrefix(e.target.value)}
            placeholder="Bubble prefix (e.g. [OpenCode])"
            className="rounded-lg border border-[#2d3347] bg-[#0e1017] px-3 py-2 text-xs text-white placeholder-[#68718a] focus:border-[#7be495] focus:outline-none"
          />
          <button
            type="submit"
            className="flex items-center justify-center gap-1.5 rounded-lg bg-[#4fd180] px-4 py-2 text-xs font-semibold text-[#0e1017] hover:bg-[#7be495]"
          >
            <Plus className="h-3.5 w-3.5" />
            Add Agent Binding
          </button>

          <select
            value={agentThinking}
            onChange={(e) => setAgentThinking(e.target.value as PetState)}
            className="rounded-lg border border-[#2d3347] bg-[#0e1017] px-2.5 py-1.5 font-mono text-[11px] text-[#dce3f2]"
          >
            {ALL_PET_STATES.map((st) => (
              <option key={st} value={st}>
                thinking → {st}
              </option>
            ))}
          </select>
          <select
            value={agentDone}
            onChange={(e) => setAgentDone(e.target.value as PetState)}
            className="rounded-lg border border-[#2d3347] bg-[#0e1017] px-2.5 py-1.5 font-mono text-[11px] text-[#7be495]"
          >
            {ALL_PET_STATES.map((st) => (
              <option key={st} value={st}>
                done → {st}
              </option>
            ))}
          </select>
          <select
            value={agentApproval}
            onChange={(e) => setAgentApproval(e.target.value as PetState)}
            className="rounded-lg border border-[#2d3347] bg-[#0e1017] px-2.5 py-1.5 font-mono text-[11px] text-[#f6c967]"
          >
            {ALL_PET_STATES.map((st) => (
              <option key={st} value={st}>
                approval → {st}
              </option>
            ))}
          </select>
          <select
            value={agentError}
            onChange={(e) => setAgentError(e.target.value as PetState)}
            className="rounded-lg border border-[#2d3347] bg-[#0e1017] px-2.5 py-1.5 font-mono text-[11px] text-[#f46b7d]"
          >
            {ALL_PET_STATES.map((st) => (
              <option key={st} value={st}>
                error → {st}
              </option>
            ))}
          </select>
        </form>

        <div className="space-y-2">
          {(config.customAgents ?? []).map((agent) => (
            <div
              key={agent.id}
              className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[#252a3b] bg-[#0e1017] px-4 py-3"
            >
              <div className="flex items-center gap-3">
                <input
                  type="checkbox"
                  checked={agent.enabled}
                  onChange={() =>
                    updateAgentField(agent.id, { enabled: !agent.enabled })
                  }
                  className="h-4 w-4 accent-[#4fd180]"
                />
                <div>
                  <div className="flex items-center gap-2 text-sm font-medium text-white">
                    <span>{agent.name}</span>
                    <code className="rounded bg-[#252a3b] px-1.5 py-0.5 font-mono text-[10px] text-[#6ee2f5]">
                      source=&quot;{agent.sourceKey}&quot;
                    </code>
                  </div>
                  <div className="mt-0.5 font-mono text-[11px] text-[#848ea6]">
                    thinking→{agent.thinkingState} · done→{agent.doneState} ·
                    approval→{agent.approvalState} · error→{agent.errorState}
                  </div>
                </div>
              </div>

              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={() =>
                    fireTest(agent.sourceKey, "done", `Task complete!`)
                  }
                  className="rounded-lg border border-[#333950] px-2.5 py-1 text-xs text-[#7be495] hover:border-[#7be495]"
                >
                  Test
                </button>
                <button
                  type="button"
                  onClick={() => handleCopyCustomCmd(agent)}
                  className="flex items-center gap-1 rounded-lg border border-[#333950] px-2.5 py-1 text-xs text-[#b7c0d6] hover:text-white"
                >
                  {copiedKey === agent.id ? (
                    <Check className="h-3.5 w-3.5 text-[#7be495]" />
                  ) : (
                    <Copy className="h-3.5 w-3.5" />
                  )}
                  Copy Cmd
                </button>
                <button
                  type="button"
                  onClick={() => deleteAgent(agent.id)}
                  className="rounded-lg p-1.5 text-[#848ea6] hover:bg-[#f46b7d]/15 hover:text-[#f46b7d]"
                  aria-label={`Delete ${agent.name}`}
                >
                  <Trash2 className="h-4 w-4" />
                </button>
              </div>
            </div>
          ))}
        </div>
      </section>

      {/* Local Webhook Server Details & Shell Helpers */}
      <section className="rounded-2xl border border-[#252a3b] bg-[#151822] p-5">
        <div className="mb-3 flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <Webhook className="h-5 w-5 text-[#7be495]" />
            <div>
              <h3 className="text-sm font-semibold text-white">
                Universal Local Webhook Endpoint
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

        <form onSubmit={handleSaveToken} className="mb-4 flex flex-wrap items-center gap-2">
          <input
            type="password"
            value={tokenInput}
            onChange={(e) => setTokenInput(e.target.value)}
            placeholder="Optional X-Pet-Token secret (leave empty for zero-friction localhost)"
            className="flex-1 rounded-lg border border-[#2d3347] bg-[#0e1017] px-3 py-2 font-mono text-xs text-white placeholder-[#68718a] focus:border-[#7be495] focus:outline-none"
          />
          <button
            type="submit"
            className="rounded-lg bg-[#252a3b] px-4 py-2 text-xs font-medium text-white transition hover:bg-[#333950]"
          >
            Save Token
          </button>
        </form>

        {presets && (
          <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
            <div>
              <div className="mb-1.5 flex items-center justify-between">
                <span className="text-[11px] font-semibold uppercase tracking-wider text-[#6ee2f5]">
                  Windows PowerShell Helper
                </span>
                <button
                  type="button"
                  onClick={() => handleCopy("ps", presets.powershellSnippet)}
                  className="flex items-center gap-1 text-xs text-[#848ea6] hover:text-white"
                >
                  {copiedKey === "ps" ? (
                    <Check className="h-3.5 w-3.5 text-[#7be495]" />
                  ) : (
                    <Copy className="h-3.5 w-3.5" />
                  )}
                  Copy
                </button>
              </div>
              <pre className="overflow-x-auto rounded-xl border border-[#252a3b] bg-[#0e1017] p-3 font-mono text-[11px] text-[#dce3f2]">
                {presets.powershellSnippet}
              </pre>
            </div>

            <div>
              <div className="mb-1.5 flex items-center justify-between">
                <span className="text-[11px] font-semibold uppercase tracking-wider text-[#7be495]">
                  Bash / WSL Helper
                </span>
                <button
                  type="button"
                  onClick={() => handleCopy("sh", presets.bashSnippet)}
                  className="flex items-center gap-1 text-xs text-[#848ea6] hover:text-white"
                >
                  {copiedKey === "sh" ? (
                    <Check className="h-3.5 w-3.5 text-[#7be495]" />
                  ) : (
                    <Copy className="h-3.5 w-3.5" />
                  )}
                  Copy
                </button>
              </div>
              <pre className="overflow-x-auto rounded-xl border border-[#252a3b] bg-[#0e1017] p-3 font-mono text-[11px] text-[#dce3f2]">
                {presets.bashSnippet}
              </pre>
            </div>
          </div>
        )}
      </section>
    </div>
  );
}
