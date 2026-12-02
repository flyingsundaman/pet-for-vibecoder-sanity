# VibePet `v0.5.0` Design — Smooth Cursor Drag, Desktop Throw-and-Fetch & Cozy Pet Care

## Intent & Goals
1. **Eliminate the high-lift drag glitch**: Users should be able to pick up any pet, lift it flush to the top edge of the screen (or across monitors), hold it still in mid-air as long as they want, or toss it playfully — with zero Windows Aero Snap, zero ceiling snap-back, and zero premature drag-lock release.
2. **Make the pet feel alive & playable**: Users can throw a pixel-art toy across their real desktop (over any open app) and watch their pet sprint across the taskbar, catch it, carry it back, and celebrate — plus feed the pet snacks with cute drop animations, floating hearts, and persistent cozy care stats.

## Non-Goals / Anti-Goals
- **No punishing Tamagotchi death/guilt**: Hunger and Happiness decay gently with soft floors (`15` / `20`) so vibecoders focusing on deep work are never penalized or interrupted during DND/fullscreen.
- **No regression to click-through**: The `"toy"` window is click-through, and all pet care bars/snack trays mount only while hovering or pinned so empty overlay pixels stay 100% click-through.

## Approach Chosen (vs Alternatives)
- **Cursor-Driven Rust Drag + Toss Physics** (chosen over Win32 `startDragging()`): Replacing `WM_NCLBUTTONDOWN/HTCAPTION` eliminates Windows Aero Snap at the top edge, reads true hardware mouse button state (`GetAsyncKeyState`), allows negative window `y` matching the `204px` transparent headroom above the sprite, and computes smooth release velocity.
- **Dedicated `72×72` Transparent `"toy"` Window** (chosen over in-window mini-ball): Allows toys to arc and bounce across the entire monitor workArea (500–800px) rather than being trapped inside the `320×340` pet frame.
- **Cozy Care Stats in `AppConfig.pet_care`** (chosen over separate DB): Zero extra dependencies, backward-compatible via `#[serde(default)]`, persisted atomically in `config.json`.

## Core Components
- **Rust Backend**:
  - `src-tauri/src/os/windows.rs` & `fallback.rs`: `is_primary_mouse_button_down()` via Win32 `GetAsyncKeyState` + `SM_SWAPBUTTON`.
  - `src-tauri/src/models.rs`: `PetCareState`, `SnackKind`, `ToyKind`, `DesktopToyState`, `OverlayDragEndedEvent`.
  - `src-tauri/src/lib.rs`: 16ms Rust loop driving active cursor drag + desktop toy parabolic physics + hit-testing; commands `begin_overlay_drag`, `end_overlay_drag`, `feed_pet`, `pat_pet`, `throw_desktop_toy`, `catch_desktop_toy`, `complete_toy_fetch`; gentle cozy decay in the 10s ticker.
- **Frontend**:
  - `src/lib/petPhysics.ts`: Sprite-aware top ceiling (`minY`), airborne horizontal toss momentum + wall bounce, and `chaseTarget` sprint steering.
  - `src/overlay/ToyOverlay.tsx` + `src/App.tsx` (`#/toy` route): Crisp pixel-art spinning toys (`yarn`, `star`, `bubble`, `ball`).
  - `src/overlay/OverlayApp.tsx`: Rust-backed smooth drag, inline snack tray (`fish`, `ramen`, `donut`, `matcha`), Play Fetch trigger, hover-only fullness/mood mini-bars, drop-snack & floating-heart animations, and chase/return state machine.
  - `src/hub/PetStudioTab.tsx`: Display live fullness/mood stats + quick Feed & Play Fetch actions per pet slot.
