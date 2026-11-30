# VibePet — `pet-for-vibecoder-sanity`

Lightweight, open-source, **Windows-first (cross-platform ready)** desktop pet companion built with **Tauri v2 (Rust + React/TypeScript)** to keep vibecoders sane during long AI-assisted coding sessions.

## Seamless Install (Windows)

### Option 1: 1-Line PowerShell Installer *(Recommended — zero zip, auto-launches)*
```powershell
irm https://raw.githubusercontent.com/flyingsundaman/pet-for-vibecoder-sanity/main/install.ps1 | iex
```

### Option 2: Direct Installer Download
Download `VibePet_*_x64-setup.exe` (NSIS) or `.msi` directly from [**GitHub Releases**](https://github.com/flyingsundaman/pet-for-vibecoder-sanity/releases/latest) and double-click to install.

---

## Key Features (v0.2.0)

- **1-Click AI Agent Integrations**: Auto-detects and safely connects **Google Antigravity (IDE & CLI)**, **OpenAI Codex CLI**, **Claude Code**, **Cursor (IDE & CLI)**, and **Gemini CLI** using native Windows PowerShell / Unix helper scripts (`~/.vibepet/notify.ps1` & `codex-notify.ps1`).
- **Custom Bind Anything**:
  - **Pick Active Window (3s)**: click the capture button, switch to Antigravity, Codex terminal, Browser, Figma, or any open app — zero `.exe` typing required.
  - **Custom Agent Profiles**: customize exact pet states (`thinking`, `done`, `error`, `needs_approval`) and bubble prefixes per agent (`antigravity`, `codex`, `claude-code`, `opencode`, `aider`, or custom scripts).
- **Non-Intrusive Desktop Overlay**: Transparent, draggable, always-on-top pixel-art pet. After onboarding, returning launches start silently in the system tray with only your pet on desktop.
- **Interactive AI Pet (BYOK + Ollama)**: Supports **Ollama/LM Studio** (free local), **OpenAI-compatible**, **Anthropic**, and **Google Gemini** with Windows Credential Manager key storage, hourly budget guardrails, and zero-token rubber-duck fallback.
- **Pet Studio & `.petpack` Format**: Ships with **Byte the Vibe Cat** (8 pixel-art states) plus PNG/WebP sprite-sheet & GIF/APNG customization and zip-safe `.petpack` import/export.
- **Core Sanity Pack**: Coding streak tracker, gentle break/hydration nudges, manual Do-Not-Disturb, and Win32 fullscreen auto-quiet (`SHQueryUserNotificationState`).

## Local Webhook API

```bash
curl -X POST http://127.0.0.1:47890/event \
  -H "Content-Type: application/json" \
  -d '{"source":"antigravity","event":"done","message":"Tests green!"}'
```

Supported events: `thinking`, `done`, `error`, `needs_approval`, `custom`.

## Development

```bash
pnpm install
pnpm test
pnpm build

# Run Rust tests
cd src-tauri && cargo test

# Run full desktop app in dev mode (Windows)
pnpm tauri dev
```
