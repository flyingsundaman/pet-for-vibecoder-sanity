#!/usr/bin/env python3
"""
Generates crisp pixel-art sprite sheets for the built-in mascot "Byte the Vibe Cat"
and valid Tauri v2 application icons (PNG + Windows ICO) using only Python stdlib.
"""
import json
import os
import struct
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PET_DIR = os.path.join(ROOT, "public", "default-pet")
ICON_DIR = os.path.join(ROOT, "src-tauri", "icons")

# Color palette (R, G, B, A)
PALETTE = {
    ".": (0, 0, 0, 0),          # Transparent
    "K": (24, 24, 37, 255),     # Dark ink outline
    "B": (49, 50, 68, 255),     # Fur dark slate-indigo
    "M": (69, 71, 90, 255),     # Fur mid tone
    "L": (245, 224, 220, 255),  # Belly / muzzle cream
    "P": (243, 139, 168, 255),  # Inner ear / blush pink
    "G": (166, 227, 161, 255),  # Phosphor emerald accent / visor
    "C": (137, 220, 235, 255),  # Cyan screen glow / sweat
    "Y": (249, 226, 175, 255),  # Warm amber / gold sparkle
    "R": (243, 100, 120, 255),  # Alert coral red
    "W": (255, 255, 255, 255),  # White highlight
    "D": (30, 30, 46, 255),     # Laptop body
    "S": (147, 153, 178, 255),  # Silver rim
}


def encode_png(width: int, height: int, rgba_bytes: bytes) -> bytes:
    def chunk(tag: bytes, data: bytes) -> bytes:
        crc = zlib.crc32(tag + data) & 0xFFFFFFFF
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", crc)

    raw = bytearray()
    stride = width * 4
    for y in range(height):
        raw.append(0)
        raw.extend(rgba_bytes[y * stride : (y + 1) * stride])

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )


def encode_ico(png_entries: list[tuple[int, bytes]]) -> bytes:
    # ICO header: reserved(0), type(1=icon), count
    header = struct.pack("<HHH", 0, 1, len(png_entries))
    offset = 6 + 16 * len(png_entries)
    directory = bytearray()
    blobs = bytearray()
    for size, png_data in png_entries:
        dim = 0 if size >= 256 else size
        directory.extend(
            struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(png_data), offset)
        )
        blobs.extend(png_data)
        offset += len(png_data)
    return header + bytes(directory) + bytes(blobs)


def render_grid(grid: list[str], scale: int = 4) -> tuple[int, int, bytearray]:
    gh = len(grid)
    gw = len(grid[0])
    w, h = gw * scale, gh * scale
    buf = bytearray(w * h * 4)
    for gy, row in enumerate(grid):
        for gx, ch in enumerate(row):
            r, g, b, a = PALETTE[ch]
            if a == 0:
                continue
            for sy in range(scale):
                py = gy * scale + sy
                for sx in range(scale):
                    px = gx * scale + sx
                    idx = (py * w + px) * 4
                    buf[idx : idx + 4] = bytes((r, g, b, a))
    return w, h, buf


def stitch_frames(frames: list[list[str]], scale: int = 4) -> bytes:
    rendered = [render_grid(f, scale) for f in frames]
    fw, fh, _ = rendered[0]
    total_w = fw * len(rendered)
    out = bytearray(total_w * fh * 4)
    for fi, (_, _, buf) in enumerate(rendered):
        for y in range(fh):
            src_start = y * fw * 4
            dst_start = (y * total_w + fi * fw) * 4
            out[dst_start : dst_start + fw * 4] = buf[src_start : src_start + fw * 4]
    return encode_png(total_w, fh, bytes(out))


def make_cat_base(
    y_shift: int = 0,
    eyes: str = "open",
    mouth: str = "cute",
    tail: int = 0,
    paws: str = "rest",
    extra: str = "none",
) -> list[str]:
    grid = [["." for _ in range(16)] for _ in range(16)]

    def put(x: int, y: int, ch: str):
        yy = y + y_shift
        if 0 <= x < 16 and 0 <= yy < 16:
            grid[yy][x] = ch

    def rect(x0: int, y0: int, x1: int, y1: int, ch: str):
        for y in range(y0, y1 + 1):
            for x in range(x0, x1 + 1):
                put(x, y, ch)

    if extra == "sleep":
        # Curled cozy cat body
        rect(3, 10, 12, 13, "B")
        rect(4, 9, 11, 12, "M")
        rect(5, 11, 9, 13, "L")
        # Ears
        put(4, 8, "K"); put(5, 8, "P"); put(9, 8, "K"); put(10, 8, "P")
        # Outline
        for x in range(3, 13):
            put(x, 14, "K")
        put(2, 11, "K"); put(2, 12, "K"); put(2, 13, "K")
        put(13, 11, "K"); put(13, 12, "K"); put(13, 13, "K")
        # Closed eyes
        put(5, 10, "K"); put(6, 10, "K")
        put(8, 10, "K"); put(9, 10, "K")
        # Zzz bubbles
        if tail == 0:
            put(11, 6, "C"); put(12, 6, "C"); put(11, 7, "C")
            put(13, 4, "W"); put(14, 4, "W")
        else:
            put(11, 5, "C"); put(12, 5, "C"); put(11, 6, "C")
            put(13, 2, "W"); put(14, 2, "W"); put(13, 3, "W")
        return ["".join(r) for r in grid]

    # Ears (pointed cat ears + tiny emerald headphone band!)
    put(4, 2, "K"); put(11, 2, "K")
    put(3, 3, "K"); put(4, 3, "P"); put(5, 3, "K")
    put(10, 3, "K"); put(11, 3, "P"); put(12, 3, "K")
    # Emerald headphone band across top
    for x in range(5, 11):
        put(x, 3, "G")

    # Head shape
    rect(3, 4, 12, 9, "B")
    rect(4, 4, 11, 8, "M")
    # Head outline
    for x in range(4, 12):
        put(x, 4, "B")
    for y in range(4, 10):
        put(2, y, "K")
        put(13, y, "K")
    # Headphone ear cups
    put(2, 6, "G"); put(2, 7, "G")
    put(13, 6, "G"); put(13, 7, "G")

    # Blush cheeks
    put(4, 8, "P")
    put(11, 8, "P")

    # Eyes
    if eyes == "open":
        put(5, 6, "G"); put(5, 7, "K"); put(6, 6, "W")
        put(9, 6, "G"); put(9, 7, "K"); put(10, 6, "W")
    elif eyes == "blink":
        put(5, 7, "K"); put(6, 7, "K")
        put(9, 7, "K"); put(10, 7, "K")
    elif eyes == "happy":
        put(5, 7, "G"); put(6, 6, "G")
        put(9, 6, "G"); put(10, 7, "G")
    elif eyes == "shock":
        put(5, 6, "W"); put(6, 6, "W"); put(5, 7, "R"); put(6, 7, "W")
        put(9, 6, "W"); put(10, 6, "W"); put(9, 7, "R"); put(10, 7, "W")
    elif eyes == "focus":
        put(5, 6, "C"); put(6, 6, "W")
        put(9, 6, "C"); put(10, 6, "W")

    # Muzzle & mouth
    put(7, 8, "L"); put(8, 8, "L")
    if mouth == "open":
        put(7, 8, "P"); put(8, 8, "P")
        put(7, 9, "K"); put(8, 9, "K")
    elif mouth == "err":
        put(7, 8, "K"); put(8, 8, "K")

    # Body
    rect(4, 10, 11, 13, "B")
    rect(6, 10, 9, 13, "L")  # cream belly
    for y in range(10, 14):
        put(3, y, "K")
        put(12, y, "K")
    for x in range(4, 12):
        put(x, 14, "K")

    # Tail
    if tail == 0:
        put(13, 12, "B"); put(14, 11, "B"); put(14, 10, "G")
    elif tail == 1:
        put(13, 12, "B"); put(14, 12, "B"); put(15, 11, "G")
    else:
        put(13, 11, "B"); put(14, 10, "B"); put(13, 9, "G")

    # Paws
    if paws == "rest":
        put(5, 13, "L"); put(10, 13, "L")
    elif paws == "walk_a":
        put(4, 14, "L"); put(10, 13, "L")
    elif paws == "walk_b":
        put(6, 13, "L"); put(11, 14, "L")
    elif paws == "up":
        put(2, 9, "L"); put(13, 9, "L")
    elif paws == "type_a":
        put(5, 11, "L"); put(10, 12, "L")
    elif paws == "type_b":
        put(5, 12, "L"); put(10, 11, "L")

    # Extra props / effects
    if extra == "laptop":
        rect(4, 12, 11, 14, "D")
        rect(5, 12, 10, 13, "C")
        put(6, 12, "W"); put(9, 13, "G")
    elif extra == "think_a":
        put(13, 2, "Y"); put(14, 1, "Y")
    elif extra == "think_b":
        put(13, 1, "Y"); put(14, 1, "W"); put(14, 2, "Y")
    elif extra == "confetti_a":
        put(1, 2, "Y"); put(14, 3, "P"); put(2, 5, "C"); put(14, 6, "G")
    elif extra == "confetti_b":
        put(2, 1, "G"); put(13, 1, "Y"); put(1, 4, "P"); put(15, 5, "C")
    elif extra == "alert_a":
        put(14, 1, "R"); put(14, 2, "R"); put(14, 4, "R")
        put(1, 5, "C")
    elif extra == "alert_b":
        put(14, 2, "R"); put(14, 3, "R"); put(14, 5, "R")
        put(1, 6, "C")

    return ["".join(r) for r in grid]


def main():
    os.makedirs(PET_DIR, exist_ok=True)
    os.makedirs(ICON_DIR, exist_ok=True)

    states = {
        "idle": [
            make_cat_base(0, "open", "cute", 0, "rest"),
            make_cat_base(0, "open", "cute", 1, "rest"),
            make_cat_base(1, "blink", "cute", 1, "rest"),
            make_cat_base(0, "open", "cute", 2, "rest"),
        ],
        "walk": [
            make_cat_base(0, "open", "cute", 0, "walk_a"),
            make_cat_base(-1, "open", "cute", 1, "rest"),
            make_cat_base(0, "open", "cute", 2, "walk_b"),
            make_cat_base(-1, "open", "cute", 1, "rest"),
        ],
        "coding": [
            make_cat_base(0, "focus", "cute", 0, "type_a", "laptop"),
            make_cat_base(0, "focus", "cute", 1, "type_b", "laptop"),
            make_cat_base(0, "focus", "cute", 0, "type_a", "laptop"),
            make_cat_base(1, "blink", "cute", 2, "type_b", "laptop"),
        ],
        "thinking": [
            make_cat_base(0, "focus", "cute", 0, "rest", "think_a"),
            make_cat_base(0, "focus", "cute", 1, "rest", "think_b"),
            make_cat_base(-1, "focus", "cute", 2, "rest", "think_a"),
            make_cat_base(0, "blink", "cute", 1, "rest", "think_b"),
        ],
        "celebrate": [
            make_cat_base(-1, "happy", "open", 0, "up", "confetti_a"),
            make_cat_base(-2, "happy", "open", 1, "up", "confetti_b"),
            make_cat_base(-1, "happy", "open", 2, "up", "confetti_a"),
            make_cat_base(0, "happy", "cute", 1, "rest", "confetti_b"),
        ],
        "error": [
            make_cat_base(0, "shock", "err", 0, "up", "alert_a"),
            make_cat_base(-1, "shock", "err", 2, "up", "alert_b"),
            make_cat_base(0, "shock", "err", 0, "up", "alert_a"),
            make_cat_base(0, "shock", "err", 1, "rest", "alert_b"),
        ],
        "sleep": [
            make_cat_base(0, "blink", "cute", 0, "rest", "sleep"),
            make_cat_base(0, "blink", "cute", 1, "rest", "sleep"),
        ],
        "talk": [
            make_cat_base(0, "open", "open", 0, "rest"),
            make_cat_base(0, "happy", "cute", 1, "rest"),
        ],
    }

    manifest_states = {}
    fps_map = {
        "idle": 4,
        "walk": 7,
        "coding": 8,
        "thinking": 5,
        "celebrate": 8,
        "error": 7,
        "sleep": 2,
        "talk": 6,
    }
    loop_map = {
        "idle": True,
        "walk": True,
        "coding": True,
        "thinking": True,
        "celebrate": False,
        "error": False,
        "sleep": True,
        "talk": True,
    }

    for name, frames in states.items():
        png_data = stitch_frames(frames, scale=4)
        with open(os.path.join(PET_DIR, f"{name}.png"), "wb") as f:
            f.write(png_data)
        manifest_states[name] = {
            "type": "spritesheet",
            "file": f"{name}.png",
            "frameWidth": 64,
            "frameHeight": 64,
            "frames": len(frames),
            "fps": fps_map[name],
            "loop": loop_map[name],
        }

    manifest = {
        "schemaVersion": 1,
        "id": "vibe-cat-default",
        "name": "Byte the Vibe Cat",
        "author": "flyingsundaman",
        "defaultScale": 2.0,
        "personality": {
            "systemPrompt": (
                "You are Byte, a calm, slightly witty senior-dev cat desktop pet. "
                "Help the developer stay sane while coding. Reply in 1-2 short, practical sentences."
            ),
            "cannedResponses": {
                "thinking": [
                    "Agent's cooking... grab a sip of water.",
                    "Compiling thoughts. Stay chill.",
                ],
                "done": [
                    "Ship it! Agent finished — time to inspect the diff.",
                    "Green light! Your agent wrapped up.",
                ],
                "error": [
                    "Oof, red text. Breathe and check the first stack frame.",
                    "Hit a snag. Click me if you want to rubber-duck it.",
                ],
                "needs_approval": [
                    "Heads up — your coding agent is waiting on your approval!",
                    "Ping! Agent needs a quick OK from you.",
                ],
                "break": [
                    "Long coding streak! Drink water & look 20ft away for 20 seconds.",
                    "Posture & stretch check — your future back says thanks.",
                ],
                "chat_fallback": [
                    "Meow! Add an API key or Ollama URL in Control Hub -> AI to chat with an LLM.",
                    "Rubber-duck mode: explain the bug to me out loud — half the time the fix pops right out.",
                ],
            },
        },
        "states": manifest_states,
    }

    with open(os.path.join(PET_DIR, "manifest.json"), "w", encoding="utf-8") as f:
        json.dump(manifest, f, indent=2)

    # Generate app icons using the hero idle frame on a rounded dark-slate badge
    hero_grid = make_cat_base(0, "open", "cute", 0, "rest")

    def make_icon_png(size: int) -> bytes:
        scale = size // 16
        _, _, fg = render_grid(hero_grid, scale)
        buf = bytearray(size * size * 4)
        bg = (24, 24, 37, 255)
        border = (166, 227, 161, 255)
        radius = size * 0.22
        for y in range(size):
            for x in range(size):
                # Simple rounded-rect mask
                dx = max(radius - x, 0, x - (size - 1 - radius))
                dy = max(radius - y, 0, y - (size - 1 - radius))
                dist = (dx * dx + dy * dy) ** 0.5
                idx = (y * size + x) * 4
                if dist <= radius:
                    if dist >= radius - max(1.5, size * 0.04):
                        buf[idx : idx + 4] = bytes(border)
                    else:
                        buf[idx : idx + 4] = bytes(bg)
                    if fg[idx + 3] > 0:
                        buf[idx : idx + 4] = fg[idx : idx + 4]
        return encode_png(size, size, bytes(buf))

    icon_32 = make_icon_png(32)
    icon_128 = make_icon_png(128)
    icon_256 = make_icon_png(256)

    with open(os.path.join(ICON_DIR, "32x32.png"), "wb") as f:
        f.write(icon_32)
    with open(os.path.join(ICON_DIR, "128x128.png"), "wb") as f:
        f.write(icon_128)
    with open(os.path.join(ICON_DIR, "128x128@2x.png"), "wb") as f:
        f.write(icon_256)
    with open(os.path.join(ICON_DIR, "icon.png"), "wb") as f:
        f.write(icon_256)
    with open(os.path.join(ICON_DIR, "icon.ico"), "wb") as f:
        f.write(encode_ico([(32, icon_32), (128, icon_128), (256, icon_256)]))

    print(f"Generated {len(states)} sprite sheets in {PET_DIR} and icons in {ICON_DIR}")


if __name__ == "__main__":
    main()
