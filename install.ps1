# VibePet 1-Line Windows Installer
# Usage: irm https://raw.githubusercontent.com/flyingsundaman/pet-for-vibecoder-sanity/main/install.ps1 | iex

$ErrorActionPreference = "Stop"
$Repo = "flyingsundaman/pet-for-vibecoder-sanity"

Write-Host ""
Write-Host "  VibePet Installer (Windows)" -ForegroundColor Green
Write-Host "  Fetching latest release from github.com/$Repo ..." -ForegroundColor DarkGray

$Release = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases/latest" -Headers @{ "User-Agent" = "VibePet-Installer" }
$Asset = $Release.assets | Where-Object { $_.name -like "*-setup.exe" } | Select-Object -First 1

if (-not $Asset) {
    $Asset = $Release.assets | Where-Object { $_.name -like "*.msi" } | Select-Object -First 1
}
if (-not $Asset) {
    throw "No Windows installer asset found in latest release ($($Release.tag_name))."
}

$TempFile = Join-Path $env:TEMP $Asset.name
Write-Host "  Downloading $($Asset.name) ($($Release.tag_name))..." -ForegroundColor Cyan
Invoke-WebRequest -Uri $Asset.browser_download_url -OutFile $TempFile

Write-Host "  Installing VibePet..." -ForegroundColor Cyan
Get-Process -Name "VibePet" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 400
if ($Asset.name -like "*.exe") {
    # NSIS silent current-user install (no admin prompt)
    Start-Process -FilePath $TempFile -ArgumentList "/S" -Wait
} else {
    Start-Process -FilePath "msiexec.exe" -ArgumentList "/i `"$TempFile`" /passive" -Wait
}

# Launch VibePet right after install
$InstalledExe = Join-Path $env:LOCALAPPDATA "VibePet\VibePet.exe"
if (Test-Path $InstalledExe) {
    Write-Host "  Launching VibePet..." -ForegroundColor Green
    Start-Process -FilePath $InstalledExe
} else {
    Write-Host "  Installed! Open 'VibePet' from your Start Menu." -ForegroundColor Green
}

Remove-Item -Path $TempFile -ErrorAction SilentlyContinue
Write-Host "  Done! Press Ctrl+Shift+P anytime to chat with Byte." -ForegroundColor DarkGray
Write-Host ""
