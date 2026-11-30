# VibePet — Pet Roster, Multi-Pet Squad & Pet Generation Guide

Panduan lengkap opsi pet bawaan, cara menjalankan **Multi-Pet Squad** (lebih dari 1 pet aktif sekaligus dengan binding agent berbeda), dan penjelasan detail **bagaimana sistem generate & rendering pet bekerja**.

---

## 1. Opsi Pet Bawaan (4 Mascot Pixel-Art)

VibePet v0.3.0 langsung membawa **4 mascot bawaan**, masing-masing lengkap dengan **8 state animasi** (`idle`, `walk`, `coding`, `thinking`, `celebrate`, `error`, `sleep`, `talk`) serta kepribadian & canned responses unik:

| ID | Nama | Visual & Gaya | Persona Default |
| :--- | :--- | :--- | :--- |
| `vibe-cat-default` | **Byte the Vibe Cat** | Kucing coding dark-slate dengan headphone emerald & mini laptop cyan | Senior dev santai, to-the-point, ramah |
| `spike-hedgehog` | **Spike the Hedgecoder** | Landak pixel berduri charcoal-cream dengan dasi kupu-kupu cyan | Cepat, semangat, cocok buat monitor terminal / Codex CLI |
| `mizu-duck` | **Quack the Rubber Duck** | Bebek karet kuning klasik dengan kacamata hitam pixel | Rubber-duck debugger deadpan & tajam |
| `pixel-shiba` | **Kibo the Shiba** | Shiba Inu oranye keemasan dengan syal merah | Hype-man loyal & pengingat istirahat anti-burnout |

---

## 2. Multi-Pet Squad (Hingga 6 Pet Aktif Sekaligus)

Di **Control Hub → Pet Studio → Desktop Pet Squad**, kamu bisa menambahkan hingga **6 pet aktif bersamaan** di desktop:

- Tiap pet punya **window transparan independen** (`overlay`, `overlay-pet-2`, dst.) sehingga bebas di-drag ke pojok layar mana saja atau ke monitor kedua.
- Tiap pet bisa punya **target binding sendiri** (`boundSource`):
  - **Contoh Setup Paralel**:
    - Pet #1: **Byte** → bind ke `Google Antigravity`
    - Pet #2: **Spike** → bind ke `OpenAI Codex CLI`
    - Pet #3: **Quack** → bind ke `Claude Code`
  - Ketika kamu menjalankan Antigravity dan Codex secara paralel, **Spike** langsung lompat `celebrate` saat Codex selesai, sementara **Byte** tetap dalam state `thinking` sampai Antigravity kelar!
- Audio chime otomatis hanya berbunyi **1 kali** meski beberapa pet bereaksi bersamaan, supaya tidak bergema.

---

## 3. Bagaimana Sistem Generate Pet Bekerja?

Ada **2 lapisan** di balik sistem pet VibePet: **Pipeline Generator Aset** dan **Runtime Sprite/GIF Engine**.

### A. Pipeline Procedural Pixel-Art Generator (`scripts/generate_assets.py`)
Keempat mascot bawaan di-generate secara deterministik memakai **Python stdlib murni** (`struct` + `zlib`, tanpa Pillow/ImageMagick):

```text
16×16 Logical ASCII Grid  ──▶  Palette Lookup (RGBA)  ──▶  4× Nearest-Neighbor Scale (64×64)
                                                                      │
                                                                      ▼
manifest.json + 8 PNGs   ◀──  PNG Encoder (IHDR/IDAT/IEND)  ◀──  Horizontal Strip Stitcher
```

1. **Logical Grid (`16×16`)**: Setiap frame digambar pada grid karakter 16×16 (mis. `K` = outline ink, `G` = emerald, `C` = cyan, `.` = transparan). Fungsi frame menerima parameter dinamis: `y_shift` (efek bobbing/lompat), `eyes` (`open`, `blink`, `happy`, `shock`, `focus`), `mouth`, `tail`, `paws`, dan `extra` (`laptop`, `think`, `confetti`, `alert`, `sleep`).
2. **Nearest-Neighbor Upscale (`4×`)**: Setiap 1 sel grid di-render menjadi blok `4×4` piksel solid → hasil frame `64×64` piksel tajam tanpa blur anti-aliasing.
3. **Horizontal Sprite Strip Stitching**: 2–4 frame per state dijahit secara horizontal (mis. `4 frame × 64px = 256×64 px`) lalu dikompres langsung menjadi file PNG RGBA standar.
4. **Manifest Generation**: Generator menulis `manifest.json` berisi metadata dimensi frame, jumlah frame, FPS, dan apakah animasi di-loop atau diputar sekali (`celebrate`, `error`).

### B. Runtime Renderer (`SpriteCanvas.tsx`)
Di dalam aplikasi Tauri/React:
- Untuk **Sprite Sheet (PNG/WebP)**: `<canvas>` mematikan smoothing (`ctx.imageSmoothingEnabled = false`) dan menghitung slice frame secara deterministik:
  `sx = (floor((elapsedMs / 1000) * fps) % frames) * frameWidth`
- Untuk **GIF / APNG**: dirender langsung sebagai `<img>` dengan CSS `image-rendering: pixelated`.

---

## 4. 3 Cara Bikin / Generate Pet Custom Sendiri

### Cara 1 — Tanpa Coding (Upload GIF / Sprite Sheet di Pet Studio)
1. Buka **Control Hub → Pet Studio**.
2. Pilih salah satu mascot bawaan → klik **Clone to Customize**.
3. Pilih state (mis. `idle`, `coding`, `celebrate`), lalu upload file **`.gif`**, **`.png`**, **`.webp`**, atau **`.apng`**.
4. Jika pakai sprite sheet PNG horizontal, atur `Frame W`, `Frame H`, `Frames`, dan `FPS` sambil lihat **Live Preview**.
5. Klik **Save Pet** → klik **Export `.petpack`** untuk share ke orang lain.

### Cara 2 — Bikin Pack `.petpack` Manual (Aseprite / Piskel / AI Image Generator)
`.petpack` hanyalah file **`.zip`** flat (tanpa subfolder bersarang) berisi `manifest.json` + file gambar:

```text
my-robot.petpack (zip)
├── manifest.json
├── idle.gif          # boleh campur GIF dan PNG spritesheet!
├── coding.png        # strip horizontal (mis. 256x64 = 4 frame 64x64)
├── celebrate.gif
└── error.gif
```

Contoh `manifest.json` minimal (cukup wajib punya state `idle`, state lain opsional):
```json
{
  "schemaVersion": 1,
  "id": "my-robot",
  "name": "Robo Buddy",
  "author": "your-handle",
  "defaultScale": 2.0,
  "personality": {
    "systemPrompt": "You are Robo Buddy, a cheerful tiny coding robot. Reply in 1-2 short sentences.",
    "cannedResponses": {
      "done": ["Beep boop! Build green!"],
      "error": ["Syntax spark detected! Check the stack trace."]
    }
  },
  "states": {
    "idle": { "type": "gif", "file": "idle.gif" },
    "coding": {
      "type": "spritesheet",
      "file": "coding.png",
      "frameWidth": 64,
      "frameHeight": 64,
      "frames": 4,
      "fps": 8,
      "loop": true
    }
  }
}
```
> **Keamanan Import**: Importer Rust (`petpack.rs`) otomatis menolak arsip zip-slip (`../`), subfolder tersembunyi, ekstensi berbahaya (hanya izinkan `.png`, `.webp`, `.gif`, `.apng`, `.wav`, `.ogg`, `.json`), dan file > 15 MB.

### Cara 3 — Tambah Mascot Procedural Baru via Python
Tambahkan fungsi `make_<pet>_frame(...)` dan entry baru di `MASCOT_SPECS` pada [`scripts/generate_assets.py`](../scripts/generate_assets.py), lalu jalankan:
```bash
python3 scripts/generate_assets.py
```
Seluruh 8 sprite sheet PNG + `manifest.json` akan langsung terbuat otomatis!
