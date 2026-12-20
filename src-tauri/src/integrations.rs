use crate::models::PetState;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IntegrationStatus {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub detected: bool,
    pub connected: bool,
    pub config_path: String,
    pub default_process: Option<String>,
    pub default_title_hint: Option<String>,
    pub default_state: PetState,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IntegrationActionResult {
    pub id: String,
    pub connected: bool,
    pub message: String,
    pub config_path: String,
    pub helper_script: String,
}

pub fn home_dir_or_fallback() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("."))
}

pub fn vibepet_scripts_dir(home: &Path) -> PathBuf {
    home.join(".vibepet")
}

/// Escapes a string for PowerShell single-quoted literals (never expands `$`, backticks, or `"`)
/// and strips control characters / newlines.
fn ps_single_quote(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| !matches!(c, '\r' | '\n' | '\0'))
        .collect();
    format!("'{}'", cleaned.replace('\'', "''"))
}

/// Escapes a string for POSIX sh single-quoted literals and strips control characters / newlines.
fn sh_single_quote(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| !matches!(c, '\r' | '\n' | '\0'))
        .collect();
    format!("'{}'", cleaned.replace('\'', "'\\''"))
}

/// Quotes a file path for Windows `cmd.exe` (which does NOT treat single quotes as quoting delimiters).
fn cmd_double_quote_path(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| !matches!(c, '\r' | '\n' | '\0' | '"'))
        .collect();
    format!("\"{cleaned}\"")
}

/// Quotes a hook parameter for Windows `cmd.exe` -> PowerShell safely, neutralizing metacharacters.
fn cmd_double_quote_arg(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| !matches!(c, '\r' | '\n' | '\0' | '"' | '`' | '$'))
        .map(|c| match c {
            '%' | '^' | '&' | '|' | '<' | '>' => ' ',
            other => other,
        })
        .collect();
    format!("\"{cleaned}\"")
}

/// Writes cross-platform, silent, zero-dependency notifier helper scripts into `~/.vibepet/`.
/// Passing `-JsonOut` (or `--json-out`) emits `{}` to stdout so strict JSON-hook agents
/// (Antigravity, Gemini CLI, Cursor) never fail hook parsing.
/// Passing `-CheckStopStdin` (or `--check-stop-stdin`) inspects Antigravity `Stop` stdin JSON
/// and maps `terminationReason == "ERROR"` (or non-empty `error`) to event `"error"`.
pub fn ensure_helper_scripts(
    home: &Path,
    port: u16,
    token: Option<&str>,
) -> Result<(PathBuf, PathBuf, PathBuf), String> {
    let dir = vibepet_scripts_dir(home);
    fs::create_dir_all(&dir).map_err(|e| format!("Cannot create ~/.vibepet dir: {e}"))?;

    let token_val = token.unwrap_or("").trim();
    let ps_token = ps_single_quote(token_val);

    let ps1_path = dir.join("notify.ps1");
    let ps1_content = format!(
        r#"param(
  [string]$Source = 'cli',
  [string]$Event = 'done',
  [string]$Message = '',
  [switch]$JsonOut,
  [switch]$CheckStopStdin
)
$ErrorActionPreference = 'SilentlyContinue'
if ($CheckStopStdin -and [Console]::IsInputRedirected) {{
  try {{
    $rawIn = [Console]::In.ReadToEnd()
    if ($rawIn) {{
      $obj = $rawIn | ConvertFrom-Json
      if ($obj.terminationReason -eq 'ERROR' -or ($obj.error -and [string]$obj.error -ne '')) {{
        $Event = 'error'
        $Message = 'Antigravity hit an error.'
      }}
    }}
  }} catch {{}}
}}
$headers = @{{ 'Content-Type' = 'application/json' }}
$token = {ps_token}
if ($token -ne '') {{ $headers['X-Pet-Token'] = $token }}
$body = @{{ source = $Source; event = $Event; message = $Message }} | ConvertTo-Json -Compress
try {{
  Invoke-RestMethod -Method Post -Uri 'http://127.0.0.1:{port}/event' -Headers $headers -Body $body -TimeoutSec 2 | Out-Null
}} catch {{}}
if ($JsonOut) {{ Write-Output '{{}}' }}
exit 0
"#
    );
    fs::write(&ps1_path, ps1_content)
        .map_err(|e| format!("Cannot write notify.ps1: {e}"))?;

    // Dedicated Codex CLI notify handler (parses argv JSON sent by `codex`)
    let codex_ps1_path = dir.join("codex-notify.ps1");
    let codex_ps1_content = format!(
        r#"param([string]$Payload = '')
$ErrorActionPreference = 'SilentlyContinue'
$ev = 'done'
$msg = 'Codex finished a turn!'
try {{
  if ($Payload) {{
    $obj = $Payload | ConvertFrom-Json
    if ($obj.type -match 'approval') {{
      $ev = 'needs_approval'
      $msg = 'Codex needs your approval!'
    }} elseif ($obj.type -match 'error|fail') {{
      $ev = 'error'
      $msg = 'Codex hit an error.'
    }} elseif ($obj.'last-assistant-message') {{
      $raw = [string]$obj.'last-assistant-message'
      if ($raw.Length -gt 90) {{ $raw = $raw.Substring(0, 90) + '...' }}
      $msg = 'Codex: ' + $raw
    }}
  }}
}} catch {{}}
$headers = @{{ 'Content-Type' = 'application/json' }}
$token = {ps_token}
if ($token -ne '') {{ $headers['X-Pet-Token'] = $token }}
$body = @{{ source = 'codex'; event = $ev; message = $msg }} | ConvertTo-Json -Compress
try {{
  Invoke-RestMethod -Method Post -Uri 'http://127.0.0.1:{port}/event' -Headers $headers -Body $body -TimeoutSec 2 | Out-Null
}} catch {{}}
"#
    );
    fs::write(&codex_ps1_path, codex_ps1_content)
        .map_err(|e| format!("Cannot write codex-notify.ps1: {e}"))?;

    let sh_path = dir.join("notify.sh");
    let sh_token_line = if token_val.is_empty() {
        "TOKEN=''".to_string()
    } else {
        format!("TOKEN={}", sh_single_quote(token_val))
    };
    let sh_content = format!(
        r#"#!/usr/bin/env sh
SOURCE="${{1:-cli}}"
EVENT="${{2:-done}}"
MSG="${{3:-}}"
JSON_OUT="${{4:-}}"
CHECK_STOP="${{5:-}}"
{sh_token_line}
if [ "$CHECK_STOP" = "--check-stop-stdin" ] && [ ! -t 0 ]; then
  STDIN_DATA="$(cat 2>/dev/null || true)"
  case "$STDIN_DATA" in
    *'"terminationReason":"ERROR"'*|*'"terminationReason": "ERROR"'*)
      EVENT='error'
      MSG='Antigravity hit an error.'
      ;;
  esac
fi
json_escape() {{
  printf '%s' "$1" | sed 's/\\/\\\\/g; s/"/\\"/g' | tr '\r\n' '  '
}}
ESC_SRC="$(json_escape "$SOURCE")"
ESC_EVT="$(json_escape "$EVENT")"
ESC_MSG="$(json_escape "$MSG")"
PAYLOAD="{{\"source\":\"$ESC_SRC\",\"event\":\"$ESC_EVT\",\"message\":\"$ESC_MSG\"}}"
if [ -n "$TOKEN" ]; then
  curl -s -m 2 -X POST "http://127.0.0.1:{port}/event" \
    -H "Content-Type: application/json" \
    -H "X-Pet-Token: $TOKEN" \
    -d "$PAYLOAD" >/dev/null 2>&1 || true
else
  curl -s -m 2 -X POST "http://127.0.0.1:{port}/event" \
    -H "Content-Type: application/json" \
    -d "$PAYLOAD" >/dev/null 2>&1 || true
fi
if [ "$JSON_OUT" = "--json-out" ]; then
  printf '{{}}\n'
fi
exit 0
"#
    );
    fs::write(&sh_path, sh_content).map_err(|e| format!("Cannot write notify.sh: {e}"))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = fs::metadata(&sh_path) {
            let mut perms = meta.permissions();
            perms.set_mode(0o755);
            let _ = fs::set_permissions(&sh_path, perms);
        }
    }

    Ok((ps1_path, codex_ps1_path, sh_path))
}

/// Refreshes existing `~/.vibepet` notifier scripts when the user updates webhook port/token.
pub fn refresh_helper_scripts_if_present(home: &Path, port: u16, token: Option<&str>) {
    if vibepet_scripts_dir(home).exists() {
        let _ = ensure_helper_scripts(home, port, token);
    }
}

fn build_hook_command_for_os(
    home: &Path,
    source: &str,
    event: &str,
    message: &str,
    json_out: bool,
    check_stop_stdin: bool,
    is_windows: bool,
) -> String {
    let scripts_dir = vibepet_scripts_dir(home);
    if is_windows {
        let ps1 = scripts_dir.join("notify.ps1");
        let json_flag = if json_out { " -JsonOut" } else { "" };
        let stop_flag = if check_stop_stdin {
            " -CheckStopStdin"
        } else {
            ""
        };
        format!(
            "powershell -NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File {} -Source {} -Event {} -Message {}{}{}",
            cmd_double_quote_path(&ps1.to_string_lossy()),
            cmd_double_quote_arg(source),
            cmd_double_quote_arg(event),
            cmd_double_quote_arg(message),
            json_flag,
            stop_flag
        )
    } else {
        let sh = scripts_dir.join("notify.sh");
        let json_flag = if json_out { " --json-out" } else { "" };
        let stop_flag = if check_stop_stdin {
            " --check-stop-stdin"
        } else {
            ""
        };
        format!(
            "{} {} {} {}{}{}",
            sh_single_quote(&sh.to_string_lossy()),
            sh_single_quote(source),
            sh_single_quote(event),
            sh_single_quote(message),
            json_flag,
            stop_flag
        )
    }
}

fn build_hook_command(
    home: &Path,
    source: &str,
    event: &str,
    message: &str,
    json_out: bool,
) -> String {
    build_hook_command_for_os(
        home,
        source,
        event,
        message,
        json_out,
        false,
        cfg!(target_os = "windows"),
    )
}

fn build_antigravity_hook_command(
    home: &Path,
    event: &str,
    message: &str,
    check_stop_stdin: bool,
) -> String {
    build_hook_command_for_os(
        home,
        "antigravity",
        event,
        message,
        true,
        check_stop_stdin,
        cfg!(target_os = "windows"),
    )
}

fn is_vibepet_entry(val: &Value) -> bool {
    let s = val.to_string();
    s.contains(".vibepet") || (s.contains("127.0.0.1:") && s.contains("/event"))
}

fn is_vibepet_antigravity_entry(val: &Value) -> bool {
    is_vibepet_entry(val) && val.to_string().to_lowercase().contains("antigravity")
}

fn file_contains_vibepet(path: &Path) -> bool {
    fs::read_to_string(path)
        .map(|raw| raw.contains(".vibepet") || raw.contains("/event"))
        .unwrap_or(false)
}

fn is_antigravity_native_connected(agy_hooks: &Path) -> bool {
    let Ok(raw) = fs::read_to_string(agy_hooks) else {
        return false;
    };
    let Ok(root) = serde_json::from_str::<Value>(&raw) else {
        return false;
    };
    let Some(group) = root.get("vibepet").and_then(|v| v.as_object()) else {
        return false;
    };
    if group.get("enabled").and_then(|v| v.as_bool()) == Some(false) {
        return false;
    }
    ["PreInvocation", "PreToolUse", "Stop"].iter().any(|key| {
        group
            .get(*key)
            .and_then(|v| v.as_array())
            .is_some_and(|arr| !arr.is_empty())
    })
}

fn is_gemini_cli_connected(gemini_settings: &Path) -> bool {
    let Ok(raw) = fs::read_to_string(gemini_settings) else {
        return false;
    };
    let Ok(root) = serde_json::from_str::<Value>(&raw) else {
        return false;
    };
    let Some(hooks) = root.get("hooks").and_then(|v| v.as_object()) else {
        return false;
    };
    hooks.values().any(|val| {
        val.as_array().is_some_and(|arr| {
            arr.iter().any(|item| {
                let s = item.to_string().to_lowercase();
                is_vibepet_entry(item) && (s.contains("gemini-cli") || !s.contains("antigravity"))
            })
        })
    })
}

pub fn detect_integrations(home: &Path) -> Vec<IntegrationStatus> {
    let agy_hooks = home.join(".gemini").join("config").join("hooks.json");
    let gemini_settings = home.join(".gemini").join("settings.json");
    let agy_detected = home.join(".gemini").join("antigravity").exists()
        || home.join(".gemini").join("antigravity-cli").exists()
        || home.join(".gemini").join("antigravity-ide").exists()
        || agy_hooks.exists()
        || home.join(".gemini").exists();
    let agy_connected = is_antigravity_native_connected(&agy_hooks);

    let codex_toml = home.join(".codex").join("config.toml");
    let codex_detected = home.join(".codex").exists();
    let codex_connected = file_contains_vibepet(&codex_toml);

    let claude_settings = home.join(".claude").join("settings.json");
    let claude_detected = home.join(".claude").exists();
    let claude_connected = file_contains_vibepet(&claude_settings);

    let cursor_hooks = home.join(".cursor").join("hooks.json");
    let cursor_detected = home.join(".cursor").exists();
    let cursor_connected = file_contains_vibepet(&cursor_hooks);

    let gemini_detected = home.join(".gemini").exists();
    let gemini_connected = is_gemini_cli_connected(&gemini_settings);

    vec![
        IntegrationStatus {
            id: "antigravity".into(),
            name: "Google Antigravity (IDE & CLI)".into(),
            category: "IDE + Agent".into(),
            description: "Binds Antigravity.exe window + installs native hooks (PreInvocation, PreToolUse ask_question, Stop) in ~/.gemini/config/hooks.json.".into(),
            detected: agy_detected,
            connected: agy_connected,
            config_path: agy_hooks.to_string_lossy().to_string(),
            default_process: Some("Antigravity.exe".into()),
            default_title_hint: Some("Antigravity".into()),
            default_state: PetState::Coding,
        },
        IntegrationStatus {
            id: "codex".into(),
            name: "OpenAI Codex CLI".into(),
            category: "CLI Agent".into(),
            description: "Installs Codex `notify` hook in ~/.codex/config.toml (reacts to turn-complete & approval-required).".into(),
            detected: codex_detected,
            connected: codex_connected,
            config_path: codex_toml.to_string_lossy().to_string(),
            default_process: Some("WindowsTerminal.exe".into()),
            default_title_hint: Some("codex".into()),
            default_state: PetState::Coding,
        },
        IntegrationStatus {
            id: "claude_code".into(),
            name: "Claude Code".into(),
            category: "CLI Agent".into(),
            description: "Installs UserPromptSubmit, Stop, and Notification hooks in ~/.claude/settings.json.".into(),
            detected: claude_detected,
            connected: claude_connected,
            config_path: claude_settings.to_string_lossy().to_string(),
            default_process: Some("WindowsTerminal.exe".into()),
            default_title_hint: Some("claude".into()),
            default_state: PetState::Coding,
        },
        IntegrationStatus {
            id: "cursor".into(),
            name: "Cursor (IDE & CLI)".into(),
            category: "IDE + Agent".into(),
            description: "Binds Cursor.exe window + installs beforeSubmitPrompt & stop hooks in ~/.cursor/hooks.json.".into(),
            detected: cursor_detected,
            connected: cursor_connected,
            config_path: cursor_hooks.to_string_lossy().to_string(),
            default_process: Some("Cursor.exe".into()),
            default_title_hint: None,
            default_state: PetState::Coding,
        },
        IntegrationStatus {
            id: "gemini_cli".into(),
            name: "Gemini CLI".into(),
            category: "CLI Agent".into(),
            description: "Installs BeforeAgent, AfterAgent, and Notification hooks in ~/.gemini/settings.json.".into(),
            detected: gemini_detected,
            connected: gemini_connected,
            config_path: gemini_settings.to_string_lossy().to_string(),
            default_process: Some("WindowsTerminal.exe".into()),
            default_title_hint: Some("gemini".into()),
            default_state: PetState::Coding,
        },
    ]
}

fn patch_nested_json_hooks(
    path: &Path,
    events: &[(&str, String)],
    add: bool,
    include_version_1: bool,
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Cannot create config dir: {e}"))?;
    }

    let mut root: Value = if path.exists() {
        let raw = fs::read_to_string(path)
            .map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
        if raw.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(&raw)
                .map_err(|e| format!("Invalid JSON in {}: {e}", path.display()))?
        }
    } else if !add {
        return Ok(());
    } else {
        json!({})
    };

    let obj = root
        .as_object_mut()
        .ok_or_else(|| format!("Root of {} must be a JSON object", path.display()))?;

    if include_version_1 && add && !obj.contains_key("version") {
        obj.insert("version".into(), json!(1));
    }

    let hooks_val = obj.entry("hooks").or_insert_with(|| json!({}));
    let hooks_obj = hooks_val
        .as_object_mut()
        .ok_or_else(|| format!("hooks in {} must be a JSON object", path.display()))?;

    for (event_name, cmd) in events {
        let arr_val = hooks_obj.entry(*event_name).or_insert_with(|| json!([]));
        let arr = arr_val
            .as_array_mut()
            .ok_or_else(|| format!("hooks.{event_name} must be an array"))?;

        arr.retain(|item| !is_vibepet_entry(item));

        if add {
            if include_version_1 {
                // Cursor hooks.json schema uses flat objects `{ "command": "..." }`
                arr.push(json!({ "command": cmd }));
            } else {
                // Claude Code, Gemini CLI, and Antigravity hooks use matcher-group `{ "hooks": [{ "type": "command", "command": "..." }] }`
                arr.push(json!({
                    "hooks": [{
                        "type": "command",
                        "command": cmd
                    }]
                }));
            }
        }
    }

    let pretty = serde_json::to_string_pretty(&root)
        .map_err(|e| format!("Failed serializing {}: {e}", path.display()))?;
    fs::write(path, pretty).map_err(|e| format!("Failed writing {}: {e}", path.display()))?;
    Ok(())
}

/// Safely patches or removes VibePet's `notify = [...]` line in `~/.codex/config.toml`
/// while preserving all other user TOML settings and sections.
fn patch_codex_toml(path: &Path, codex_ps1: &Path, sh_path: &Path, add: bool) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Cannot create ~/.codex dir: {e}"))?;
    }

    let existing = if path.exists() {
        fs::read_to_string(path).map_err(|e| format!("Cannot read config.toml: {e}"))?
    } else if !add {
        return Ok(());
    } else {
        String::new()
    };

    // Strip any prior VibePet notify line (marked or referencing .vibepet)
    let mut lines: Vec<String> = existing
        .lines()
        .filter(|line| {
            let trimmed = line.trim();
            !(trimmed.starts_with("notify") && (trimmed.contains(".vibepet") || trimmed.contains("codex-notify")))
                && trimmed != "# VibePet Codex notify hook"
        })
        .map(|l| l.to_string())
        .collect();

    if add {
        let notify_line = if cfg!(target_os = "windows") {
            let escaped = codex_ps1.to_string_lossy().replace('\\', "\\\\");
            format!(
                "notify = [\"powershell\", \"-NoProfile\", \"-ExecutionPolicy\", \"Bypass\", \"-File\", \"{escaped}\"]"
            )
        } else {
            let escaped = sh_path.to_string_lossy().replace('\\', "\\\\");
            format!("notify = [\"{escaped}\", \"codex\", \"done\", \"Codex finished!\"]")
        };

        // Insert top-level `notify` before the first `[section]` header so TOML scopes stay valid
        let first_table_idx = lines
            .iter()
            .position(|l| l.trim_start().starts_with('['))
            .unwrap_or(lines.len());
        lines.insert(first_table_idx, notify_line);
        lines.insert(first_table_idx, "# VibePet Codex notify hook".into());
    }

    let mut out = lines.join("\n");
    if !out.ends_with('\n') && !out.is_empty() {
        out.push('\n');
    }
    fs::write(path, out).map_err(|e| format!("Cannot write ~/.codex/config.toml: {e}"))?;
    Ok(())
}

fn cleanup_legacy_antigravity_settings(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Ok(());
    }
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    if raw.trim().is_empty() {
        return Ok(());
    }
    let Ok(mut root) = serde_json::from_str::<Value>(&raw) else {
        return Ok(());
    };
    let mut changed = false;
    if let Some(obj) = root.as_object_mut() {
        if let Some(hooks_obj) = obj.get_mut("hooks").and_then(|v| v.as_object_mut()) {
            let keys: Vec<String> = hooks_obj.keys().cloned().collect();
            for key in keys {
                if let Some(arr) = hooks_obj.get_mut(&key).and_then(|v| v.as_array_mut()) {
                    let before = arr.len();
                    arr.retain(|item| !is_vibepet_antigravity_entry(item));
                    if arr.len() != before {
                        changed = true;
                    }
                    if arr.is_empty() && before > 0 {
                        hooks_obj.remove(&key);
                    }
                }
            }
            if changed && hooks_obj.is_empty() {
                obj.remove("hooks");
            }
        }
    }
    if changed {
        let pretty = serde_json::to_string_pretty(&root)
            .map_err(|e| format!("Failed serializing {}: {e}", path.display()))?;
        fs::write(path, pretty)
            .map_err(|e| format!("Failed writing {}: {e}", path.display()))?;
    }
    Ok(())
}

/// Patches `~/.gemini/config/hooks.json` using Google Antigravity's official native format:
/// top-level named hook group `"vibepet"` mapping directly to `PreInvocation`, `PreToolUse`, and `Stop`.
/// Also strips any legacy broken Gemini-CLI `"hooks": { "BeforeAgent", ... }` VibePet entries.
fn patch_antigravity_hooks(home: &Path, path: &Path, add: bool) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Cannot create config dir: {e}"))?;
    }

    let mut root: Value = if path.exists() {
        let raw = fs::read_to_string(path)
            .map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
        if raw.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(&raw)
                .map_err(|e| format!("Invalid JSON in {}: {e}", path.display()))?
        }
    } else if !add {
        return Ok(());
    } else {
        json!({})
    };

    let obj = root
        .as_object_mut()
        .ok_or_else(|| format!("Root of {} must be a JSON object", path.display()))?;

    // Clean up legacy Gemini-style `hooks.{BeforeAgent,AfterAgent,Notification}` entries left by older VibePet versions
    let mut remove_empty_legacy_hooks = false;
    if let Some(legacy_hooks) = obj.get_mut("hooks").and_then(|v| v.as_object_mut()) {
        for legacy_key in ["BeforeAgent", "AfterAgent", "Notification"] {
            if let Some(arr) = legacy_hooks.get_mut(legacy_key).and_then(|v| v.as_array_mut()) {
                let before = arr.len();
                arr.retain(|item| !is_vibepet_entry(item));
                if arr.is_empty() && before > 0 {
                    legacy_hooks.remove(legacy_key);
                }
            }
        }
        if legacy_hooks.is_empty() {
            remove_empty_legacy_hooks = true;
        }
    }
    if remove_empty_legacy_hooks {
        obj.remove("hooks");
    }

    if add {
        let thinking_cmd =
            build_antigravity_hook_command(home, "thinking", "Antigravity is working...", false);
        let question_cmd = build_antigravity_hook_command(
            home,
            "needs_approval",
            "Antigravity has a question!",
            false,
        );
        let stop_cmd =
            build_antigravity_hook_command(home, "done", "Antigravity wrapped up!", true);

        obj.insert(
            "vibepet".into(),
            json!({
                "PreInvocation": [
                    {
                        "type": "command",
                        "command": thinking_cmd,
                        "timeout": 5
                    }
                ],
                "PreToolUse": [
                    {
                        "matcher": "ask_question",
                        "hooks": [
                            {
                                "type": "command",
                                "command": question_cmd,
                                "timeout": 5
                            }
                        ]
                    }
                ],
                "Stop": [
                    {
                        "type": "command",
                        "command": stop_cmd,
                        "timeout": 5
                    }
                ]
            }),
        );
    } else {
        obj.remove("vibepet");
    }

    let pretty = serde_json::to_string_pretty(&root)
        .map_err(|e| format!("Failed serializing {}: {e}", path.display()))?;
    fs::write(path, pretty).map_err(|e| format!("Failed writing {}: {e}", path.display()))?;
    Ok(())
}

pub fn connect_integration_at(
    home: &Path,
    integration_id: &str,
    port: u16,
    token: Option<&str>,
) -> Result<IntegrationActionResult, String> {
    let (ps1_path, codex_ps1_path, sh_path) = ensure_helper_scripts(home, port, token)?;
    let helper_str = if cfg!(target_os = "windows") {
        ps1_path.to_string_lossy().to_string()
    } else {
        sh_path.to_string_lossy().to_string()
    };

    match integration_id {
        "antigravity" => {
            let agy_hooks = home.join(".gemini").join("config").join("hooks.json");
            let gemini_settings = home.join(".gemini").join("settings.json");
            patch_antigravity_hooks(home, &agy_hooks, true)?;
            // Clean up any legacy broken antigravity entries inside ~/.gemini/settings.json without touching gemini-cli hooks
            cleanup_legacy_antigravity_settings(&gemini_settings)?;
            Ok(IntegrationActionResult {
                id: "antigravity".into(),
                connected: true,
                message: "Connected native Antigravity hooks (~/.gemini/config/hooks.json: PreInvocation, PreToolUse ask_question, Stop)".into(),
                config_path: agy_hooks.to_string_lossy().to_string(),
                helper_script: helper_str,
            })
        }
        "codex" => {
            let codex_toml = home.join(".codex").join("config.toml");
            patch_codex_toml(&codex_toml, &codex_ps1_path, &sh_path, true)?;
            Ok(IntegrationActionResult {
                id: "codex".into(),
                connected: true,
                message: "Connected OpenAI Codex CLI notify hook (~/.codex/config.toml)".into(),
                config_path: codex_toml.to_string_lossy().to_string(),
                helper_script: codex_ps1_path.to_string_lossy().to_string(),
            })
        }
        "claude_code" => {
            let path = home.join(".claude").join("settings.json");
            let events = vec![
                (
                    "UserPromptSubmit",
                    build_hook_command(home, "claude-code", "thinking", "Claude Code is thinking...", false),
                ),
                (
                    "Stop",
                    build_hook_command(home, "claude-code", "done", "Claude Code finished!", false),
                ),
                (
                    "Notification",
                    build_hook_command(home, "claude-code", "needs_approval", "Claude Code needs your approval!", false),
                ),
            ];
            patch_nested_json_hooks(&path, &events, true, false)?;
            Ok(IntegrationActionResult {
                id: "claude_code".into(),
                connected: true,
                message: "Connected Claude Code hooks (~/.claude/settings.json)".into(),
                config_path: path.to_string_lossy().to_string(),
                helper_script: helper_str,
            })
        }
        "cursor" => {
            let path = home.join(".cursor").join("hooks.json");
            let events = vec![
                (
                    "beforeSubmitPrompt",
                    build_hook_command(home, "cursor", "thinking", "Cursor agent is thinking...", true),
                ),
                (
                    "stop",
                    build_hook_command(home, "cursor", "done", "Cursor agent finished!", true),
                ),
            ];
            patch_nested_json_hooks(&path, &events, true, true)?;
            Ok(IntegrationActionResult {
                id: "cursor".into(),
                connected: true,
                message: "Connected Cursor hooks (~/.cursor/hooks.json)".into(),
                config_path: path.to_string_lossy().to_string(),
                helper_script: helper_str,
            })
        }
        "gemini_cli" => {
            let path = home.join(".gemini").join("settings.json");
            let events = vec![
                (
                    "BeforeAgent",
                    build_hook_command(home, "gemini-cli", "thinking", "Gemini CLI is thinking...", true),
                ),
                (
                    "AfterAgent",
                    build_hook_command(home, "gemini-cli", "done", "Gemini CLI finished!", true),
                ),
                (
                    "Notification",
                    build_hook_command(home, "gemini-cli", "needs_approval", "Gemini CLI needs your attention!", true),
                ),
            ];
            patch_nested_json_hooks(&path, &events, true, false)?;
            Ok(IntegrationActionResult {
                id: "gemini_cli".into(),
                connected: true,
                message: "Connected Gemini CLI hooks (~/.gemini/settings.json)".into(),
                config_path: path.to_string_lossy().to_string(),
                helper_script: helper_str,
            })
        }
        other => Err(format!("Unknown integration id: {other}")),
    }
}

pub fn disconnect_integration_at(
    home: &Path,
    integration_id: &str,
) -> Result<IntegrationActionResult, String> {
    let scripts_dir = vibepet_scripts_dir(home);
    let ps1 = scripts_dir.join("codex-notify.ps1");
    let sh = scripts_dir.join("notify.sh");

    match integration_id {
        "antigravity" => {
            let agy_hooks = home.join(".gemini").join("config").join("hooks.json");
            let gemini_settings = home.join(".gemini").join("settings.json");
            patch_antigravity_hooks(home, &agy_hooks, false)?;
            cleanup_legacy_antigravity_settings(&gemini_settings)?;
            Ok(IntegrationActionResult {
                id: "antigravity".into(),
                connected: false,
                message: "Disconnected Antigravity hooks".into(),
                config_path: agy_hooks.to_string_lossy().to_string(),
                helper_script: String::new(),
            })
        }
        "codex" => {
            let codex_toml = home.join(".codex").join("config.toml");
            patch_codex_toml(&codex_toml, &ps1, &sh, false)?;
            Ok(IntegrationActionResult {
                id: "codex".into(),
                connected: false,
                message: "Disconnected OpenAI Codex CLI notify hook".into(),
                config_path: codex_toml.to_string_lossy().to_string(),
                helper_script: String::new(),
            })
        }
        "claude_code" => {
            let path = home.join(".claude").join("settings.json");
            let events = [
                ("UserPromptSubmit", String::new()),
                ("Stop", String::new()),
                ("Notification", String::new()),
            ];
            patch_nested_json_hooks(&path, &events, false, false)?;
            Ok(IntegrationActionResult {
                id: "claude_code".into(),
                connected: false,
                message: "Disconnected Claude Code hooks".into(),
                config_path: path.to_string_lossy().to_string(),
                helper_script: String::new(),
            })
        }
        "cursor" => {
            let path = home.join(".cursor").join("hooks.json");
            let events = [
                ("beforeSubmitPrompt", String::new()),
                ("stop", String::new()),
            ];
            patch_nested_json_hooks(&path, &events, false, true)?;
            Ok(IntegrationActionResult {
                id: "cursor".into(),
                connected: false,
                message: "Disconnected Cursor hooks".into(),
                config_path: path.to_string_lossy().to_string(),
                helper_script: String::new(),
            })
        }
        "gemini_cli" => {
            let path = home.join(".gemini").join("settings.json");
            let events = [
                ("BeforeAgent", String::new()),
                ("AfterAgent", String::new()),
                ("Notification", String::new()),
            ];
            patch_nested_json_hooks(&path, &events, false, false)?;
            Ok(IntegrationActionResult {
                id: "gemini_cli".into(),
                connected: false,
                message: "Disconnected Gemini CLI hooks".into(),
                config_path: path.to_string_lossy().to_string(),
                helper_script: String::new(),
            })
        }
        other => Err(format!("Unknown integration id: {other}")),
    }
}

pub fn build_custom_agent_command(
    home: &Path,
    source_key: &str,
    event: &str,
    message: &str,
) -> String {
    build_hook_command(home, source_key, event, message, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn connects_and_disconnects_antigravity_codex_claude_cursor_gemini_safely() {
        let dir = tempdir().unwrap();
        let home = dir.path();

        // Seed existing Codex TOML with user settings and a section
        fs::create_dir_all(home.join(".codex")).unwrap();
        fs::write(
            home.join(".codex").join("config.toml"),
            "model = \"gpt-5-codex\"\n\n[tui]\nnotifications = true\n",
        )
        .unwrap();

        // Connect all 5 integrations
        for id in ["antigravity", "codex", "claude_code", "cursor", "gemini_cli"] {
            let res = connect_integration_at(home, id, 47890, None).unwrap();
            assert!(res.connected, "expected {id} connected");
        }

        // Verify Codex TOML kept top-level notify BEFORE [tui] and preserved model
        let codex_raw = fs::read_to_string(home.join(".codex").join("config.toml")).unwrap();
        assert!(codex_raw.contains("model = \"gpt-5-codex\""));
        let notify_pos = codex_raw.find("notify = [").unwrap();
        let tui_pos = codex_raw.find("[tui]").unwrap();
        assert!(notify_pos < tui_pos, "notify must remain top-level before [tui]");

        // Verify Cursor hooks.json has version: 1
        let cursor_json: Value =
            serde_json::from_str(&fs::read_to_string(home.join(".cursor/hooks.json")).unwrap())
                .unwrap();
        assert_eq!(cursor_json["version"], 1);
        assert!(cursor_json["hooks"]["beforeSubmitPrompt"].is_array());
        assert!(cursor_json["hooks"]["stop"].is_array());

        // Verify Antigravity hooks.json uses official native named hook group schema (NOT legacy Gemini CLI schema)
        let agy_json: Value = serde_json::from_str(
            &fs::read_to_string(home.join(".gemini/config/hooks.json")).unwrap(),
        )
        .unwrap();
        assert!(agy_json.get("hooks").is_none(), "legacy Gemini hooks wrapper must not be written for Antigravity");
        assert!(agy_json["vibepet"]["PreInvocation"].is_array());
        assert_eq!(agy_json["vibepet"]["PreInvocation"][0]["timeout"], 5);
        assert!(agy_json["vibepet"]["PreToolUse"].is_array());
        assert_eq!(agy_json["vibepet"]["PreToolUse"][0]["matcher"], "ask_question");
        assert!(agy_json["vibepet"]["Stop"].is_array());
        assert!(agy_json["vibepet"]["Stop"][0]["command"]
            .as_str()
            .unwrap()
            .contains("check-stop-stdin")
            || agy_json["vibepet"]["Stop"][0]["command"]
                .as_str()
                .unwrap()
                .contains("CheckStopStdin"));

        // Detection sees all 5 connected
        let statuses = detect_integrations(home);
        assert!(statuses.iter().all(|s| s.connected));

        // Disconnect Codex & verify user settings survive untouched
        disconnect_integration_at(home, "codex").unwrap();
        let codex_after = fs::read_to_string(home.join(".codex").join("config.toml")).unwrap();
        assert!(!codex_after.contains("notify = ["));
        assert!(codex_after.contains("model = \"gpt-5-codex\""));
        assert!(codex_after.contains("[tui]"));

        // Disconnect Antigravity & verify gemini_cli remains intact while vibepet group is removed
        disconnect_integration_at(home, "antigravity").unwrap();
        let statuses_after = detect_integrations(home);
        assert!(!statuses_after.iter().find(|s| s.id == "antigravity").unwrap().connected);
        assert!(statuses_after.iter().find(|s| s.id == "gemini_cli").unwrap().connected);
    }

    #[test]
    fn migrates_legacy_antigravity_gemini_schema_and_preserves_other_hooks() {
        let dir = tempdir().unwrap();
        let home = dir.path();
        let agy_hooks = home.join(".gemini").join("config").join("hooks.json");
        let gemini_settings = home.join(".gemini").join("settings.json");
        fs::create_dir_all(agy_hooks.parent().unwrap()).unwrap();
        fs::create_dir_all(gemini_settings.parent().unwrap()).unwrap();

        // Seed broken legacy VibePet Antigravity entries + unrelated user hook
        fs::write(
            &agy_hooks,
            r#"{
              "my-linter-hook": { "PostToolUse": [] },
              "hooks": {
                "BeforeAgent": [{ "hooks": [{ "type": "command", "command": "/home/u/.vibepet/notify.sh antigravity thinking hi" }] }]
              }
            }"#,
        )
        .unwrap();
        fs::write(
            &gemini_settings,
            r#"{
              "hooks": {
                "BeforeAgent": [
                  { "hooks": [{ "type": "command", "command": "/home/u/.vibepet/notify.sh antigravity thinking hi" }] },
                  { "hooks": [{ "type": "command", "command": "/home/u/.vibepet/notify.sh gemini-cli thinking hi" }] }
                ]
              }
            }"#,
        )
        .unwrap();

        // Legacy broken schema must NOT report connected
        let before = detect_integrations(home);
        assert!(!before.iter().find(|s| s.id == "antigravity").unwrap().connected);

        // Reconnecting writes native vibepet group, preserves my-linter-hook and gemini-cli, strips legacy antigravity
        connect_integration_at(home, "antigravity", 47890, None).unwrap();
        let agy_json: Value = serde_json::from_str(&fs::read_to_string(&agy_hooks).unwrap()).unwrap();
        assert!(agy_json["my-linter-hook"].is_object());
        assert!(agy_json.get("hooks").is_none());
        assert!(agy_json["vibepet"]["PreInvocation"].is_array());

        let gem_raw = fs::read_to_string(&gemini_settings).unwrap();
        assert!(!gem_raw.contains("antigravity"));
        assert!(gem_raw.contains("gemini-cli"));

        let after = detect_integrations(home);
        assert!(after.iter().find(|s| s.id == "antigravity").unwrap().connected);
        assert!(after.iter().find(|s| s.id == "gemini_cli").unwrap().connected);
    }

    #[test]
    fn windows_hook_commands_use_cmd_double_quotes_and_hidden_window() {
        let win_home = Path::new(r"C:\Users\John Doe");
        let cmd = build_hook_command_for_os(
            win_home,
            "antigravity",
            "done",
            "Hi %PATH% & $(calc) | ok",
            true,
            true,
            true,
        );
        assert!(cmd.contains("-WindowStyle Hidden"));
        assert!(cmd.contains(r#"-File "C:\Users\John Doe/.vibepet/notify.ps1""#) || cmd.contains(r#"-File "C:\Users\John Doe\.vibepet\notify.ps1""#));
        assert!(cmd.contains("-JsonOut -CheckStopStdin"));
        assert!(!cmd.contains("'C:\\Users"));
        assert!(!cmd.contains('%'));
        assert!(!cmd.contains('&'));
        assert!(!cmd.contains('|'));
        assert!(!cmd.contains('$'));
    }

    #[test]
    fn escapes_shell_and_powershell_metacharacters_in_tokens_and_commands() {
        let dir = tempdir().unwrap();
        let malicious_token = "tok'$(calc);`whoami`\nrm -rf /";
        let (ps1, _, sh) = ensure_helper_scripts(dir.path(), 47890, Some(malicious_token)).unwrap();

        let ps1_raw = fs::read_to_string(ps1).unwrap();
        assert!(ps1_raw.contains("$token = 'tok''$(calc);`whoami`rm -rf /'"));
        assert!(!ps1_raw.contains("\nrm -rf /"));

        let sh_raw = fs::read_to_string(sh).unwrap();
        assert!(sh_raw.contains("TOKEN='tok'\\''$(calc);`whoami`rm -rf /'"));

        let cmd = build_custom_agent_command(dir.path(), "my'agent", "done", "hi $(id)");
        assert!(!cmd.contains("\"hi $(id)\""));
        if cfg!(target_os = "windows") {
            assert!(cmd.contains("\"hi (id)\""));
            assert!(!cmd.contains("$("));
        } else {
            assert!(cmd.contains("'hi $(id)'"));
        }
    }
}
