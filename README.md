<div align="center">

<img src="src-tauri/icons/128x128.png" alt="VibePet Icon" width="84" />

# VibePet — `pet-for-vibecoder-sanity`

**Lightweight, open-source desktop pet companion built with Tauri v2 (Rust + React) to protect your sanity during long AI-assisted coding sessions.**

[![Latest Release](https://img.shields.io/github/v/release/flyingsundaman/pet-for-vibecoder-sanity?color=4fd180&style=flat-square)](https://github.com/flyingsundaman/pet-for-vibecoder-sanity/releases/latest)
[![CI & Windows Release](https://img.shields.io/github/actions/workflow/status/flyingsundaman/pet-for-vibecoder-sanity/ci-release.yml?style=flat-square)](https://github.com/flyingsundaman/pet-for-vibecoder-sanity/actions)
![Tauri v2](https://img.shields.io/badge/Tauri-v2-6ee2f5?style=flat-square)
![Windows First](https://img.shields.io/badge/OS-Windows%2010%2F11%20(Cross--Platform%20Ready)-252a3b?style=flat-square)

<br />

<img src="docs/screenshots/overlay-preview.png" alt="VibePet Desktop Overlay over Google Antigravity and Codex CLI" width="860" />

</div>

---

## Seamless Install (Windows)

### Option 1 — 1-Line PowerShell Installer *(Recommended — zero zip, auto-launches)*

```powershell
irm https://raw.githubusercontent.com/flyingsundaman/pet-for-vibecoder-sanity/main/install.ps1 | iex
```

### Option 2 — Direct Installer Download

Download **`VibePet_*_x64-setup.exe`** (NSIS, no admin needed) or **`.msi`** directly from [**GitHub Releases**](https://github.com/flyingsundaman/pet-for-vibecoder-sanity/releases/latest) and double-click to install.

> After completing the 3-step onboarding once, future launches start silently in the system tray with only your pet floating cleanly on the desktop.

---

## UI Showcase

### 1-Click AI Agent Integrations & Custom CLI Bindings
Auto-detects **Google Antigravity (IDE & CLI)**, **OpenAI Codex CLI**, **Claude Code**, **Cursor (IDE & CLI)**, and **Gemini CLI** — connects native Windows PowerShell / Unix hooks in 1 click, plus custom per-agent state overrides (`opencode`, `aider`, build scripts).

<img src="docs/screenshots/hub-agents.png" alt="VibePet AI Agents and Hooks Hub" width="860" />

---

### Custom App Bindings & 3-Second Window Picker
Click **Pick Active Window (3s)** and switch to Antigravity, a Codex terminal, Browser, Figma, or any app — zero `.exe` typing required. Includes live searchable windows and a **Privacy App Blacklist** for password managers & Incognito tabs.

<img src="docs/screenshots/hub-bindings.png" alt="VibePet App Bindings and Pick Active Window" width="860" />

---

### Pet Studio & Portable `.petpack` Format
Ships with **Byte the Vibe Cat** (8 pixel-art states: `idle`, `walk`, `coding`, `thinking`, `celebrate`, `error`, `sleep`, `talk`). Clone or import custom **PNG/WebP sprite sheets** or **GIF/APNG** animations, tune FPS & scale live, and share `.petpack` zip bundles.

<img src="docs/screenshots/hub-pet-studio.png" alt="VibePet Pet Studio" width="860" />

---

### Interactive AI Pet (BYOK + Local Ollama) & Guardrails
Supports **Ollama / LM Studio** (100% free & local), **OpenAI-Compatible** (OpenAI, OpenRouter, Groq, DeepSeek), **Anthropic**, and **Google Gemini**. API keys live strictly in **Windows Credential Manager** (never plaintext), with text-only privacy scope, hourly rate limits, and zero-token rubber-duck fallback.

<img src="docs/screenshots/hub-ai.png" alt="VibePet AI Pet BYOK and Ollama Settings" width="860" />

---

## Core Features at a Glance

| Pillar | What It Does |
| :--- | :--- |
| **Desktop Overlay** | Transparent, draggable, always-on-top pet with hover action strip (`Chat`, `Pat`, `DND`, `Hub`), dismissible speech bubbles, and `Ctrl+Shift+P` quick rubber-duck chat. |
| **1-Click AI Hooks** | Native loopback webhook (`127.0.0.1:47890/event`) + auto-configured hooks for **Antigravity**, **Codex CLI**, **Claude Code**, **Cursor**, and **Gemini CLI**. |
| **Custom Bind Anything** | Event-driven Win32 `SetWinEventHook` watcher, 3-second active window capture, title-pattern rules, custom CLI agent profiles, and privacy blacklist. |
| **Pet Studio (`.petpack`)** | Visual PNG/WebP sprite-sheet & GIF/APNG customizer with live preview, FPS/frame controls, persona prompt editor, and zip-safe import/export. |
| **Core Sanity Pack** | Coding streak tracker with hydration & 20-20-20 eye-break nudges, manual Do-Not-Disturb, Win32 fullscreen auto-quiet (`SHQueryUserNotificationState`), and gentle Web Audio chimes. |

---

## Local Webhook API

Trigger Byte from any script, terminal, or custom coding agent:

```bash
curl -X POST http://127.0.0.1:47890/event \
  -H "Content-Type: application/json" \
  -d '{"source":"antigravity","event":"done","message":"Tests green!"}'
```

Supported events: `thinking`, `done`, `error`, `needs_approval`, `custom`.

---

## Development

```bash
pnpm install
pnpm test
pnpm build

# Run Rust unit & integration tests
cd src-tauri && cargo test

# Run full Tauri desktop app locally (Windows)
pnpm tauri dev
```
