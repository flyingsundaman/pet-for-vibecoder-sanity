use crate::models::{PetManifest, PetPersonality, PetSummary, StateAnimation};
use base64::Engine;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub const BUILTIN_PET_ID: &str = "vibe-cat-default";
pub const BUILTIN_PET_IDS: &[&str] = &[
    "vibe-cat-default",
    "spike-hedgehog",
    "mizu-duck",
    "pixel-shiba",
];
const MAX_PETPACK_FILE_BYTES: u64 = 15 * 1024 * 1024; // 15 MB per file
const MAX_PETPACK_TOTAL_BYTES: u64 = 32 * 1024 * 1024; // 32 MB total decompressed
const MAX_MANIFEST_BYTES: u64 = 256 * 1024; // 256 KB manifest cap
const MAX_PETPACK_ENTRIES: usize = 64;
const ALLOWED_EXTENSIONS: &[&str] = &["png", "webp", "gif", "apng", "wav", "ogg", "json"];

pub fn is_builtin_pet_id(id: &str) -> bool {
    BUILTIN_PET_IDS.contains(&id)
}

pub fn pets_root_dir(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("pets")
}

fn standard_8_states() -> HashMap<String, StateAnimation> {
    let mut states = HashMap::new();
    let specs = [
        ("idle", 4, 4, true),
        ("walk", 4, 7, true),
        ("coding", 4, 8, true),
        ("thinking", 4, 5, true),
        ("celebrate", 4, 8, false),
        ("error", 4, 7, false),
        ("sleep", 2, 2, true),
        ("talk", 2, 6, true),
    ];
    for (name, frames, fps, loop_anim) in specs {
        states.insert(
            name.to_string(),
            StateAnimation::Spritesheet {
                file: format!("{name}.png"),
                frame_width: 64,
                frame_height: 64,
                frames,
                fps,
                loop_anim,
            },
        );
    }
    states
}

fn make_canned(entries: &[(&str, &[&str])]) -> HashMap<String, Vec<String>> {
    entries
        .iter()
        .map(|(k, vals)| (k.to_string(), vals.iter().map(|s| s.to_string()).collect()))
        .collect()
}

pub fn builtin_default_manifest() -> PetManifest {
    builtin_manifests().into_iter().next().unwrap()
}

pub fn builtin_manifests() -> Vec<PetManifest> {
    vec![
        PetManifest {
            schema_version: 1,
            id: "vibe-cat-default".into(),
            name: "Byte the Vibe Cat".into(),
            author: "flyingsundaman".into(),
            default_scale: 2.0,
            personality: PetPersonality {
                system_prompt: "You are Byte, a calm, slightly witty senior-dev cat desktop pet. Help the developer stay sane while coding. Reply in 1-2 short, practical sentences.".into(),
                canned_responses: make_canned(&[
                    ("thinking", &["Agent's cooking... grab a sip of water.", "Compiling thoughts. Stay chill."]),
                    ("done", &["Ship it! Agent finished — time to inspect the diff.", "Green light! Your agent wrapped up."]),
                    ("error", &["Oof, red text. Breathe and check the first stack frame.", "Hit a snag. Click me to rubber-duck it."]),
                    ("needs_approval", &["Heads up — your coding agent is waiting on your approval!", "Ping! Agent needs a quick OK."]),
                    ("break", &["Long coding streak! Drink water & look 20ft away for 20s.", "Posture & stretch check — your spine thanks you."]),
                    ("chat_fallback", &["Meow! Add an API key or Ollama URL in Control Hub -> AI to chat with an LLM.", "Rubber-duck mode: explain the bug out loud!"]),
                ]),
            },
            states: standard_8_states(),
        },
        PetManifest {
            schema_version: 1,
            id: "spike-hedgehog".into(),
            name: "Spike the Hedgecoder".into(),
            author: "flyingsundaman".into(),
            default_scale: 2.0,
            personality: PetPersonality {
                system_prompt: "You are Spike, a sharp, upbeat pixel hedgehog terminal companion wearing a cyan bowtie. Give punchy, encouraging 1-2 sentence dev replies.".into(),
                canned_responses: make_canned(&[
                    ("thinking", &["Quills up! Agent is crunching tokens...", "Scanning the codebase at turbo speed."]),
                    ("done", &["Clean run! All quills aligned — ready to review.", "Task nailed! Go peek at the diff."]),
                    ("error", &["Prickly stack trace! Let's isolate the smallest repro.", "Red alert — don't panic, read line 1."]),
                    ("needs_approval", &["Hey! Your agent paused for your green light.", "Approval ping from your terminal!"]),
                    ("break", &["Uncurl from the keyboard! Hydrate & stretch for 30s.", "Eye break check — look away from the monitor."]),
                    ("chat_fallback", &["Add Ollama or an API key in AI Pet tab for smart replies!", "Tell me what you expected vs what actually happened."]),
                ]),
            },
            states: standard_8_states(),
        },
        PetManifest {
            schema_version: 1,
            id: "mizu-duck".into(),
            name: "Quack the Rubber Duck".into(),
            author: "flyingsundaman".into(),
            default_scale: 2.0,
            personality: PetPersonality {
                system_prompt: "You are Quack, a deadpan rubber-duck debugger wearing pixel shades. Ask one sharp clarifying question or give a dry 1-2 sentence debugging hint.".into(),
                canned_responses: make_canned(&[
                    ("thinking", &["Quack... agent is thinking so you don't have to.", "Processing... don't touch the keyboard yet."]),
                    ("done", &["Quack! Agent finished. Trust, but verify the diff.", "Done and dusted. Tests green?"]),
                    ("error", &["Classic bug. Explain your assumption to the duck.", "Quack — error spotted. Check the inputs first."]),
                    ("needs_approval", &["Quack! Agent wants permission before running that.", "Approval needed in your agent window."]),
                    ("break", &["Even rubber ducks float away sometimes. Drink water!", "20-20-20 break: blink and hydrate."]),
                    ("chat_fallback", &["Quack! Explain the bug line by line — you'll spot it.", "Hook up Ollama or BYOK in AI Pet tab to upgrade my brain."]),
                ]),
            },
            states: standard_8_states(),
        },
        PetManifest {
            schema_version: 1,
            id: "pixel-shiba".into(),
            name: "Kibo the Shiba".into(),
            author: "flyingsundaman".into(),
            default_scale: 2.0,
            personality: PetPersonality {
                system_prompt: "You are Kibo, an enthusiastic, loyal pixel Shiba Inu coding buddy wearing a red scarf. Keep morale high and replies practical in 1-2 short sentences.".into(),
                canned_responses: make_canned(&[
                    ("thinking", &["Woof! Watching the agent cook...", "Good things compiling! Hold tight."]),
                    ("done", &["Much green! Very ship! Agent is done!", "Woof! Ready for your review!"]),
                    ("error", &["Ruff build! We'll squash this bug together.", "Error found — take a breath and check the logs."]),
                    ("needs_approval", &["Bork! Your agent needs an approval click!", "Heads up! Waiting on your OK."]),
                    ("break", &["Walkies time! Stand up, stretch, and sip some water.", "Good devs take breaks — 20s eye rest!"]),
                    ("chat_fallback", &["Woof! Connect Ollama or an API key in AI Pet tab to chat!", "Tell Kibo what's stuck — I'm all ears!"]),
                ]),
            },
            states: standard_8_states(),
        },
    ]
}

pub fn sanitize_pet_id(raw: &str) -> Result<String, String> {
    let cleaned: String = raw
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('-').to_string();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return Err("Pet ID must be 1..64 alphanumeric/dash characters".into());
    }
    Ok(trimmed)
}

pub fn validate_manifest(manifest: &PetManifest) -> Result<(), String> {
    if manifest.schema_version != 1 {
        return Err(format!(
            "Unsupported petpack schemaVersion: {}",
            manifest.schema_version
        ));
    }
    sanitize_pet_id(&manifest.id)?;
    if manifest.name.trim().is_empty() {
        return Err("Pet name cannot be empty".into());
    }
    if !manifest.states.contains_key("idle") {
        return Err("Pet manifest must define at least an 'idle' state".into());
    }
    for (state, anim) in &manifest.states {
        let file = match anim {
            StateAnimation::Spritesheet {
                file,
                frame_width,
                frame_height,
                frames,
                fps,
                ..
            } => {
                if *frame_width == 0 || *frame_height == 0 || *frames == 0 || *fps == 0 {
                    return Err(format!(
                        "State '{state}' has zero frame dimensions, frame count, or FPS"
                    ));
                }
                file
            }
            StateAnimation::Gif { file } => file,
        };
        if file.contains("..") || file.contains('/') || file.contains('\\') {
            return Err(format!("Unsafe asset path in state '{state}': {file}"));
        }
    }
    Ok(())
}

pub fn list_pets(app_data_dir: &Path) -> Vec<PetSummary> {
    let mut pets: Vec<PetSummary> = builtin_manifests()
        .into_iter()
        .map(|m| PetSummary {
            id: m.id.clone(),
            name: m.name.clone(),
            author: m.author.clone(),
            builtin: true,
            base_dir: None,
            manifest: m,
        })
        .collect();

    let root = pets_root_dir(app_data_dir);
    let Ok(entries) = fs::read_dir(&root) else {
        return pets;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let manifest_path = path.join("manifest.json");
        if let Ok(raw) = fs::read_to_string(&manifest_path) {
            if let Ok(manifest) = serde_json::from_str::<PetManifest>(&raw) {
                if validate_manifest(&manifest).is_ok() {
                    pets.push(PetSummary {
                        id: manifest.id.clone(),
                        name: manifest.name.clone(),
                        author: manifest.author.clone(),
                        builtin: false,
                        base_dir: Some(path.to_string_lossy().to_string()),
                        manifest,
                    });
                }
            }
        }
    }

    pets
}

pub fn import_petpack(zip_path: &Path, app_data_dir: &Path) -> Result<PetSummary, String> {
    let file = File::open(zip_path).map_err(|e| format!("Cannot open .petpack file: {e}"))?;
    let mut archive =
        ZipArchive::new(file).map_err(|e| format!("Invalid .petpack zip archive: {e}"))?;

    if archive.is_empty() || archive.len() > MAX_PETPACK_ENTRIES {
        return Err(format!(
            "Petpack must contain between 1 and {MAX_PETPACK_ENTRIES} files"
        ));
    }

    // First validate all entries against zip-slip, extension whitelist, and size limits
    let mut manifest_raw: Option<String> = None;
    let mut declared_total: u64 = 0;
    for i in 0..archive.len() {
        let entry = archive
            .by_index(i)
            .map_err(|e| format!("Failed reading zip entry: {e}"))?;
        if entry.is_dir() {
            continue;
        }
        let Some(safe_path) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            return Err(format!(
                "Security error: zip-slip path detected ({})",
                entry.name()
            ));
        };
        if safe_path.components().count() > 1 {
            return Err(format!(
                "Nested folders not allowed inside .petpack ({})",
                safe_path.display()
            ));
        }
        if entry.size() > MAX_PETPACK_FILE_BYTES {
            return Err(format!("Entry '{}' exceeds 15 MB limit", entry.name()));
        }
        declared_total = declared_total.saturating_add(entry.size());
        if declared_total > MAX_PETPACK_TOTAL_BYTES {
            return Err("Petpack total extracted size exceeds 32 MB limit".into());
        }
        let ext = safe_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        if !ALLOWED_EXTENSIONS.contains(&ext.as_str()) {
            return Err(format!("Disallowed file type in .petpack: .{}", ext));
        }

        if safe_path.file_name().and_then(|n| n.to_str()) == Some("manifest.json") {
            let mut limited = entry.take(MAX_MANIFEST_BYTES + 1);
            let mut s = String::new();
            limited
                .read_to_string(&mut s)
                .map_err(|e| format!("Cannot read manifest.json: {e}"))?;
            if s.len() as u64 > MAX_MANIFEST_BYTES {
                return Err("manifest.json exceeds 256 KB limit".into());
            }
            manifest_raw = Some(s);
        }
    }

    let manifest_str =
        manifest_raw.ok_or_else(|| "Missing manifest.json in .petpack archive".to_string())?;
    let mut manifest: PetManifest = serde_json::from_str(&manifest_str)
        .map_err(|e| format!("Invalid manifest.json format: {e}"))?;

    let safe_id = sanitize_pet_id(&manifest.id)?;
    if is_builtin_pet_id(&safe_id) {
        manifest.id = format!("{safe_id}-custom");
    } else {
        manifest.id = safe_id;
    }
    validate_manifest(&manifest)?;

    let dest_dir = pets_root_dir(app_data_dir).join(&manifest.id);
    fs::create_dir_all(&dest_dir).map_err(|e| format!("Cannot create pet directory: {e}"))?;

    let mut actual_total: u64 = 0;
    for i in 0..archive.len() {
        let entry = archive
            .by_index(i)
            .map_err(|e| format!("Failed extracting zip entry: {e}"))?;
        if entry.is_dir() {
            continue;
        }
        let safe_name = entry
            .enclosed_name()
            .and_then(|p| p.file_name().map(|n| n.to_os_string()))
            .ok_or_else(|| "Unsafe file name during extraction".to_string())?;
        let out_path = dest_dir.join(safe_name);
        let mut out_file =
            File::create(&out_path).map_err(|e| format!("Failed creating extracted file: {e}"))?;
        let mut limited = entry.take(MAX_PETPACK_FILE_BYTES + 1);
        let written = std::io::copy(&mut limited, &mut out_file)
            .map_err(|e| format!("Failed writing extracted file: {e}"))?;
        if written > MAX_PETPACK_FILE_BYTES {
            drop(out_file);
            let _ = fs::remove_dir_all(&dest_dir);
            return Err("Security error: extracted file exceeded 15 MB limit".into());
        }
        actual_total = actual_total.saturating_add(written);
        if actual_total > MAX_PETPACK_TOTAL_BYTES {
            drop(out_file);
            let _ = fs::remove_dir_all(&dest_dir);
            return Err("Security error: total extracted petpack exceeded 32 MB limit".into());
        }
    }

    // Rewrite normalized manifest.json
    let normalized = serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("Failed serializing manifest: {e}"))?;
    fs::write(dest_dir.join("manifest.json"), normalized)
        .map_err(|e| format!("Failed writing manifest.json: {e}"))?;

    Ok(PetSummary {
        id: manifest.id.clone(),
        name: manifest.name.clone(),
        author: manifest.author.clone(),
        builtin: false,
        base_dir: Some(dest_dir.to_string_lossy().to_string()),
        manifest,
    })
}

pub fn export_petpack(pet_dir: &Path, dest_zip: &Path) -> Result<String, String> {
    if !pet_dir.join("manifest.json").exists() {
        return Err("Pet directory is missing manifest.json".into());
    }
    let file =
        File::create(dest_zip).map_err(|e| format!("Cannot create destination .petpack: {e}"))?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    let entries =
        fs::read_dir(pet_dir).map_err(|e| format!("Cannot read pet directory: {e}"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| "Invalid UTF-8 file name".to_string())?;
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        if !ALLOWED_EXTENSIONS.contains(&ext.as_str()) {
            continue;
        }
        zip.start_file(name, options)
            .map_err(|e| format!("Failed adding {name} to zip: {e}"))?;
        let bytes = fs::read(&path).map_err(|e| format!("Failed reading {name}: {e}"))?;
        zip.write_all(&bytes)
            .map_err(|e| format!("Failed writing {name} into zip: {e}"))?;
    }

    zip.finish()
        .map_err(|e| format!("Failed finalizing .petpack archive: {e}"))?;
    Ok(dest_zip.to_string_lossy().to_string())
}

/// Saves or updates a custom pet's manifest and optional state asset from base64 data.
pub fn save_custom_pet_manifest(
    app_data_dir: &Path,
    mut manifest: PetManifest,
) -> Result<PetSummary, String> {
    let safe_id = sanitize_pet_id(&manifest.id)?;
    if is_builtin_pet_id(&safe_id) {
        return Err("Built-in pet cannot be overwritten directly; clone it with a new ID first".into());
    }
    manifest.id = safe_id;
    validate_manifest(&manifest)?;

    let dest_dir = pets_root_dir(app_data_dir).join(&manifest.id);
    fs::create_dir_all(&dest_dir).map_err(|e| format!("Cannot create pet dir: {e}"))?;
    let json = serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("Failed serializing manifest: {e}"))?;
    fs::write(dest_dir.join("manifest.json"), json)
        .map_err(|e| format!("Failed saving manifest.json: {e}"))?;

    Ok(PetSummary {
        id: manifest.id.clone(),
        name: manifest.name.clone(),
        author: manifest.author.clone(),
        builtin: false,
        base_dir: Some(dest_dir.to_string_lossy().to_string()),
        manifest,
    })
}

pub fn save_state_asset_file(
    app_data_dir: &Path,
    pet_id: &str,
    filename: &str,
    data_base64: &str,
) -> Result<String, String> {
    let safe_id = sanitize_pet_id(pet_id)?;
    if is_builtin_pet_id(&safe_id) {
        return Err("Cannot upload files into built-in pet; create a custom pet first".into());
    }
    if filename.contains("..") || filename.contains('/') || filename.contains('\\') {
        return Err("Invalid filename".into());
    }
    let ext = Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    if !matches!(ext.as_str(), "png" | "webp" | "gif" | "apng") {
        return Err("Asset must be .png, .webp, .gif, or .apng".into());
    }

    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data_base64)
        .map_err(|e| format!("Invalid base64 asset data: {e}"))?;
    if bytes.len() as u64 > MAX_PETPACK_FILE_BYTES {
        return Err("Asset exceeds 15 MB limit".into());
    }

    let dest_dir = pets_root_dir(app_data_dir).join(&safe_id);
    fs::create_dir_all(&dest_dir).map_err(|e| format!("Cannot create pet dir: {e}"))?;
    let out_path = dest_dir.join(filename);
    fs::write(&out_path, bytes).map_err(|e| format!("Failed writing asset file: {e}"))?;

    Ok(out_path.to_string_lossy().to_string())
}

pub fn read_pet_asset_data_url(
    app_data_dir: &Path,
    pet_id: &str,
    filename: &str,
) -> Result<String, String> {
    let safe_id = sanitize_pet_id(pet_id)?;
    if filename.contains("..") || filename.contains('/') || filename.contains('\\') {
        return Err("Invalid filename".into());
    }
    let path = pets_root_dir(app_data_dir).join(safe_id).join(filename);
    let bytes = fs::read(&path).map_err(|e| format!("Asset not found: {e}"))?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_lowercase();
    let mime = match ext.as_str() {
        "gif" => "image/gif",
        "webp" => "image/webp",
        "apng" => "image/apng",
        _ => "image/png",
    };
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(format!("data:{mime};base64,{encoded}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn rejects_zip_slip_petpack() {
        let dir = tempdir().unwrap();
        let bad_zip = dir.path().join("evil.petpack");
        {
            let file = File::create(&bad_zip).unwrap();
            let mut zw = ZipWriter::new(file);
            let opts = SimpleFileOptions::default();
            zw.start_file("../escape.png", opts).unwrap();
            zw.write_all(b"evil").unwrap();
            zw.finish().unwrap();
        }
        let err = import_petpack(&bad_zip, dir.path()).unwrap_err();
        assert!(err.contains("zip-slip"));
    }

    #[test]
    fn export_and_reimport_petpack_roundtrip() {
        let dir = tempdir().unwrap();
        let mut manifest = builtin_default_manifest();
        manifest.id = "pixel-fox".into();
        manifest.name = "Pixel Fox".into();
        manifest.states.clear();
        manifest.states.insert(
            "idle".into(),
            StateAnimation::Gif {
                file: "idle.gif".into(),
            },
        );

        save_custom_pet_manifest(dir.path(), manifest.clone()).unwrap();
        let dummy_gif_b64 = base64::engine::general_purpose::STANDARD.encode(b"GIF89a");
        save_state_asset_file(dir.path(), "pixel-fox", "idle.gif", &dummy_gif_b64).unwrap();

        let exported = dir.path().join("pixel-fox.petpack");
        let pet_dir = pets_root_dir(dir.path()).join("pixel-fox");
        export_petpack(&pet_dir, &exported).unwrap();

        let import_root = tempdir().unwrap();
        let summary = import_petpack(&exported, import_root.path()).unwrap();
        assert_eq!(summary.id, "pixel-fox");
        assert_eq!(summary.name, "Pixel Fox");
        assert!(pets_root_dir(import_root.path())
            .join("pixel-fox")
            .join("idle.gif")
            .exists());
    }

    #[test]
    fn rejects_oversized_manifest_in_petpack() {
        let dir = tempdir().unwrap();
        let big_zip = dir.path().join("huge-manifest.petpack");
        {
            let file = File::create(&big_zip).unwrap();
            let mut zw = ZipWriter::new(file);
            let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
            zw.start_file("manifest.json", opts).unwrap();
            let huge = "a".repeat((MAX_MANIFEST_BYTES as usize) + 1024);
            zw.write_all(huge.as_bytes()).unwrap();
            zw.finish().unwrap();
        }
        let err = import_petpack(&big_zip, dir.path()).unwrap_err();
        assert!(err.contains("256 KB"));
    }
}
