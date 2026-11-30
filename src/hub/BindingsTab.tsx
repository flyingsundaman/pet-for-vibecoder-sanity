import { useEffect, useState } from "react";
import { Crosshair, Plus, RefreshCw, Search, ShieldAlert, Trash2 } from "lucide-react";
import { api } from "../lib/tauriApi";
import {
  ALL_PET_STATES,
  type AppConfig,
  type BindingRule,
  type PetState,
  type RunningAppInfo,
} from "../types";

interface BindingsTabProps {
  config: AppConfig;
  onSave: (next: AppConfig) => Promise<void>;
}

export function BindingsTab({ config, onSave }: BindingsTabProps) {
  const [runningApps, setRunningApps] = useState<RunningAppInfo[]>([]);
  const [loadingApps, setLoadingApps] = useState(false);
  const [appFilter, setAppFilter] = useState("");
  const [captureCountdown, setCaptureCountdown] = useState<number | null>(null);
  const [captureNotice, setCaptureNotice] = useState<string | null>(null);

  const [newName, setNewName] = useState("");
  const [newProcess, setNewProcess] = useState("");
  const [newTitle, setNewTitle] = useState("");
  const [newState, setNewState] = useState<PetState>("coding");
  const [newBubble, setNewBubble] = useState("");
  const [newIsCoding, setNewIsCoding] = useState(true);
  const [newBlacklist, setNewBlacklist] = useState("");

  const refreshApps = async () => {
    setLoadingApps(true);
    try {
      setRunningApps(await api.listRunningApps());
    } finally {
      setLoadingApps(false);
    }
  };

  useEffect(() => {
    refreshApps();
  }, []);

  const addRule = async (rule: BindingRule) => {
    await onSave({ ...config, rules: [rule, ...config.rules] });
  };

  const handleCaptureWindow = async () => {
    if (captureCountdown !== null) return;
    setCaptureNotice(null);
    setCaptureCountdown(3);
    const timer = window.setInterval(() => {
      setCaptureCountdown((prev) => (prev && prev > 1 ? prev - 1 : prev));
    }, 1000);
    try {
      const captured = await api.captureWindowAfterDelay(3);
      setNewProcess(captured.processName);
      setNewName(captured.processName.replace(/\.exe$/i, ""));
      setNewTitle("");
      setCaptureNotice(
        `Captured "${captured.processName}" (${captured.windowTitle || "untitled"}). Click "Add Rule" below or tweak its state!`,
      );
    } catch (err) {
      setCaptureNotice(`Capture failed: ${String(err)}`);
    } finally {
      window.clearInterval(timer);
      setCaptureCountdown(null);
    }
  };

  const handleCreateRule = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newProcess.trim()) return;
    const rule: BindingRule = {
      id: `rule-${Date.now()}`,
      name: newName.trim() || newProcess.trim(),
      enabled: true,
      isCodingApp: newIsCoding,
      match: {
        processName: newProcess.trim(),
        titleContains: newTitle.trim() ? newTitle.trim() : null,
      },
      action: {
        state: newState,
        bubbleText: newBubble.trim() ? newBubble.trim() : null,
        sfx: null,
      },
      priority: newTitle.trim() ? 30 : 20,
    };
    await addRule(rule);
    setNewName("");
    setNewProcess("");
    setNewTitle("");
    setNewBubble("");
    setCaptureNotice(null);
  };

  const handleQuickBind = async (app: RunningAppInfo) => {
    const exists = config.rules.some(
      (r) =>
        r.match.processName.toLowerCase() === app.processName.toLowerCase() &&
        !r.match.titleContains,
    );
    if (exists) return;
    await addRule({
      id: `rule-${Date.now()}`,
      name: app.processName.replace(/\.exe$/i, ""),
      enabled: true,
      isCodingApp: true,
      match: { processName: app.processName, titleContains: null },
      action: { state: "coding", bubbleText: null, sfx: null },
      priority: 20,
    });
  };

  const toggleRule = async (id: string) => {
    await onSave({
      ...config,
      rules: config.rules.map((r) =>
        r.id === id ? { ...r, enabled: !r.enabled } : r,
      ),
    });
  };

  const updateRuleState = async (id: string, state: PetState) => {
    await onSave({
      ...config,
      rules: config.rules.map((r) =>
        r.id === id ? { ...r, action: { ...r.action, state } } : r,
      ),
    });
  };

  const deleteRule = async (id: string) => {
    await onSave({
      ...config,
      rules: config.rules.filter((r) => r.id !== id),
    });
  };

  const handleAddBlacklist = async (e: React.FormEvent) => {
    e.preventDefault();
    const val = newBlacklist.trim();
    if (!val || config.blacklist.includes(val)) return;
    await onSave({ ...config, blacklist: [...config.blacklist, val] });
    setNewBlacklist("");
  };

  const removeBlacklist = async (entry: string) => {
    await onSave({
      ...config,
      blacklist: config.blacklist.filter((b) => b !== entry),
    });
  };

  const filteredApps = runningApps.filter((app) => {
    const q = appFilter.trim().toLowerCase();
    if (!q) return true;
    return (
      app.processName.toLowerCase().includes(q) ||
      app.windowTitle.toLowerCase().includes(q)
    );
  });

  return (
    <div className="space-y-6">
      {/* Seamless Window Capture + Running Apps Picker */}
      <section className="rounded-2xl border border-[#252a3b] bg-[#151822] p-5">
        <div className="mb-3 flex flex-wrap items-center justify-between gap-3">
          <div>
            <h3 className="text-sm font-semibold text-white">
              Bind Any Open App (Zero Typing)
            </h3>
            <p className="text-xs text-[#848ea6]">
              Click <strong className="text-[#dce3f2]">Pick Active Window</strong>{" "}
              and switch to Antigravity, Codex terminal, or any app — or pick from
              running windows below.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={handleCaptureWindow}
              disabled={captureCountdown !== null}
              className="flex items-center gap-1.5 rounded-lg bg-[#4fd180] px-3.5 py-1.5 text-xs font-semibold text-[#0e1017] transition hover:bg-[#7be495] disabled:opacity-70"
            >
              <Crosshair className="h-3.5 w-3.5" />
              {captureCountdown !== null
                ? `Click target app in ${captureCountdown}s...`
                : "Pick Active Window (3s)"}
            </button>
            <button
              type="button"
              onClick={refreshApps}
              className="flex items-center gap-1.5 rounded-lg border border-[#333950] px-3 py-1.5 text-xs text-[#b7c0d6] transition hover:border-[#7be495] hover:text-white"
            >
              <RefreshCw
                className={`h-3.5 w-3.5 ${loadingApps ? "animate-spin" : ""}`}
              />
              Refresh
            </button>
          </div>
        </div>

        {captureNotice && (
          <p className="mb-3 rounded-lg bg-[#4fd180]/10 px-3 py-2 font-mono text-xs text-[#7be495]">
            {captureNotice}
          </p>
        )}

        <div className="relative mb-3">
          <Search className="pointer-events-none absolute left-3 top-2.5 h-3.5 w-3.5 text-[#68718a]" />
          <input
            value={appFilter}
            onChange={(e) => setAppFilter(e.target.value)}
            placeholder="Filter open windows (e.g. Antigravity, codex, Chrome)..."
            className="w-full rounded-lg border border-[#2d3347] bg-[#0e1017] py-2 pl-8 pr-3 text-xs text-white placeholder-[#68718a] focus:border-[#7be495] focus:outline-none"
          />
        </div>

        <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
          {filteredApps.map((app) => (
            <button
              key={`${app.processName}-${app.windowTitle}`}
              type="button"
              onClick={() => handleQuickBind(app)}
              title={`Bind ${app.processName}`}
              className="flex items-center justify-between gap-2 rounded-xl border border-[#2d3347] bg-[#0e1017] px-3 py-2 text-left text-xs text-[#dce3f2] transition hover:border-[#4fd180]"
            >
              <div className="min-w-0">
                <div className="truncate font-mono text-[#7be495]">
                  {app.processName}
                </div>
                <div className="truncate text-[11px] text-[#848ea6]">
                  {app.windowTitle || "Active window"}
                </div>
              </div>
              <Plus className="h-4 w-4 shrink-0 text-[#7be495]" />
            </button>
          ))}
        </div>
      </section>

      {/* Add Custom Binding Rule */}
      <section className="rounded-2xl border border-[#252a3b] bg-[#151822] p-5">
        <h3 className="mb-3 text-sm font-semibold text-white">
          Add Custom Window / App Rule
        </h3>
        <form onSubmit={handleCreateRule} className="grid grid-cols-1 gap-3 md:grid-cols-3">
          <input
            value={newName}
            onChange={(e) => setNewName(e.target.value)}
            placeholder="Rule label (e.g. Antigravity or Codex)"
            className="rounded-lg border border-[#2d3347] bg-[#0e1017] px-3 py-2 text-xs text-white placeholder-[#68718a] focus:border-[#7be495] focus:outline-none"
          />
          <input
            value={newProcess}
            onChange={(e) => setNewProcess(e.target.value)}
            placeholder="Process name (e.g. Antigravity.exe or *)"
            required
            className="rounded-lg border border-[#2d3347] bg-[#0e1017] px-3 py-2 font-mono text-xs text-white placeholder-[#68718a] focus:border-[#7be495] focus:outline-none"
          />
          <input
            value={newTitle}
            onChange={(e) => setNewTitle(e.target.value)}
            placeholder="Window title contains (optional, e.g. codex)"
            className="rounded-lg border border-[#2d3347] bg-[#0e1017] px-3 py-2 text-xs text-white placeholder-[#68718a] focus:border-[#7be495] focus:outline-none"
          />
          <select
            value={newState}
            onChange={(e) => setNewState(e.target.value as PetState)}
            className="rounded-lg border border-[#2d3347] bg-[#0e1017] px-3 py-2 font-mono text-xs text-white focus:border-[#7be495] focus:outline-none"
          >
            {ALL_PET_STATES.map((st) => (
              <option key={st} value={st}>
                State: {st}
              </option>
            ))}
          </select>
          <input
            value={newBubble}
            onChange={(e) => setNewBubble(e.target.value)}
            placeholder="Optional speech bubble on focus"
            className="rounded-lg border border-[#2d3347] bg-[#0e1017] px-3 py-2 text-xs text-white placeholder-[#68718a] focus:border-[#7be495] focus:outline-none"
          />
          <div className="flex items-center justify-between gap-2">
            <label className="flex items-center gap-2 text-xs text-[#b7c0d6]">
              <input
                type="checkbox"
                checked={newIsCoding}
                onChange={(e) => setNewIsCoding(e.target.checked)}
                className="accent-[#4fd180]"
              />
              Counts toward streak
            </label>
            <button
              type="submit"
              className="rounded-lg bg-[#4fd180] px-4 py-2 text-xs font-semibold text-[#0e1017] transition hover:bg-[#7be495]"
            >
              Add Rule
            </button>
          </div>
        </form>
      </section>

      {/* Active Rules List */}
      <section className="rounded-2xl border border-[#252a3b] bg-[#151822] p-5">
        <h3 className="mb-3 text-sm font-semibold text-white">
          App Binding Rules ({config.rules.length})
        </h3>
        <div className="space-y-2">
          {config.rules.map((rule) => (
            <div
              key={rule.id}
              className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[#252a3b] bg-[#0e1017] px-4 py-3"
            >
              <div className="flex items-center gap-3">
                <input
                  type="checkbox"
                  checked={rule.enabled}
                  onChange={() => toggleRule(rule.id)}
                  className="h-4 w-4 accent-[#4fd180]"
                />
                <div>
                  <div className="flex items-center gap-2 text-sm font-medium text-white">
                    <span>{rule.name}</span>
                    {rule.isCodingApp && (
                      <span className="rounded bg-[#4fd180]/15 px-1.5 py-0.5 font-mono text-[10px] text-[#7be495]">
                        streak
                      </span>
                    )}
                  </div>
                  <div className="font-mono text-xs text-[#848ea6]">
                    {rule.match.processName}
                    {rule.match.titleContains
                      ? ` · title~"${rule.match.titleContains}"`
                      : ""}
                  </div>
                </div>
              </div>

              <div className="flex items-center gap-2">
                <select
                  value={rule.action.state}
                  onChange={(e) =>
                    updateRuleState(rule.id, e.target.value as PetState)
                  }
                  className="rounded-lg border border-[#2d3347] bg-[#151822] px-2.5 py-1 font-mono text-xs text-[#6ee2f5] focus:border-[#7be495] focus:outline-none"
                >
                  {ALL_PET_STATES.map((st) => (
                    <option key={st} value={st}>
                      {st}
                    </option>
                  ))}
                </select>
                <button
                  type="button"
                  onClick={() => deleteRule(rule.id)}
                  className="rounded-lg p-1.5 text-[#848ea6] transition hover:bg-[#f46b7d]/15 hover:text-[#f46b7d]"
                  aria-label={`Delete ${rule.name}`}
                >
                  <Trash2 className="h-4 w-4" />
                </button>
              </div>
            </div>
          ))}
        </div>
      </section>

      {/* Privacy Blacklist */}
      <section className="rounded-2xl border border-[#252a3b] bg-[#151822] p-5">
        <div className="mb-3 flex items-center gap-2">
          <ShieldAlert className="h-4 w-4 text-[#f6c967]" />
          <h3 className="text-sm font-semibold text-white">
            Privacy App Blacklist
          </h3>
        </div>
        <p className="mb-3 text-xs text-[#848ea6]">
          When any process name or window title matches an entry below, VibePet
          redacts context from AI and falls back to quiet idle.
        </p>

        <form onSubmit={handleAddBlacklist} className="mb-3 flex gap-2">
          <input
            value={newBlacklist}
            onChange={(e) => setNewBlacklist(e.target.value)}
            placeholder="e.g. Banking, 1Password.exe, Private"
            className="flex-1 rounded-lg border border-[#2d3347] bg-[#0e1017] px-3 py-2 text-xs text-white placeholder-[#68718a] focus:border-[#f6c967] focus:outline-none"
          />
          <button
            type="submit"
            className="rounded-lg border border-[#f6c967]/60 bg-[#f6c967]/15 px-3.5 py-2 text-xs font-medium text-[#f6c967] transition hover:bg-[#f6c967]/25"
          >
            Add to Blacklist
          </button>
        </form>

        <div className="flex flex-wrap gap-2">
          {config.blacklist.map((entry) => (
            <span
              key={entry}
              className="flex items-center gap-1.5 rounded-full border border-[#333950] bg-[#0e1017] px-3 py-1 font-mono text-xs text-[#dce3f2]"
            >
              {entry}
              <button
                type="button"
                onClick={() => removeBlacklist(entry)}
                className="text-[#848ea6] hover:text-[#f46b7d]"
                aria-label={`Remove ${entry}`}
              >
                ×
              </button>
            </span>
          ))}
        </div>
      </section>
    </div>
  );
}
