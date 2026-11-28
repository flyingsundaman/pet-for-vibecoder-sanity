import { useEffect, useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { CopyPlus, Download, Save, Upload } from "lucide-react";
import { api, isTauriRuntime } from "../lib/tauriApi";
import { SpriteCanvas } from "../overlay/SpriteCanvas";
import {
  ALL_PET_STATES,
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

  useEffect(() => {
    if (selectedPet) {
      setDraftManifest(structuredClone(selectedPet.manifest));
    }
  }, [selectedPet?.id, pets.length]);

  const currentAnim: StateAnimation | undefined =
    draftManifest?.states[previewState];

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
      await onSaveConfig({ ...config, activePetId: imported.id });
      setNotice(`Imported "${imported.name}" (${imported.id})!`);
    } catch (err) {
      setNotice(`Import error: ${String(err)}`);
    }
  };

  const handleExportPetpack = async () => {
    if (!selectedPet || selectedPet.builtin) {
      setNotice("Clone the built-in pet into a custom pet first to export it.");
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
    // Copy built-in PNGs or start cleanly by fetching default assets into the custom pet folder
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
      setNotice(`Created custom pet "${cloned.name}"! You can now replace sprites/GIFs per state.`);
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
      {/* Pet Library + Import/Export */}
      <section className="rounded-2xl border border-[#252a3b] bg-[#151822] p-5">
        <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
          <div>
            <h3 className="text-sm font-semibold text-white">Pet Library</h3>
            <p className="text-xs text-[#848ea6]">
              Switch your desktop companion or share portable{" "}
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

        {notice && (
          <p className="mb-3 rounded-lg bg-[#4fd180]/10 px-3 py-2 font-mono text-xs text-[#7be495]">
            {notice}
          </p>
        )}

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
          {pets.map((pet) => {
            const isActive = config.activePetId === pet.id;
            const isSelected = selectedPet?.id === pet.id;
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
                <div className="flex items-center justify-between">
                  <span className="text-sm font-semibold text-white">
                    {pet.name}
                  </span>
                  {pet.builtin && (
                    <span className="rounded bg-[#252a3b] px-1.5 py-0.5 font-mono text-[10px] text-[#9aa3ba]">
                      built-in
                    </span>
                  )}
                </div>
                <p className="mt-0.5 text-xs text-[#848ea6]">by {pet.author}</p>
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    onSaveConfig({ ...config, activePetId: pet.id });
                  }}
                  className={`mt-3 w-full rounded-lg py-1.5 text-xs font-semibold transition ${
                    isActive
                      ? "bg-[#4fd180]/20 text-[#7be495]"
                      : "bg-[#252a3b] text-white hover:bg-[#4fd180] hover:text-[#0e1017]"
                  }`}
                >
                  {isActive ? "Active on Desktop" : "Set Active"}
                </button>
              </div>
            );
          })}
        </div>
      </section>

      {/* Live Preview & Animation Studio */}
      {selectedPet && draftManifest && (
        <section className="grid grid-cols-1 gap-5 lg:grid-cols-12">
          {/* Left: Live Sprite Stage */}
          <div className="flex flex-col items-center justify-between rounded-2xl border border-[#252a3b] bg-[#151822] p-5 lg:col-span-5">
            <div className="w-full">
              <div className="flex items-center justify-between">
                <h4 className="text-sm font-semibold text-white">Live Preview</h4>
                <span className="font-mono text-xs text-[#6ee2f5]">
                  {previewState}
                </span>
              </div>
              <div className="mt-4 flex h-48 items-center justify-center rounded-xl border border-dashed border-[#333950] bg-[#0e1017]">
                <SpriteCanvas
                  petId={selectedPet.id}
                  manifest={draftManifest}
                  state={previewState}
                  scale={config.petScale}
                />
              </div>
            </div>

            <div className="mt-4 w-full space-y-3">
              <div className="flex flex-wrap gap-1.5">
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

              <div>
                <label className="mb-1 flex justify-between text-xs text-[#9aa3ba]">
                  <span>Desktop Pet Scale</span>
                  <span className="font-mono text-[#7be495]">
                    {config.petScale.toFixed(2)}x
                  </span>
                </label>
                <input
                  type="range"
                  min={1}
                  max={3}
                  step={0.25}
                  value={config.petScale}
                  onChange={(e) =>
                    onSaveConfig({
                      ...config,
                      petScale: Number(e.target.value),
                    })
                  }
                  className="w-full accent-[#4fd180]"
                />
              </div>
            </div>
          </div>

          {/* Right: State Animation & Persona Editor */}
          <div className="space-y-4 rounded-2xl border border-[#252a3b] bg-[#151822] p-5 lg:col-span-7">
            <div className="flex items-center justify-between">
              <div>
                <h4 className="text-sm font-semibold text-white">
                  Animation &amp; Persona Editor
                </h4>
                {selectedPet.builtin && (
                  <p className="text-xs text-[#f6c967]">
                    Built-in pet is read-only. Click &ldquo;Clone to Customize&rdquo;
                    above to edit sprites, GIFs, FPS, or personality.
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
