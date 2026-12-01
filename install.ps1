# VibePet 1-Line Windows Installer (Rate-limit-free + SHA-256 verified)
# Usage: irm https://raw.githubusercontent.com/flyingsundaman/pet-for-vibecoder-sanity/main/install.ps1 | iex

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$Repo = "flyingsundaman/pet-for-vibecoder-sanity"

Write-Host ""
Write-Host "  VibePet Installer (Windows)" -ForegroundColor Green
Write-Host "  Resolving latest release from github.com/$Repo ..." -ForegroundColor DarkGray

$Tag = $null

# 1. Primary: github.com web JSON endpoint (no api.github.com 60/hr shared-IP rate limit)
try {
    $Latest = Invoke-RestMethod -Uri "https://github.com/$Repo/releases/latest" -Headers @{
        "Accept"     = "application/json"
        "User-Agent" = "VibePet-Installer"
    }
    if ($Latest -and $Latest.tag_name) {
        $Tag = [string]$Latest.tag_name
    }
} catch {
    $Tag = $null
}

# 2. Fallback: follow HTTP 302 redirect Location (/releases/tag/vX.Y.Z)
if (-not $Tag) {
    $Req = [System.Net.HttpWebRequest]::Create("https://github.com/$Repo/releases/latest")
    $Req.Method = "HEAD"
    $Req.AllowAutoRedirect = $true
    $Req.UserAgent = "VibePet-Installer"
    $Resp = $Req.GetResponse()
    try {
        $FinalUrl = $Resp.ResponseUri.AbsoluteUri
        if ($FinalUrl -match "/releases/tag/([^/?#]+)") {
            $Tag = $Matches[1]
        }
    } finally {
        $Resp.Close()
    }
}

if (-not $Tag) {
    throw "Unable to determine latest VibePet release tag from github.com/$Repo."
}

$Version = $Tag.TrimStart("v", "V")
$AssetName = "VibePet_${Version}_x64-setup.exe"
$DownloadUrl = "https://github.com/$Repo/releases/download/$Tag/$AssetName"
$TempFile = Join-Path $env:TEMP $AssetName

# Fetch official SHA-256 digest from rate-limit-free expanded_assets fragment (with API fallback)
$ExpectedSha = $null
try {
    $ExpandedHtml = (Invoke-WebRequest -Uri "https://github.com/$Repo/releases/expanded_assets/$Tag" -UseBasicParsing -Headers @{ "User-Agent" = "VibePet-Installer" }).Content
    $EscapedName = [Regex]::Escape($AssetName)
    if ($ExpandedHtml -match "$EscapedName[\s\S]{0,2500}?sha256:([0-9a-fA-F]{64})") {
        $ExpectedSha = $Matches[1].ToLowerInvariant()
    }
} catch {
    $ExpectedSha = $null
}

if (-not $ExpectedSha) {
    try {
        $ApiRel = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases/tags/$Tag" -Headers @{
            "Accept"     = "application/vnd.github+json"
            "User-Agent" = "VibePet-Installer"
        }
        $MatchAsset = $ApiRel.assets | Where-Object { $_.name -eq $AssetName } | Select-Object -First 1
        if ($MatchAsset -and $MatchAsset.digest -match "^sha256:([0-9a-fA-F]{64})$") {
            $ExpectedSha = $Matches[1].ToLowerInvariant()
        }
    } catch {
        $ExpectedSha = $null
    }
}

if (-not $ExpectedSha) {
    throw "Refusing unverified install: could not retrieve official SHA-256 checksum for $AssetName. Download manually from https://github.com/$Repo/releases/tag/$Tag"
}

Write-Host "  Downloading $AssetName ($Tag)..." -ForegroundColor Cyan
try {
    Invoke-WebRequest -Uri $DownloadUrl -OutFile $TempFile -UseBasicParsing -Headers @{ "User-Agent" = "VibePet-Installer" }

    $ActualSha = (Get-FileHash -Path $TempFile -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($ActualSha -ne $ExpectedSha) {
        throw "SHA-256 checksum mismatch! Expected $ExpectedSha, got $ActualSha. Installation aborted."
    }
    Write-Host "  Verified SHA-256 checksum." -ForegroundColor DarkGreen

    Write-Host "  Installing VibePet..." -ForegroundColor Cyan
    Get-Process -Name "VibePet" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 400
    Start-Process -FilePath $TempFile -ArgumentList "/S" -Wait
} finally {
    Remove-Item -Path $TempFile -Force -ErrorAction SilentlyContinue
}

# Launch VibePet right after install
$InstalledExe = Join-Path $env:LOCALAPPDATA "VibePet\VibePet.exe"
if (Test-Path $InstalledExe) {
    Write-Host "  Launching VibePet..." -ForegroundColor Green
    Start-Process -FilePath $InstalledExe
} else {
    Write-Host "  Installed! Open 'VibePet' from your Start Menu." -ForegroundColor Green
}

Write-Host "  Done! Press Ctrl+Shift+P anytime to chat with your pet." -ForegroundColor DarkGray
Write-Host ""
