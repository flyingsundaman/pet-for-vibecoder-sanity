# VibePet — `pet-for-vibecoder-sanity`

Lightweight, open-source, **Windows-first (cross-platform ready)** desktop pet companion built with **Tauri v2 (Rust + React/TypeScript)** to keep vibecoders sane during long AI-assisted coding sessions.

## Key Features (v1.0)

- **Non-Intrusive Desktop Overlay**: Transparent, draggable, always-on-top pixel-art pet with quick hover menu, speech bubbles, and global shortcut (`Ctrl+Shift+P`) rubber-duck chat.
- **Customizable App Bindings & Privacy Blacklist**: Event-driven Win32 Active Window watcher (`SetWinEventHook`), 1-click binding from running apps, custom process/window-title rules, and automatic redaction for password managers & Incognito windows.
- **AI Coding Agent Hooks (`127.0.0.1:47890`)**: Local loopback HTTP webhook (`POST /event`) with a **1-click Claude Code hook installer** plus PowerShell/Bash `pet-notify` helpers. Get gentle visual & audio cues when agents are `thinking`, `done`, `error`, or `needs_approval`.
- **Interactive AI Pet (BYOK + Ollama)**: Supports **Ollama/LM Studio** (free local), **OpenAI-compatible**, **Anthropic**, and **Google Gemini**. API keys are stored strictly in Windows Credential Manager (never plaintext), with hourly rate guardrails and zero-token canned fallback.
- **Pet Studio & Portable `.petpack` Format**: Ships with **Byte the Vibe Cat** (8 pixel-art states), plus visual sprite-sheet (PNG/WebP) & GIF/APNG customization, FPS/scale tuning, and zip-safe `.petpack` import/export.
- **Core Sanity Pack**: Coding streak tracker with hydration / 20-20-20 break nudges, manual Do-Not-Disturb, and automatic quiet mode during fullscreen games/presentations (`SHQueryUserNotificationState`).

## Installation (Windows)

1. Download the latest `.exe` (NSIS) or `.msi` installer from **GitHub Releases** (or GitHub Actions artifacts).
2. Run the installer and complete the 3-step onboarding wizard.

## Local Webhook API

```bash
curl -X POST http://127.0.0.1:47890/event \
  -H "Content-Type: application/json" \
  -d '{"source":"cli","event":"done","message":"Tests green!"}'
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
