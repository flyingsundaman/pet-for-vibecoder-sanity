import { useEffect, useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  CopyPlus,
  Download,
  Gamepad2,
  Plus,
  Save,
  Trash2,
  Upload,
  Users,
  Utensils,
} from "lucide-react";
import { api, isTauriRuntime, toyKindForPet } from "../lib/tauriApi";
import { SpriteCanvas } from "../overlay/SpriteCanvas";
import {
  ALL_PET_STATES,
  type ActivePetSlot,
  type AppConfig,
  type PetManifest,
  type PetState,
  type PetSummary,
  type StateAnimation,
} from "../types";

interface PetStudioTabProps {
  config: AppConfig;
  pets: PetSummary[];
  onSaveConfig: (next: AppConfig) => Promise<void>;
  onRefreshPets: () => Promise<void>;
}

const MAX_DESKTOP_PETS = 6;

const DEFAULT_AGENT_TARGETS = [
  { value: "all", label: "All Apps & Agents" },
  { value: "antigravity", label: "Google Antigravity" },
  { value: "codex", label: "OpenAI Codex CLI" },
  { value: "claude-code", label: "Claude Code" },
  { value: "cursor", label: "Cursor" },
  { value: "gemini-cli", label: "Gemini CLI" },
];

export function PetStudioTab({
  config,
  pets,
  onSaveConfig,
  onRefreshPets,
}: PetStudioTabProps) {
  const [selectedPetId, setSelectedPetId] = useState(config.activePetId);
  const [previewState, setPreviewState] = useState<PetState>("coding");
  const [draftManifest, setDraftManifest] = useState<PetManifest | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const selectedPet =
    pets.find((p) => p.id === selectedPetId) ?? pets[0] ?? null;

  const activeSlots: ActivePetSlot[] =
    config.activePets && config.activePets.length > 0
      ? config.activePets
      : [
          {
            instanceId: "primary",
            petId: config.activePetId,
            label: "Byte (All)",
            scale: config.petScale,
            boundSource: "all",
            enabled: true,
          },
        ];

  // Combine built-in targets with user-defined custom agent keys
  const agentTargetOptions = [
    ...DEFAULT_AGENT_TARGETS,
    ...(config.customAgents ?? [])
      .filter(
        (a) =>
          !DEFAULT_AGENT_TARGETS.some(
            (d) => d.value.toLowerCase() === a.sourceKey.toLowerCase(),
          ),
      )
      .map((a) => ({ value: a.sourceKey, label: `${a.name} (${a.sourceKey})` })),
  ];

  useEffect(() => {
    if (selectedPet) {
      setDraftManifest(structuredClone(selectedPet.manifest));
    }
  }, [selectedPet?.id, pets.length]);

  const currentAnim: StateAnimation | undefined =
    draftManifest?.states[previewState];

  const saveSlots = async (nextSlots: ActivePetSlot[]) => {
    const primary = nextSlots.find((s) => s.instanceId === "primary") ?? nextSlots[0];
    await onSaveConfig({
      ...config,
      activePets: nextSlots,
      activePetId: primary?.petId ?? config.activePetId,
      petScale: primary?.scale ?? config.petScale,
    });
  };

  const handleAddDesktopPet = async (preferredPetId?: string) => {
    if (activeSlots.length >= MAX_DESKTOP_PETS) {
      setNotice(`Maximum ${MAX_DESKTOP_PETS} active pets on screen to keep RAM lightweight.`);
      return;
    }
    const nextMascot =
      pets.find((p) => p.id === preferredPetId) ??
      pets[activeSlots.length % Math.max(1, pets.length)];
    const defaultSources = ["all", "codex", "antigravity", "claude-code", "cursor", "gemini-cli"];
    const nextSource = defaultSources[activeSlots.length % defaultSources.length];
    const newSlot: ActivePetSlot = {
      instanceId: `pet-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 4)}`,
      petId: nextMascot?.id ?? "vibe-cat-default",
      label: `${nextMascot?.name.split(" ")[0] ?? "Pet"} · ${nextSource}`,
      scale: 2.0,
      boundSource: nextSource,
      enabled: true,
    };
    await saveSlots([...activeSlots, newSlot]);
    setNotice(`Spawned "${newSlot.label}" on your desktop! Drag it anywhere you like.`);
  };

  const updateSlot = async (
    instanceId: string,
    patch: Partial<ActivePetSlot>,
  ) => {
    const nextSlots = activeSlots.map((s) =>
      s.instanceId === instanceId ? { ...s, ...patch } : s,
    );
    await saveSlots(nextSlots);
  };

  const removeSlot = async (instanceId: string) => {
    if (instanceId === "primary" || activeSlots.length <= 1) return;
    await saveSlots(activeSlots.filter((s) => s.instanceId !== instanceId));
  };

  const handleImportPetpack = async () => {
    if (!isTauriRuntime()) {
      setNotice("Import .petpack works inside the desktop app.");
      return;
    }
    try {
      const file = await open({
        multiple: false,
        filters: [{ name: "VibePet Pack", extensions: ["petpack", "zip"] }],
      });
      if (!file || typeof file !== "string") return;
      const imported = await api.importPetpack(file);
      await onRefreshPets();
      setSelectedPetId(imported.id);
      setNotice(`Imported "${imported.name}" (${imported.id})! Assign it to any desktop slot above.`);
    } catch (err) {
      setNotice(`Import error: ${String(err)}`);
    }
  };

  const handleExportPetpack = async () => {
    if (!selectedPet || selectedPet.builtin) {
      setNotice("Clone a built-in pet into a custom pet first to export it.");
      return;
    }
    if (!isTauriRuntime()) return;
    try {
      const dest = await save({
        defaultPath: `${selectedPet.id}.petpack`,
        filters: [{ name: "VibePet Pack", extensions: ["petpack"] }],
      });
      if (!dest) return;
      const out = await api.exportPetpack(selectedPet.id, dest);
      setNotice(`Exported portable pack to ${out}`);
    } catch (err) {
      setNotice(`Export error: ${String(err)}`);
    }
  };

  const handleCloneAsCustom = async () => {
    if (!selectedPet) return;
    const newId = `custom-pet-${Date.now().toString().slice(-4)}`;
    const cloned: PetManifest = structuredClone(selectedPet.manifest);
    cloned.id = newId;
    cloned.name = `${selectedPet.name} (Custom)`;
    cloned.author = "You";
    try {
      for (const anim of Object.values(cloned.states)) {
        const src = await api.readPetAsset(selectedPet.id, anim.file);
        if (src.startsWith("data:")) {
          const b64 = src.split(",")[1];
          await api.uploadPetStateAsset(newId, anim.file, b64);
        } else {
          const resp = await fetch(src);
          const blob = await resp.blob();
          const b64 = await blobToBase64(blob);
          await api.uploadPetStateAsset(newId, anim.file, b64);
        }
      }
      await api.saveCustomPet(cloned);
      await onRefreshPets();
      setSelectedPetId(newId);
      setNotice(`Created custom pet "${cloned.name}"! You can now upload custom PNG sprites or GIFs per state.`);
    } catch (err) {
      setNotice(`Clone failed: ${String(err)}`);
    }
  };

  const handleUploadAsset = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file || !draftManifest || selectedPet?.builtin) return;
    const ext = file.name.split(".").pop()?.toLowerCase() ?? "png";
    const safeFile = `${previewState}.${ext}`;
    const b64 = await blobToBase64(file);
    try {
      await api.uploadPetStateAsset(draftManifest.id, safeFile, b64);
      const nextAnim: StateAnimation =
        ext === "gif"
          ? { type: "gif", file: safeFile }
          : {
              type: "spritesheet",
              file: safeFile,
              frameWidth: 64,
              frameHeight: 64,
              frames: 4,
              fps: 6,
              loop: true,
            };
      const updated: PetManifest = {
        ...draftManifest,
        states: { ...draftManifest.states, [previewState]: nextAnim },
      };
      setDraftManifest(updated);
      await api.saveCustomPet(updated);
      await onRefreshPets();
      setNotice(`Updated "${previewState}" animation with ${file.name}!`);
    } catch (err) {
      setNotice(`Upload failed: ${String(err)}`);
    }
  };

  const updateSpritesheetField = (
    field: "frameWidth" | "frameHeight" | "frames" | "fps" | "loop",
    value: number | boolean,
  ) => {
    if (!draftManifest) return;
    const existing = draftManifest.states[previewState];
    if (!existing || existing.type !== "spritesheet") return;
    setDraftManifest({
      ...draftManifest,
      states: {
        ...draftManifest.states,
        [previewState]: { ...existing, [field]: value },
      },
    });
  };

  const handleSaveCustomManifest = async () => {
    if (!draftManifest || selectedPet?.builtin) return;
    try {
      await api.saveCustomPet(draftManifest);
      await onRefreshPets();
      setNotice(`Saved "${draftManifest.name}"!`);
    } catch (err) {
      setNotice(`Save failed: ${String(err)}`);
    }
  };

  return (
    <div className="space-y-6">
      {/* Multi-Pet Desktop Squad Manager */}
      <section className="rounded-2xl border border-[#252a3b] bg-[#151822] p-5">
        <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
          <div>
            <div className="flex items-center gap-2">
              <Users className="h-4 w-4 text-[#7be495]" />
              <h3 className="text-sm font-semibold text-white">
                Desktop Pet Squad ({activeSlots.length}/{MAX_DESKTOP_PETS})
              </h3>
            </div>
            <p className="mt-0.5 text-xs text-[#848ea6]">
              Run multiple pets on screen at once and bind each pet to its own AI
              coding agent (e.g. Byte → Antigravity, Spike → Codex).
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <label className="flex cursor-pointer items-center gap-1.5 rounded-lg border border-[#252a3b] bg-[#0e1017] px-2.5 py-1.5 text-xs text-[#dce3f2]">
              <input
                type="checkbox"
                checked={config.gravityEnabled ?? true}
                onChange={(e) =>
                  onSaveConfig({ ...config, gravityEnabled: e.target.checked })
                }
                className="h-3.5 w-3.5 accent-[#4fd180]"
              />
              Gravity
            </label>
            <label className="flex cursor-pointer items-center gap-1.5 rounded-lg border border-[#252a3b] bg-[#0e1017] px-2.5 py-1.5 text-xs text-[#dce3f2]">
              <input
                type="checkbox"
                checked={config.roamingEnabled ?? true}
                onChange={(e) =>
                  onSaveConfig({ ...config, roamingEnabled: e.target.checked })
                }
                className="h-3.5 w-3.5 accent-[#4fd180]"
              />
              Auto-Walk
            </label>
            <button
              type="button"
              onClick={() => handleAddDesktopPet()}
              disabled={activeSlots.length >= MAX_DESKTOP_PETS}
              className="flex items-center gap-1.5 rounded-lg bg-[#4fd180] px-3.5 py-2 text-xs font-semibold text-[#0e1017] transition hover:bg-[#7be495] disabled:opacity-50"
            >
              <Plus className="h-3.5 w-3.5" />
              Add Pet to Desktop
            </button>
          </div>
        </div>

        {notice && (
          <p className="mb-3 rounded-lg bg-[#4fd180]/10 px-3 py-2 font-mono text-xs text-[#7be495]">
            {notice}
          </p>
        )}

        <div className="space-y-2.5">
          {activeSlots.map((slot) => {
            const petObj = pets.find((p) => p.id === slot.petId) ?? pets[0];
            const care = config.petCare?.[slot.instanceId] ?? {
              hunger: 85,
              happiness: 85,
              snacksEaten: 0,
              fetchesPlayed: 0,
              lastUpdatedUnix: 0,
            };
            return (
              <div
                key={slot.instanceId}
                className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[#252a3b] bg-[#0e1017] px-3.5 py-3"
              >
                <div className="flex items-center gap-3">
                  <input
                    type="checkbox"
                    checked={slot.enabled}
                    onChange={(e) =>
                      updateSlot(slot.instanceId, { enabled: e.target.checked })
                    }
                    className="h-4 w-4 accent-[#4fd180]"
                  />
                  <div className="flex h-11 w-11 shrink-0 items-center justify-center rounded-lg bg-[#151822]">
                    {petObj && (
                      <SpriteCanvas
                        petId={petObj.id}
                        manifest={petObj.manifest}
                        state="idle"
                        scale={0.62}
                      />
                    )}
                  </div>
                  <div className="space-y-1">
                    <input
                      key={`${slot.instanceId}-${slot.label}`}
                      defaultValue={slot.label}
                      onBlur={(e) => {
                        const trimmed = e.target.value.trim();
                        if (trimmed && trimmed !== slot.label) {
                          updateSlot(slot.instanceId, { label: trimmed });
                        }
                      }}
                      onKeyDown={(e) => {
                        if (e.key === "Enter") {
                          (e.currentTarget as HTMLInputElement).blur();
                        }
                      }}
                      aria-label="Pet slot label"
                      className="w-36 rounded border border-transparent bg-transparent px-1 text-xs font-semibold text-white hover:border-[#2d3347] focus:border-[#7be495] focus:bg-[#151822] focus:outline-none"
                    />
                    <div className="flex items-center gap-2 font-mono text-[10px] text-[#848ea6]">
                      <span className="text-[#f6c967]">Full {care.hunger}%</span>
                      <span className="text-[#f46b7d]">Mood {care.happiness}%</span>
                      <span className="text-[#68718a]">
                        · {care.snacksEaten} fed · {care.fetchesPlayed} fetch
                      </span>
                    </div>
                  </div>
                </div>

                <div className="flex flex-wrap items-center gap-2">
                  <button
                    type="button"
                    onClick={async () => {
                      try {
                        if (isTauriRuntime() && config.overlayVisible && slot.enabled) {
                          await api.dropPetFood(slot.instanceId, "fish");
                          setNotice(`Dropped fresh Tuna for ${slot.label} — watch it run over & eat!`);
                        } else {
                          await api.feedPet(slot.instanceId, "fish");
                          setNotice(`Fed ${slot.label} a fresh Tuna snack!`);
                        }
                      } catch (err) {
                        setNotice(`Feed failed: ${String(err)}`);
                      }
                    }}
                    className="flex items-center gap-1 rounded-lg border border-[#f6c967]/40 bg-[#f6c967]/10 px-2 py-1.5 text-[11px] font-medium text-[#f6c967] transition hover:bg-[#f6c967]/20"
                    title="Drop Fresh Tuna Snack"
                  >
                    <Utensils className="h-3 w-3" />
                    Feed
                  </button>
                  <button
                    type="button"
                    onClick={async () => {
                      try {
                        await api.throwDesktopToy(slot.instanceId, toyKindForPet(slot.petId));
                        setNotice(`Threw toy for ${slot.label} — watch your desktop!`);
                      } catch (err) {
                        setNotice(`Play failed: ${String(err)}`);
                      }
                    }}
                    className="flex items-center gap-1 rounded-lg border border-[#7be495]/40 bg-[#4fd180]/10 px-2 py-1.5 text-[11px] font-medium text-[#7be495] transition hover:bg-[#4fd180]/20"
                    title="Throw Toy Across Desktop"
                  >
                    <Gamepad2 className="h-3 w-3" />
                    Play
                  </button>

                  <select
                    value={slot.petId}
                    onChange={(e) =>
                      updateSlot(slot.instanceId, { petId: e.target.value })
                    }
                    aria-label="Mascot"
                    className="rounded-lg border border-[#2d3347] bg-[#151822] px-2.5 py-1.5 text-xs text-white focus:border-[#7be495] focus:outline-none"
                  >
                    {pets.map((p) => (
                      <option key={p.id} value={p.id}>
                        {p.name}
                      </option>
                    ))}
                  </select>

                  <select
                    value={slot.boundSource}
                    onChange={(e) =>
                      updateSlot(slot.instanceId, { boundSource: e.target.value })
                    }
                    aria-label="Bound agent target"
                    className="rounded-lg border border-[#2d3347] bg-[#151822] px-2.5 py-1.5 font-mono text-xs text-[#6ee2f5] focus:border-[#7be495] focus:outline-none"
                  >
                    {agentTargetOptions.map((opt) => (
                      <option key={opt.value} value={opt.value}>
                        Bind: {opt.label}
                      </option>
                    ))}
                  </select>

                  <select
                    value={slot.scale}
                    onChange={(e) =>
                      updateSlot(slot.instanceId, { scale: Number(e.target.value) })
                    }
                    aria-label="Scale"
                    className="rounded-lg border border-[#2d3347] bg-[#151822] px-2.5 py-1.5 font-mono text-xs text-[#7be495] focus:border-[#7be495] focus:outline-none"
                  >
                    {[1.25, 1.5, 2.0, 2.5, 3.0].map((sc) => (
                      <option key={sc} value={sc}>
                        {sc.toFixed(2)}x
                      </option>
                    ))}
                  </select>

                  {slot.instanceId !== "primary" && (
                    <button
                      type="button"
                      onClick={() => removeSlot(slot.instanceId)}
                      className="rounded-lg p-1.5 text-[#848ea6] hover:bg-[#f46b7d]/15 hover:text-[#f46b7d]"
                      aria-label={`Remove ${slot.label}`}
                    >
                      <Trash2 className="h-4 w-4" />
                    </button>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      </section>

      {/* Pet Library (4 Built-in Mascots + Custom .petpack) */}
      <section className="rounded-2xl border border-[#252a3b] bg-[#151822] p-5">
        <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
          <div>
            <h3 className="text-sm font-semibold text-white">
              Pet Library ({pets.length} Available)
            </h3>
            <p className="text-xs text-[#848ea6]">
              4 built-in pixel-art mascots ready out of the box, plus custom{" "}
              <code className="font-mono text-[#7be495]">.petpack</code> bundles.
            </p>
          </div>
          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              onClick={handleCloneAsCustom}
              className="flex items-center gap-1.5 rounded-lg border border-[#333950] bg-[#0e1017] px-3 py-1.5 text-xs text-[#dce3f2] hover:border-[#6ee2f5]"
            >
              <CopyPlus className="h-3.5 w-3.5 text-[#6ee2f5]" />
              Clone to Customize
            </button>
            <button
              type="button"
              onClick={handleImportPetpack}
              className="flex items-center gap-1.5 rounded-lg border border-[#4fd180]/60 bg-[#4fd180]/15 px-3 py-1.5 text-xs font-medium text-[#7be495] hover:bg-[#4fd180]/25"
            >
              <Upload className="h-3.5 w-3.5" />
              Import .petpack
            </button>
            <button
              type="button"
              onClick={handleExportPetpack}
              className="flex items-center gap-1.5 rounded-lg border border-[#333950] px-3 py-1.5 text-xs text-[#b7c0d6] hover:text-white"
            >
              <Download className="h-3.5 w-3.5" />
              Export .petpack
            </button>
          </div>
        </div>

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
          {pets.map((pet) => {
            const isSelected = selectedPet?.id === pet.id;
            const spawnedCount = activeSlots.filter((s) => s.petId === pet.id && s.enabled).length;
            return (
              <div
                key={pet.id}
                onClick={() => setSelectedPetId(pet.id)}
                className={`cursor-pointer rounded-xl border p-3.5 transition ${
                  isSelected
                    ? "border-[#7be495] bg-[#1c202e]"
                    : "border-[#252a3b] bg-[#0e1017] hover:border-[#333950]"
                }`}
              >
                <div className="mb-2.5 flex h-20 items-center justify-center rounded-lg bg-[#151822]">
                  <SpriteCanvas
                    petId={pet.id}
                    manifest={pet.manifest}
                    state="idle"
                    scale={1.15}
                  />
                </div>
                <div className="flex items-center justify-between gap-1">
                  <span className="truncate text-xs font-semibold text-white">
                    {pet.name}
                  </span>
                  {pet.builtin && (
                    <span className="shrink-0 rounded bg-[#252a3b] px-1.5 py-0.5 font-mono text-[9px] text-[#9aa3ba]">
                      built-in
                    </span>
                  )}
                </div>
                <p className="mt-0.5 text-[11px] text-[#848ea6]">
                  {spawnedCount > 0 ? `${spawnedCount} on desktop` : `by ${pet.author}`}
                </p>
                <div className="mt-2.5 flex gap-1.5">
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      updateSlot("primary", { petId: pet.id });
                    }}
                    className="flex-1 rounded-lg bg-[#252a3b] py-1.5 text-[11px] font-medium text-white transition hover:bg-[#4fd180] hover:text-[#0e1017]"
                  >
                    Use Primary
                  </button>
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      handleAddDesktopPet(pet.id);
                    }}
                    title="Spawn as additional desktop pet"
                    className="rounded-lg border border-[#333950] px-2 py-1.5 text-[11px] text-[#7be495] hover:border-[#7be495]"
                  >
                    +Spawn
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      </section>

      {/* Live Preview & Animation Studio */}
      {selectedPet && draftManifest && (
        <section className="grid grid-cols-1 gap-5 lg:grid-cols-12">
          <div className="flex flex-col items-center justify-between rounded-2xl border border-[#252a3b] bg-[#151822] p-5 lg:col-span-5">
            <div className="w-full">
              <div className="flex items-center justify-between">
                <h4 className="text-sm font-semibold text-white">Live Preview</h4>
                <span className="font-mono text-xs text-[#6ee2f5]">
                  {previewState}
                </span>
              </div>
              <div className="mt-4 flex h-44 items-center justify-center rounded-xl border border-dashed border-[#333950] bg-[#0e1017]">
                <SpriteCanvas
                  petId={selectedPet.id}
                  manifest={draftManifest}
                  state={previewState}
                  scale={2.0}
                />
              </div>
            </div>

            <div className="mt-4 w-full flex flex-wrap gap-1.5">
              {ALL_PET_STATES.map((st) => (
                <button
                  key={st}
                  type="button"
                  onClick={() => setPreviewState(st)}
                  className={`rounded-md px-2.5 py-1 font-mono text-[11px] transition ${
                    previewState === st
                      ? "bg-[#4fd180] font-semibold text-[#0e1017]"
                      : "bg-[#0e1017] text-[#9aa3ba] hover:text-white"
                  }`}
                >
                  {st}
                </button>
              ))}
            </div>
          </div>

          <div className="space-y-4 rounded-2xl border border-[#252a3b] bg-[#151822] p-5 lg:col-span-7">
            <div className="flex items-center justify-between">
              <div>
                <h4 className="text-sm font-semibold text-white">
                  Animation &amp; Persona Editor
                </h4>
                {selectedPet.builtin && (
                  <p className="text-xs text-[#f6c967]">
                    Built-in mascot is read-only. Click &ldquo;Clone to Customize&rdquo;
                    to replace sprites/GIFs, FPS, or personality.
                  </p>
                )}
              </div>
              {!selectedPet.builtin && (
                <button
                  type="button"
                  onClick={handleSaveCustomManifest}
                  className="flex items-center gap-1.5 rounded-lg bg-[#4fd180] px-3.5 py-1.5 text-xs font-semibold text-[#0e1017] hover:bg-[#7be495]"
                >
                  <Save className="h-3.5 w-3.5" />
                  Save Pet
                </button>
              )}
            </div>

            <div className="grid grid-cols-2 gap-3">
              <div>
                <label className="mb-1 block text-xs text-[#9aa3ba]">Pet Name</label>
                <input
                  disabled={selectedPet.builtin}
                  value={draftManifest.name}
                  onChange={(e) =>
                    setDraftManifest({ ...draftManifest, name: e.target.value })
                  }
                  className="w-full rounded-lg border border-[#2d3347] bg-[#0e1017] px-3 py-1.5 text-xs text-white disabled:opacity-60"
                />
              </div>
              <div>
                <label className="mb-1 block text-xs text-[#9aa3ba]">
                  Replace &ldquo;{previewState}&rdquo; Asset (PNG/WebP/GIF)
                </label>
                <input
                  type="file"
                  accept=".png,.webp,.gif,.apng"
                  disabled={selectedPet.builtin}
                  onChange={handleUploadAsset}
                  className="w-full rounded-lg border border-[#2d3347] bg-[#0e1017] px-2 py-1 text-xs text-[#b7c0d6] file:mr-2 file:rounded file:border-0 file:bg-[#252a3b] file:px-2 file:py-0.5 file:text-xs file:text-white disabled:opacity-50"
                />
              </div>
            </div>

            {currentAnim && currentAnim.type === "spritesheet" && (
              <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
                <div>
                  <label className="mb-1 block text-[11px] text-[#9aa3ba]">
                    Frame W (px)
                  </label>
                  <input
                    type="number"
                    min={8}
                    disabled={selectedPet.builtin}
                    value={currentAnim.frameWidth}
                    onChange={(e) =>
                      updateSpritesheetField("frameWidth", Number(e.target.value))
                    }
                    className="w-full rounded-lg border border-[#2d3347] bg-[#0e1017] px-2.5 py-1.5 font-mono text-xs text-white disabled:opacity-60"
                  />
                </div>
                <div>
                  <label className="mb-1 block text-[11px] text-[#9aa3ba]">
                    Frame H (px)
                  </label>
                  <input
                    type="number"
                    min={8}
                    disabled={selectedPet.builtin}
                    value={currentAnim.frameHeight}
                    onChange={(e) =>
                      updateSpritesheetField("frameHeight", Number(e.target.value))
                    }
                    className="w-full rounded-lg border border-[#2d3347] bg-[#0e1017] px-2.5 py-1.5 font-mono text-xs text-white disabled:opacity-60"
                  />
                </div>
                <div>
                  <label className="mb-1 block text-[11px] text-[#9aa3ba]">
                    Frames
                  </label>
                  <input
                    type="number"
                    min={1}
                    disabled={selectedPet.builtin}
                    value={currentAnim.frames}
                    onChange={(e) =>
                      updateSpritesheetField("frames", Number(e.target.value))
                    }
                    className="w-full rounded-lg border border-[#2d3347] bg-[#0e1017] px-2.5 py-1.5 font-mono text-xs text-white disabled:opacity-60"
                  />
                </div>
                <div>
                  <label className="mb-1 block text-[11px] text-[#9aa3ba]">
                    FPS
                  </label>
                  <input
                    type="number"
                    min={1}
                    max={60}
                    disabled={selectedPet.builtin}
                    value={currentAnim.fps}
                    onChange={(e) =>
                      updateSpritesheetField("fps", Number(e.target.value))
                    }
                    className="w-full rounded-lg border border-[#2d3347] bg-[#0e1017] px-2.5 py-1.5 font-mono text-xs text-white disabled:opacity-60"
                  />
                </div>
              </div>
            )}

            <div>
              <label className="mb-1 block text-xs text-[#9aa3ba]">
                Pet Personality System Prompt
              </label>
              <textarea
                rows={3}
                disabled={selectedPet.builtin}
                value={draftManifest.personality.systemPrompt}
                onChange={(e) =>
                  setDraftManifest({
                    ...draftManifest,
                    personality: {
                      ...draftManifest.personality,
                      systemPrompt: e.target.value,
                    },
                  })
                }
                className="w-full rounded-lg border border-[#2d3347] bg-[#0e1017] p-2.5 text-xs text-white disabled:opacity-60"
              />
            </div>
          </div>
        </section>
      )}
    </div>
  );
}

function blobToBase64(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onloadend = () => {
      const result = String(reader.result ?? "");
      resolve(result.includes(",") ? result.split(",")[1] : result);
    };
    reader.onerror = reject;
    reader.readAsDataURL(blob);
  });
}
