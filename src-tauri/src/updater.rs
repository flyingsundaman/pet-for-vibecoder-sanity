use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter};

pub const GITHUB_REPO: &str = "flyingsundaman/pet-for-vibecoder-sanity";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

const ALLOWED_DOWNLOAD_PREFIX: &str =
    "https://github.com/flyingsundaman/pet-for-vibecoder-sanity/releases/download/";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_url: String,
    pub release_notes: String,
    pub asset_name: Option<String>,
    pub download_url: Option<String>,
    pub asset_size_bytes: Option<u64>,
    pub expected_sha256: Option<String>,
    pub can_self_install: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgressEvent {
    pub stage: String,
    pub percent: Option<u8>,
    pub message: String,
}

#[derive(Debug, Deserialize)]
struct GithubWebRelease {
    tag_name: String,
}

#[derive(Debug, Deserialize)]
struct GithubApiRelease {
    tag_name: String,
    html_url: String,
    body: Option<String>,
    assets: Vec<GithubApiAsset>,
}

#[derive(Debug, Deserialize)]
struct GithubApiAsset {
    name: String,
    browser_download_url: String,
    size: u64,
    digest: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedWebAsset {
    pub name: String,
    pub download_url: String,
    pub sha256: Option<String>,
}

pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

pub fn parse_sha256_digest(digest: Option<&str>) -> Option<String> {
    let raw = digest?.trim();
    let hex = raw.strip_prefix("sha256:").unwrap_or(raw).to_lowercase();
    if hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(hex)
    } else {
        None
    }
}

pub fn is_trusted_download_url(url: &str) -> bool {
    url.starts_with(ALLOWED_DOWNLOAD_PREFIX)
}

pub fn extract_tag_from_release_url(url: &str) -> Option<String> {
    let idx = url.find("/releases/tag/")?;
    let rest = &url[idx + "/releases/tag/".len()..];
    let tag = rest.split(['?', '#', '/']).next()?.trim();
    if tag.is_empty() {
        None
    } else {
        Some(tag.to_string())
    }
}

/// Parses GitHub's rate-limit-free `releases/expanded_assets/<tag>` HTML fragment
/// to find the Windows NSIS `-setup.exe` asset and its paired `sha256:...` digest.
pub fn parse_windows_asset_from_expanded_html(html: &str, tag: &str) -> Option<ParsedWebAsset> {
    let href_prefix = format!("/{GITHUB_REPO}/releases/download/{tag}/");
    let mut fallback_exe: Option<ParsedWebAsset> = None;

    for row in html.split("<li") {
        let Some(href_pos) = row.find(&href_prefix) else {
            continue;
        };
        let after_prefix = &row[href_pos + href_prefix.len()..];
        let Some(quote_end) = after_prefix.find('"') else {
            continue;
        };
        let asset_name = after_prefix[..quote_end].trim();
        let lower = asset_name.to_lowercase();
        if !lower.ends_with(".exe") {
            continue;
        }

        let download_url = format!("https://github.com{href_prefix}{asset_name}");
        if !is_trusted_download_url(&download_url) {
            continue;
        }

        let sha256 = row.find("sha256:").and_then(|pos| {
            let candidate = row.get(pos..pos + 7 + 64)?;
            parse_sha256_digest(Some(candidate))
        });

        let parsed = ParsedWebAsset {
            name: asset_name.to_string(),
            download_url,
            sha256,
        };

        if lower.ends_with("-setup.exe") {
            return Some(parsed);
        }
        if fallback_exe.is_none() {
            fallback_exe = Some(parsed);
        }
    }

    fallback_exe
}

fn select_windows_installer(assets: &[GithubApiAsset]) -> Option<&GithubApiAsset> {
    assets
        .iter()
        .find(|a| a.name.to_lowercase().ends_with("-setup.exe"))
        .or_else(|| {
            assets
                .iter()
                .find(|a| a.name.to_lowercase().ends_with(".exe"))
        })
}

fn format_hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn sanitize_asset_filename(name: &str) -> String {
    let clean: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    if clean.is_empty() {
        "VibePet-setup.exe".to_string()
    } else {
        clean
    }
}

fn build_http_client_with(timeout_secs: u64, force_ipv4_direct: bool) -> Result<reqwest::Client, String> {
    let mut builder = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(8))
        .timeout(std::time::Duration::from_secs(timeout_secs))
        .user_agent(format!("VibePet/{CURRENT_VERSION}"));
    if force_ipv4_direct {
        builder = builder
            .local_address(std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED))
            .http1_only()
            .no_proxy();
    }
    builder
        .build()
        .map_err(|e| format!("Failed creating HTTP client: {e}"))
}

fn build_http_client() -> Result<reqwest::Client, String> {
    build_http_client_with(20, false)
}

/// Primary release check using `github.com` web endpoints (no 60/hr shared-IP `api.github.com` limit).
async fn check_latest_via_web(client: &reqwest::Client) -> Result<UpdateInfo, String> {
    let latest_url = format!("https://github.com/{GITHUB_REPO}/releases/latest");
    let resp = client
        .get(&latest_url)
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|e| format!("Unable to reach GitHub Releases: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub Releases returned HTTP {}", resp.status()));
    }

    let final_url = resp.url().to_string();
    let body_text = resp
        .text()
        .await
        .map_err(|e| format!("Failed reading release response: {e}"))?;

    let tag_name = serde_json::from_str::<GithubWebRelease>(&body_text)
        .ok()
        .map(|r| r.tag_name)
        .or_else(|| extract_tag_from_release_url(&final_url))
        .ok_or_else(|| "Could not determine latest release tag from GitHub.".to_string())?;

    let latest_clean = tag_name.trim().trim_start_matches(['v', 'V']).to_string();
    let update_available = is_newer_version(CURRENT_VERSION, &latest_clean);
    let release_url = format!("https://github.com/{GITHUB_REPO}/releases/tag/{tag_name}");

    // Fetch expanded_assets HTML fragment to retrieve exact filename & SHA-256 digest (also rate-limit-free)
    let expanded_url =
        format!("https://github.com/{GITHUB_REPO}/releases/expanded_assets/{tag_name}");
    let parsed_asset = match client.get(&expanded_url).send().await {
        Ok(r) if r.status().is_success() => r
            .text()
            .await
            .ok()
            .and_then(|html| parse_windows_asset_from_expanded_html(&html, &tag_name)),
        _ => None,
    };

    let (asset_name, download_url, expected_sha256) = match parsed_asset {
        Some(a) => (Some(a.name), Some(a.download_url), a.sha256),
        None => {
            let deterministic_name = format!("VibePet_{latest_clean}_x64-setup.exe");
            let deterministic_url = format!(
                "https://github.com/{GITHUB_REPO}/releases/download/{tag_name}/{deterministic_name}"
            );
            (Some(deterministic_name), Some(deterministic_url), None)
        }
    };

    let can_self_install = cfg!(target_os = "windows") && download_url.is_some();

    Ok(UpdateInfo {
        current_version: CURRENT_VERSION.to_string(),
        latest_version: latest_clean,
        update_available,
        release_url,
        release_notes: String::new(),
        asset_name,
        download_url,
        asset_size_bytes: None,
        expected_sha256,
        can_self_install,
    })
}

/// Optional fallback to REST API if `github.com` web HTML/JSON ever fails.
async fn check_latest_via_api(client: &reqwest::Client) -> Result<UpdateInfo, String> {
    let url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    let resp = client
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Unable to reach GitHub API: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub API returned HTTP {}", resp.status()));
    }

    let release: GithubApiRelease = resp
        .json()
        .await
        .map_err(|e| format!("Invalid GitHub Releases JSON: {e}"))?;

    let latest_clean = release.tag_name.trim().trim_start_matches(['v', 'V']).to_string();
    let update_available = is_newer_version(CURRENT_VERSION, &latest_clean);
    let asset = select_windows_installer(&release.assets);

    let (asset_name, download_url, asset_size_bytes, expected_sha256) = match asset {
        Some(a) if is_trusted_download_url(&a.browser_download_url) => (
            Some(a.name.clone()),
            Some(a.browser_download_url.clone()),
            Some(a.size),
            parse_sha256_digest(a.digest.as_deref()),
        ),
        _ => (None, None, None, None),
    };

    let can_self_install = cfg!(target_os = "windows") && download_url.is_some();

    Ok(UpdateInfo {
        current_version: CURRENT_VERSION.to_string(),
        latest_version: latest_clean,
        update_available,
        release_url: release.html_url,
        release_notes: release.body.unwrap_or_default(),
        asset_name,
        download_url,
        asset_size_bytes,
        expected_sha256,
        can_self_install,
    })
}

pub async fn check_latest_release() -> Result<UpdateInfo, String> {
    let client = build_http_client()?;
    if let Ok(info) = check_latest_via_web(&client).await {
        return Ok(info);
    }
    // Retry over direct IPv4 + HTTP/1.1 if default IPv6/system-proxy route fails
    if let Ok(ipv4_client) = build_http_client_with(20, true) {
        if let Ok(info) = check_latest_via_web(&ipv4_client).await {
            return Ok(info);
        }
    }
    check_latest_via_api(&client)
        .await
        .map_err(|api_err| format!("Unable to reach GitHub Releases (API fallback: {api_err})"))
}

fn emit_progress(app: &AppHandle, stage: &str, percent: Option<u8>, message: impl Into<String>) {
    let _ = app.emit(
        "update-progress",
        UpdateProgressEvent {
            stage: stage.to_string(),
            percent,
            message: message.into(),
        },
    );
}

pub fn build_windows_handoff_script() -> &'static str {
    r#"param(
  [int]$ParentPid,
  [string]$InstallerPath,
  [string]$AppExe
)
$ErrorActionPreference = "SilentlyContinue"
for ($i = 0; $i -lt 40; $i++) {
  if (-not (Get-Process -Id $ParentPid -ErrorAction SilentlyContinue)) { break }
  Start-Sleep -Milliseconds 500
}
Start-Process -FilePath $InstallerPath -ArgumentList "/S" -Wait
if ($AppExe -and (Test-Path $AppExe)) {
  Start-Process -FilePath $AppExe
} else {
  $fallback = Join-Path $env:LOCALAPPDATA "VibePet\VibePet.exe"
  if (Test-Path $fallback) {
    Start-Process -FilePath $fallback
  }
}
Remove-Item -Path $InstallerPath -Force -ErrorAction SilentlyContinue
Remove-Item -Path $MyInvocation.MyCommand.Path -Force -ErrorAction SilentlyContinue
"#
}

async fn download_and_verify_installer(
    app: &AppHandle,
    info: &UpdateInfo,
    dest_dir: &Path,
) -> Result<PathBuf, String> {
    let download_url = info
        .download_url
        .as_deref()
        .ok_or_else(|| "No Windows installer URL found in latest release.".to_string())?;
    if !is_trusted_download_url(download_url) {
        return Err("Refusing untrusted release download URL.".to_string());
    }

    std::fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Failed creating temp update folder: {e}"))?;
    let filename = sanitize_asset_filename(info.asset_name.as_deref().unwrap_or("VibePet-setup.exe"));
    let target_path = dest_dir.join(&filename);

    emit_progress(
        app,
        "downloading",
        Some(0),
        format!("Downloading {}...", filename),
    );

    let client = build_http_client_with(180, false)?;
    let mut resp = match client.get(download_url).send().await {
        Ok(r) => r,
        Err(first_err) if first_err.is_connect() || first_err.is_timeout() => {
            let ipv4_client = build_http_client_with(180, true)?;
            ipv4_client
                .get(download_url)
                .send()
                .await
                .map_err(|e| format!("Installer download failed (IPv4 fallback): {e}"))?
        }
        Err(e) => return Err(format!("Installer download failed: {e}")),
    };

    if !resp.status().is_success() {
        return Err(format!("Installer download returned HTTP {}", resp.status()));
    }

    let total_bytes = resp.content_length().or(info.asset_size_bytes);
    let mut file = std::fs::File::create(&target_path)
        .map_err(|e| format!("Failed creating temp installer file: {e}"))?;
    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;
    let mut last_percent: u8 = 0;

    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("Error reading installer stream: {e}"))?
    {
        file.write_all(&chunk)
            .map_err(|e| format!("Failed writing installer chunk: {e}"))?;
        hasher.update(&chunk);
        downloaded += chunk.len() as u64;

        if let Some(total) = total_bytes.filter(|&t| t > 0) {
            let pct = ((downloaded.saturating_mul(100)) / total).min(100) as u8;
            if pct >= last_percent.saturating_add(5) || pct == 100 {
                last_percent = pct;
                emit_progress(
                    app,
                    "downloading",
                    Some(pct),
                    format!("Downloading {filename} ({pct}%)..."),
                );
            }
        }
    }
    file.flush()
        .map_err(|e| format!("Failed flushing installer file: {e}"))?;
    drop(file);

    emit_progress(app, "verifying", Some(100), "Verifying SHA-256 checksum...");
    let actual_sha = format_hex_lower(&hasher.finalize());
    let expected = info.expected_sha256.as_deref().ok_or_else(|| {
        let _ = std::fs::remove_file(&target_path);
        format!(
            "Refusing unverified silent install: SHA-256 digest unavailable. Download manually from {}",
            info.release_url
        )
    })?;
    if !actual_sha.eq_ignore_ascii_case(expected) {
        let _ = std::fs::remove_file(&target_path);
        return Err(format!(
            "SHA-256 mismatch! Expected {expected}, got {actual_sha}. Download aborted."
        ));
    }

    Ok(target_path)
}

pub async fn download_and_launch_update(app: &AppHandle) -> Result<String, String> {
    emit_progress(app, "checking", None, "Checking latest release...");
    let mut info = check_latest_release().await?;
    if !info.update_available {
        return Ok(format!(
            "Already on the latest version (v{}).",
            info.current_version
        ));
    }

    // If web expanded_assets didn't yield a SHA-256 digest, attempt API fallback so checksum verification stays mandatory
    if info.expected_sha256.is_none() {
        if let Ok(client) = build_http_client() {
            if let Ok(api_info) = check_latest_via_api(&client).await {
                if api_info.expected_sha256.is_some() {
                    info = api_info;
                }
            }
        }
    }

    if !cfg!(target_os = "windows") {
        return Err(format!(
            "Automatic in-app install is currently Windows-only. Download v{} at {}",
            info.latest_version, info.release_url
        ));
    }

    let update_dir = std::env::temp_dir().join("vibepet-update");
    let installer_path = download_and_verify_installer(app, &info, &update_dir).await?;

    emit_progress(
        app,
        "installing",
        Some(100),
        format!("Installing VibePet v{} & restarting...", info.latest_version),
    );

    spawn_windows_installer_handoff(&update_dir, &installer_path)?;

    let app_exit = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(350)).await;
        app_exit.exit(0);
    });

    Ok(format!(
        "Verified SHA-256! Installing VibePet v{} and restarting...",
        info.latest_version
    ))
}

#[cfg(target_os = "windows")]
fn spawn_windows_installer_handoff(update_dir: &Path, installer_path: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let script_path = update_dir.join("apply-update.ps1");
    std::fs::write(&script_path, build_windows_handoff_script())
        .map_err(|e| format!("Failed writing updater helper script: {e}"))?;

    let current_pid = std::process::id().to_string();
    let current_exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    std::process::Command::new("powershell.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            &script_path.to_string_lossy(),
            "-ParentPid",
            &current_pid,
            "-InstallerPath",
            &installer_path.to_string_lossy(),
            "-AppExe",
            &current_exe,
        ])
        .spawn()
        .map_err(|e| format!("Failed launching silent updater: {e}"))?;

    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn spawn_windows_installer_handoff(
    _update_dir: &Path,
    _installer_path: &Path,
) -> Result<(), String> {
    Err("Windows self-updater handoff is only supported on Windows.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_v_prefix_and_ordering() {
        assert_eq!(parse_semver("v0.4.1"), Some((0, 4, 1)));
        assert_eq!(parse_semver("0.3.1"), Some((0, 3, 1)));
        assert!(is_newer_version("0.3.0", "v0.4.1"));
        assert!(is_newer_version("0.4.0", "v0.4.1"));
        assert!(!is_newer_version("0.4.1", "v0.4.1"));
        assert!(!is_newer_version("0.4.1", "0.3.9"));
    }

    #[test]
    fn sha256_digest_parsing_validates_hex_length() {
        let valid = "sha256:018d80b53b0d3299a7d89179d772fa26896d7b1bd21f4a18626b374d3661fa8e";
        assert_eq!(
            parse_sha256_digest(Some(valid)).as_deref(),
            Some("018d80b53b0d3299a7d89179d772fa26896d7b1bd21f4a18626b374d3661fa8e")
        );
        assert_eq!(parse_sha256_digest(Some("sha256:short")), None);
        assert_eq!(parse_sha256_digest(None), None);
    }

    #[test]
    fn trusted_download_url_blocks_external_hosts() {
        assert!(is_trusted_download_url(
            "https://github.com/flyingsundaman/pet-for-vibecoder-sanity/releases/download/v0.4.1/VibePet_0.4.1_x64-setup.exe"
        ));
        assert!(!is_trusted_download_url(
            "https://evil.example.com/VibePet_0.4.1_x64-setup.exe"
        ));
    }

    #[test]
    fn extracts_tag_and_asset_with_sha256_from_rate_limit_free_web_html() {
        assert_eq!(
            extract_tag_from_release_url(
                "https://github.com/flyingsundaman/pet-for-vibecoder-sanity/releases/tag/v0.4.1"
            )
            .as_deref(),
            Some("v0.4.1")
        );

        let sample_html = r#"
        <li class="Box-row">
          <a href="/flyingsundaman/pet-for-vibecoder-sanity/releases/download/v0.4.1/VibePet_0.4.1_x64_en-US.msi">msi</a>
          <span>sha256:f62de4ab2eb1699c850b838663af96c8687ca913141ff0d1d641f23245c77c1f</span>
        </li>
        <li class="Box-row">
          <a href="/flyingsundaman/pet-for-vibecoder-sanity/releases/download/v0.4.1/VibePet_0.4.1_x64-setup.exe">exe</a>
          <span class="Truncate-text">sha256:018d80b53b0d3299a7d89179d772fa26896d7b1bd21f4a18626b374d3661fa8e</span>
        </li>
        "#;

        let parsed = parse_windows_asset_from_expanded_html(sample_html, "v0.4.1").unwrap();
        assert_eq!(parsed.name, "VibePet_0.4.1_x64-setup.exe");
        assert_eq!(
            parsed.download_url,
            "https://github.com/flyingsundaman/pet-for-vibecoder-sanity/releases/download/v0.4.1/VibePet_0.4.1_x64-setup.exe"
        );
        assert_eq!(
            parsed.sha256.as_deref(),
            Some("018d80b53b0d3299a7d89179d772fa26896d7b1bd21f4a18626b374d3661fa8e")
        );
    }

    #[test]
    fn prefers_nsis_setup_exe_over_msi() {
        let assets = vec![
            GithubApiAsset {
                name: "VibePet_0.4.1_x64_en-US.msi".into(),
                browser_download_url: "https://github.com/flyingsundaman/pet-for-vibecoder-sanity/releases/download/v0.4.1/VibePet_0.4.1_x64_en-US.msi".into(),
                size: 5600000,
                digest: None,
            },
            GithubApiAsset {
                name: "VibePet_0.4.1_x64-setup.exe".into(),
                browser_download_url: "https://github.com/flyingsundaman/pet-for-vibecoder-sanity/releases/download/v0.4.1/VibePet_0.4.1_x64-setup.exe".into(),
                size: 3940000,
                digest: Some("sha256:018d80b53b0d3299a7d89179d772fa26896d7b1bd21f4a18626b374d3661fa8e".into()),
            },
        ];
        let picked = select_windows_installer(&assets).unwrap();
        assert_eq!(picked.name, "VibePet_0.4.1_x64-setup.exe");
    }
}
