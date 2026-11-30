#!/usr/bin/env python3
"""
Procedural pixel-art mascot generator for VibePet.
Generates 4 built-in mascots (8 animation states each, 64x64 per frame) + app icons
using only Python standard library (zero external dependencies).

Mascots generated:
  1. vibe-cat-default  — Byte the Vibe Cat (dark slate coding cat + emerald headphones)
  2. spike-hedgehog    — Spike the Hedgecoder (cream/charcoal spiky hedgehog + cyan bowtie)
  3. mizu-duck         — Quack the Rubber Duck (golden rubber duck + pixel shades)
  4. pixel-shiba       — Kibo the Shiba (warm orange Shiba Inu + coral scarf)
"""
import json
import os
import shutil
import struct
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BUILTIN_ROOT = os.path.join(ROOT, "public", "builtin-pets")
LEGACY_DEFAULT_DIR = os.path.join(ROOT, "public", "default-pet")
ICON_DIR = os.path.join(ROOT, "src-tauri", "icons")

PALETTE = {
    ".": (0, 0, 0, 0),          # Transparent
    "K": (24, 24, 37, 255),     # Dark ink outline
    "B": (49, 50, 68, 255),     # Cat dark slate-indigo
    "M": (69, 71, 90, 255),     # Cat mid tone
    "L": (245, 224, 220, 255),  # Cream belly / muzzle
    "P": (243, 139, 168, 255),  # Blush pink
    "G": (166, 227, 161, 255),  # Phosphor emerald
    "C": (137, 220, 235, 255),  # Cyan glow / bowtie
    "Y": (249, 226, 175, 255),  # Warm amber / sparkle
    "R": (243, 100, 120, 255),  # Alert coral red / scarf
    "W": (255, 255, 255, 255),  # Pure white
    "D": (30, 30, 46, 255),     # Laptop body / dark shades
    "S": (147, 153, 178, 255),  # Silver rim
    # Hedgehog palette
    "H": (92, 95, 114, 255),    # Spikes charcoal-gray
    "h": (124, 128, 150, 255),  # Spikes highlight
    "E": (242, 233, 218, 255),  # Warm ivory face/belly
    "e": (222, 208, 187, 255),  # Soft shadow beige
    # Duck palette
    "U": (250, 204, 72, 255),   # Bright duck yellow
    "u": (232, 173, 44, 255),   # Duck shade gold
    "O": (244, 130, 56, 255),   # Orange beak / feet
    # Shiba palette
    "A": (229, 146, 72, 255),   # Shiba orange-gold fur
    "a": (196, 113, 49, 255),   # Shiba darker fur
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


def apply_common_extras(put, rect, extra: str):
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
        put(14, 1, "R"); put(14, 2, "R"); put(14, 4, "R"); put(1, 5, "C")
    elif extra == "alert_b":
        put(14, 2, "R"); put(14, 3, "R"); put(14, 5, "R"); put(1, 6, "C")


# ---------------------------------------------------------------------------
# 1. BYTE THE VIBE CAT
# ---------------------------------------------------------------------------
def make_cat_frame(y_shift=0, eyes="open", mouth="cute", tail=0, paws="rest", extra="none"):
    grid = [["." for _ in range(16)] for _ in range(16)]

    def put(x, y, ch):
        yy = y + y_shift
        if 0 <= x < 16 and 0 <= yy < 16:
            grid[yy][x] = ch

    def rect(x0, y0, x1, y1, ch):
        for y in range(y0, y1 + 1):
            for x in range(x0, x1 + 1):
                put(x, y, ch)

    if extra == "sleep":
        rect(3, 10, 12, 13, "B"); rect(4, 9, 11, 12, "M"); rect(5, 11, 9, 13, "L")
        put(4, 8, "K"); put(5, 8, "P"); put(9, 8, "K"); put(10, 8, "P")
        for x in range(3, 13): put(x, 14, "K")
        for y in range(11, 14): put(2, y, "K"); put(13, y, "K")
        put(5, 10, "K"); put(6, 10, "K"); put(8, 10, "K"); put(9, 10, "K")
        if tail == 0:
            put(11, 6, "C"); put(12, 6, "C"); put(11, 7, "C")
        else:
            put(11, 5, "C"); put(12, 5, "C"); put(11, 6, "C")
        return ["".join(r) for r in grid]

    put(4, 2, "K"); put(11, 2, "K")
    put(3, 3, "K"); put(4, 3, "P"); put(5, 3, "K")
    put(10, 3, "K"); put(11, 3, "P"); put(12, 3, "K")
    for x in range(5, 11): put(x, 3, "G")

    rect(3, 4, 12, 9, "B"); rect(4, 4, 11, 8, "M")
    for x in range(4, 12): put(x, 4, "B")
    for y in range(4, 10): put(2, y, "K"); put(13, y, "K")
    put(2, 6, "G"); put(2, 7, "G"); put(13, 6, "G"); put(13, 7, "G")
    put(4, 8, "P"); put(11, 8, "P")

    if eyes == "open":
        put(5, 6, "G"); put(5, 7, "K"); put(6, 6, "W")
        put(9, 6, "G"); put(9, 7, "K"); put(10, 6, "W")
    elif eyes == "blink":
        put(5, 7, "K"); put(6, 7, "K"); put(9, 7, "K"); put(10, 7, "K")
    elif eyes == "happy":
        put(5, 7, "G"); put(6, 6, "G"); put(9, 6, "G"); put(10, 7, "G")
    elif eyes == "shock":
        put(5, 6, "W"); put(6, 6, "W"); put(5, 7, "R"); put(6, 7, "W")
        put(9, 6, "W"); put(10, 6, "W"); put(9, 7, "R"); put(10, 7, "W")
    elif eyes == "focus":
        put(5, 6, "C"); put(6, 6, "W"); put(9, 6, "C"); put(10, 6, "W")

    put(7, 8, "L"); put(8, 8, "L")
    if mouth == "open":
        put(7, 8, "P"); put(8, 8, "P"); put(7, 9, "K"); put(8, 9, "K")
    elif mouth == "err":
        put(7, 8, "K"); put(8, 8, "K")

    rect(4, 10, 11, 13, "B"); rect(6, 10, 9, 13, "L")
    for y in range(10, 14): put(3, y, "K"); put(12, y, "K")
    for x in range(4, 12): put(x, 14, "K")

    if tail == 0:
        put(13, 12, "B"); put(14, 11, "B"); put(14, 10, "G")
    elif tail == 1:
        put(13, 12, "B"); put(14, 12, "B"); put(15, 11, "G")
    else:
        put(13, 11, "B"); put(14, 10, "B"); put(13, 9, "G")

    if paws == "rest": put(5, 13, "L"); put(10, 13, "L")
    elif paws == "walk_a": put(4, 14, "L"); put(10, 13, "L")
    elif paws == "walk_b": put(6, 13, "L"); put(11, 14, "L")
    elif paws == "up": put(2, 9, "L"); put(13, 9, "L")
    elif paws == "type_a": put(5, 11, "L"); put(10, 12, "L")
    elif paws == "type_b": put(5, 12, "L"); put(10, 11, "L")

    apply_common_extras(put, rect, extra)
    return ["".join(r) for r in grid]


# ---------------------------------------------------------------------------
# 2. SPIKE THE HEDGECODER (Pixel Hedgehog + Cyan Bowtie)
# ---------------------------------------------------------------------------
def make_hedgehog_frame(y_shift=0, eyes="open", mouth="cute", tail=0, paws="rest", extra="none"):
    grid = [["." for _ in range(16)] for _ in range(16)]

    def put(x, y, ch):
        yy = y + y_shift
        if 0 <= x < 16 and 0 <= yy < 16:
            grid[yy][x] = ch

    def rect(x0, y0, x1, y1, ch):
        for y in range(y0, y1 + 1):
            for x in range(x0, x1 + 1):
                put(x, y, ch)

    if extra == "sleep":
        # Curled spiky ball
        rect(3, 9, 12, 13, "H"); rect(4, 8, 11, 12, "h")
        rect(5, 11, 10, 13, "E")
        put(4, 7, "H"); put(7, 7, "H"); put(10, 7, "H")
        put(2, 10, "H"); put(13, 10, "H")
        for x in range(3, 13): put(x, 14, "K")
        put(6, 11, "K"); put(9, 11, "K")
        if tail == 0: put(12, 6, "C"); put(13, 6, "C")
        else: put(12, 5, "C"); put(13, 5, "C")
        return ["".join(r) for r in grid]

    # Spiky halo silhouette
    for sx, sy in [(6, 2), (9, 2), (4, 3), (7, 2), (11, 3), (3, 5), (12, 5), (2, 7), (13, 7), (2, 9), (13, 9), (3, 11), (12, 11)]:
        put(sx, sy, "H")
    rect(4, 3, 11, 13, "H")
    rect(3, 5, 12, 12, "H")
    # Inner spike highlights
    put(5, 3, "h"); put(8, 3, "h"); put(10, 3, "h")
    put(3, 6, "h"); put(12, 6, "h")

    # Cute round ears
    put(4, 4, "E"); put(11, 4, "E")

    # Warm cream face & chubby belly
    rect(5, 5, 10, 12, "E")
    rect(4, 6, 11, 11, "E")
    rect(5, 12, 10, 13, "e")
    for x in range(4, 12): put(x, 14, "K")

    # Blush
    put(4, 8, "P"); put(11, 8, "P")

    # Eyes
    if eyes == "open":
        put(5, 7, "K"); put(6, 7, "K"); put(5, 6, "W")
        put(9, 7, "K"); put(10, 7, "K"); put(9, 6, "W")
    elif eyes == "blink":
        put(5, 7, "K"); put(6, 7, "K"); put(9, 7, "K"); put(10, 7, "K")
    elif eyes == "happy":
        put(5, 7, "K"); put(6, 6, "K"); put(9, 6, "K"); put(10, 7, "K")
    elif eyes == "shock":
        put(5, 6, "W"); put(6, 6, "W"); put(5, 7, "R"); put(6, 7, "W")
        put(9, 6, "W"); put(10, 6, "W"); put(9, 7, "R"); put(10, 7, "W")
    elif eyes == "focus":
        put(5, 7, "C"); put(6, 7, "K"); put(9, 7, "C"); put(10, 7, "K")

    # Tiny nose / mouth
    put(7, 8, "K"); put(8, 8, "K")
    if mouth == "open":
        put(7, 9, "P"); put(8, 9, "P")

    # Signature cyan bowtie!
    put(6, 10, "C"); put(7, 10, "W"); put(8, 10, "C"); put(9, 10, "C")
    put(6, 11, "C"); put(9, 11, "C")

    # Paws
    if paws == "rest": put(5, 13, "K"); put(10, 13, "K")
    elif paws == "walk_a": put(4, 14, "e"); put(10, 13, "K")
    elif paws == "walk_b": put(6, 13, "K"); put(11, 14, "e")
    elif paws == "up": put(2, 9, "E"); put(13, 9, "E")
    elif paws == "type_a": put(5, 11, "E"); put(10, 12, "E")
    elif paws == "type_b": put(5, 12, "E"); put(10, 11, "E")

    apply_common_extras(put, rect, extra)
    return ["".join(r) for r in grid]


# ---------------------------------------------------------------------------
# 3. QUACK THE RUBBER DUCK (Golden Duck + Cool Dev Shades)
# ---------------------------------------------------------------------------
def make_duck_frame(y_shift=0, eyes="open", mouth="cute", tail=0, paws="rest", extra="none"):
    grid = [["." for _ in range(16)] for _ in range(16)]

    def put(x, y, ch):
        yy = y + y_shift
        if 0 <= x < 16 and 0 <= yy < 16:
            grid[yy][x] = ch

    def rect(x0, y0, x1, y1, ch):
        for y in range(y0, y1 + 1):
            for x in range(x0, x1 + 1):
                put(x, y, ch)

    if extra == "sleep":
        rect(3, 10, 12, 13, "U"); rect(4, 9, 11, 12, "U"); rect(4, 12, 11, 13, "u")
        put(6, 11, "O"); put(7, 11, "O"); put(8, 11, "O")
        put(5, 10, "K"); put(9, 10, "K")
        for x in range(3, 13): put(x, 14, "K")
        if tail == 0: put(12, 6, "C"); put(13, 6, "C")
        else: put(12, 5, "C"); put(13, 5, "C")
        return ["".join(r) for r in grid]

    # Cute tuft on top
    put(7, 2, "U"); put(8, 2, "U"); put(8, 1, "u")
    # Round head
    rect(4, 3, 11, 8, "U")
    for x in range(5, 11): put(x, 2, "K")
    for y in range(4, 9): put(3, y, "K"); put(12, y, "K")
    # Body
    rect(3, 9, 12, 13, "U")
    rect(4, 11, 11, 13, "u")
    for y in range(9, 14): put(2, y, "K"); put(13, y, "K")
    for x in range(3, 13): put(x, 14, "K")

    # Wing accent
    if tail == 0:
        put(11, 10, "W"); put(11, 11, "u")
    else:
        put(12, 10, "W"); put(12, 11, "u")

    # Eyes / Cool shades
    if eyes == "focus":
        # Cool dark dev sunglasses with cyan glint!
        rect(4, 5, 11, 6, "D")
        put(5, 5, "C"); put(9, 5, "C")
    elif eyes == "open":
        put(5, 5, "K"); put(5, 6, "K"); put(6, 5, "W")
        put(10, 5, "K"); put(10, 6, "K"); put(9, 5, "W")
    elif eyes == "blink":
        put(5, 6, "K"); put(6, 6, "K"); put(9, 6, "K"); put(10, 6, "K")
    elif eyes == "happy":
        put(5, 6, "K"); put(6, 5, "K"); put(9, 5, "K"); put(10, 6, "K")
    elif eyes == "shock":
        put(5, 5, "W"); put(6, 5, "R"); put(9, 5, "W"); put(10, 5, "R")

    # Orange beak
    rect(6, 7, 9, 8, "O")
    if mouth == "open":
        put(7, 8, "R"); put(8, 8, "R")

    # Orange webbed feet
    if paws == "walk_a": put(4, 14, "O"); put(5, 14, "O"); put(10, 13, "O")
    elif paws == "walk_b": put(5, 13, "O"); put(10, 14, "O"); put(11, 14, "O")
    elif paws == "up": put(2, 8, "U"); put(13, 8, "U")
    else: put(5, 14, "O"); put(10, 14, "O")

    apply_common_extras(put, rect, extra)
    return ["".join(r) for r in grid]


# ---------------------------------------------------------------------------
# 4. KIBO THE SHIBA (Golden Shiba Inu + Coral Scarf)
# ---------------------------------------------------------------------------
def make_shiba_frame(y_shift=0, eyes="open", mouth="cute", tail=0, paws="rest", extra="none"):
    grid = [["." for _ in range(16)] for _ in range(16)]

    def put(x, y, ch):
        yy = y + y_shift
        if 0 <= x < 16 and 0 <= yy < 16:
            grid[yy][x] = ch

    def rect(x0, y0, x1, y1, ch):
        for y in range(y0, y1 + 1):
            for x in range(x0, x1 + 1):
                put(x, y, ch)

    if extra == "sleep":
        rect(3, 10, 12, 13, "A"); rect(5, 11, 10, 13, "E")
        put(4, 9, "a"); put(10, 9, "a")
        put(6, 11, "K"); put(9, 11, "K")
        for x in range(3, 13): put(x, 14, "K")
        if tail == 0: put(12, 6, "C"); put(13, 6, "C")
        else: put(12, 5, "C"); put(13, 5, "C")
        return ["".join(r) for r in grid]

    # Pointy Shiba ears
    put(4, 2, "K"); put(11, 2, "K")
    put(3, 3, "a"); put(4, 3, "E"); put(5, 3, "A")
    put(10, 3, "A"); put(11, 3, "E"); put(12, 3, "a")

    # Shiba head (orange top, cream cheeks/muzzle)
    rect(3, 4, 12, 9, "A")
    rect(4, 7, 11, 9, "E")
    put(5, 5, "E"); put(10, 5, "E")  # classic Shiba eyebrow dots!
    for y in range(4, 10): put(2, y, "K"); put(13, y, "K")

    # Coral red dev scarf
    rect(4, 10, 11, 10, "R")
    put(10, 11, "R")

    # Eyes
    if eyes == "open":
        put(5, 6, "K"); put(6, 6, "W"); put(9, 6, "K"); put(10, 6, "W")
    elif eyes == "blink":
        put(5, 6, "K"); put(6, 6, "K"); put(9, 6, "K"); put(10, 6, "K")
    elif eyes == "happy":
        put(5, 7, "K"); put(6, 6, "K"); put(9, 6, "K"); put(10, 7, "K")
    elif eyes == "shock":
        put(5, 6, "W"); put(6, 6, "R"); put(9, 6, "W"); put(10, 6, "R")
    elif eyes == "focus":
        put(5, 6, "C"); put(6, 6, "K"); put(9, 6, "C"); put(10, 6, "K")

    # Snout & smile
    put(7, 8, "K"); put(8, 8, "K")
    if mouth == "open":
        put(7, 9, "P"); put(8, 9, "P")

    # Body
    rect(4, 11, 11, 13, "A"); rect(6, 11, 9, 13, "E")
    for y in range(10, 14): put(3, y, "K"); put(12, y, "K")
    for x in range(4, 12): put(x, 14, "K")

    # Curled fluffy tail
    if tail == 0: put(13, 11, "A"); put(14, 10, "E"); put(13, 9, "A")
    else: put(13, 12, "A"); put(14, 11, "E"); put(14, 10, "A")

    if paws == "rest": put(5, 13, "E"); put(10, 13, "E")
    elif paws == "walk_a": put(4, 14, "E"); put(10, 13, "E")
    elif paws == "walk_b": put(6, 13, "E"); put(11, 14, "E")
    elif paws == "up": put(2, 9, "E"); put(13, 9, "E")
    elif paws == "type_a": put(5, 11, "E"); put(10, 12, "E")
    elif paws == "type_b": put(5, 12, "E"); put(10, 11, "E")

    apply_common_extras(put, rect, extra)
    return ["".join(r) for r in grid]


MASCOT_SPECS = [
    {
        "id": "vibe-cat-default",
        "name": "Byte the Vibe Cat",
        "author": "flyingsundaman",
        "fn": make_cat_frame,
        "system_prompt": (
            "You are Byte, a calm, slightly witty senior-dev cat desktop pet. "
            "Help the developer stay sane while coding. Reply in 1-2 short, practical sentences."
        ),
        "canned": {
            "thinking": ["Agent's cooking... grab a sip of water.", "Compiling thoughts. Stay chill."],
            "done": ["Ship it! Agent finished — time to inspect the diff.", "Green light! Your agent wrapped up."],
            "error": ["Oof, red text. Breathe and check the first stack frame.", "Hit a snag. Click me to rubber-duck it."],
            "needs_approval": ["Heads up — your coding agent is waiting on your approval!", "Ping! Agent needs a quick OK."],
            "break": ["Long coding streak! Drink water & look 20ft away for 20s.", "Posture & stretch check — your spine thanks you."],
            "chat_fallback": ["Meow! Configure Ollama or an API key in Control Hub -> AI to chat with an LLM.", "Rubber-duck mode: explain the bug out loud!"],
        },
    },
    {
        "id": "spike-hedgehog",
        "name": "Spike the Hedgecoder",
        "author": "flyingsundaman",
        "fn": make_hedgehog_frame,
        "system_prompt": (
            "You are Spike, a sharp, upbeat pixel hedgehog terminal companion wearing a cyan bowtie. "
            "Give punchy, encouraging 1-2 sentence dev replies."
        ),
        "canned": {
            "thinking": ["Quills up! Agent is crunching tokens...", "Scanning the codebase at turbo speed."],
            "done": ["Clean run! All quills aligned — ready to review.", "Task nailed! Go peek at the diff."],
            "error": ["Prickly stack trace! Let's isolate the smallest repro.", "Red alert — don't panic, read line 1."],
            "needs_approval": ["Hey! Your agent paused for your green light.", "Approval ping from your terminal!"],
            "break": ["Uncurl from the keyboard! Hydrate & stretch for 30s.", "Eye break check — look away from the monitor."],
            "chat_fallback": ["Add Ollama or an API key in AI Pet tab for smart replies!", "Tell me what you expected vs what actually happened."],
        },
    },
    {
        "id": "mizu-duck",
        "name": "Quack the Rubber Duck",
        "author": "flyingsundaman",
        "fn": make_duck_frame,
        "system_prompt": (
            "You are Quack, a deadpan rubber-duck debugger wearing pixel shades. "
            "Ask one sharp clarifying question or give a dry 1-2 sentence debugging hint."
        ),
        "canned": {
            "thinking": ["Quack... agent is thinking so you don't have to.", "Processing... don't touch the keyboard yet."],
            "done": ["Quack! Agent finished. Trust, but verify the diff.", "Done and dusted. Tests green?"],
            "error": ["Classic bug. Explain your assumption to the duck.", "Quack — error spotted. Check the inputs first."],
            "needs_approval": ["Quack! Agent wants permission before running that.", "Approval needed in your agent window."],
            "break": ["Even rubber ducks float away sometimes. Drink water!", "20-20-20 break: blink and hydrate."],
            "chat_fallback": ["Quack! Explain the bug line by line — you'll spot it.", "Hook up Ollama or BYOK in AI Pet tab to upgrade my brain."],
        },
    },
    {
        "id": "pixel-shiba",
        "name": "Kibo the Shiba",
        "author": "flyingsundaman",
        "fn": make_shiba_frame,
        "system_prompt": (
            "You are Kibo, an enthusiastic, loyal pixel Shiba Inu coding buddy wearing a red scarf. "
            "Keep morale high and replies practical in 1-2 short sentences."
        ),
        "canned": {
            "thinking": ["Woof! Watching the agent cook...", "Good things compiling! Hold tight."],
            "done": ["Much green! Very ship! Agent is done!", "Woof! Ready for your review!"],
            "error": ["Ruff build! We'll squash this bug together.", "Error found — take a breath and check the logs."],
            "needs_approval": ["Bork! Your agent needs an approval click!", "Heads up! Waiting on your OK."],
            "break": ["Walkies time! Stand up, stretch, and sip some water.", "Good devs take breaks — 20s eye rest!"],
            "chat_fallback": ["Woof! Connect Ollama or an API key in AI Pet tab to chat!", "Tell Kibo what's stuck — I'm all ears!"],
        },
    },
]


def build_states(fn):
    return {
        "idle": [
            fn(0, "open", "cute", 0, "rest"),
            fn(0, "open", "cute", 1, "rest"),
            fn(1, "blink", "cute", 1, "rest"),
            fn(0, "open", "cute", 2, "rest"),
        ],
        "walk": [
            fn(0, "open", "cute", 0, "walk_a"),
            fn(-1, "open", "cute", 1, "rest"),
            fn(0, "open", "cute", 2, "walk_b"),
            fn(-1, "open", "cute", 1, "rest"),
        ],
        "coding": [
            fn(0, "focus", "cute", 0, "type_a", "laptop"),
            fn(0, "focus", "cute", 1, "type_b", "laptop"),
            fn(0, "focus", "cute", 0, "type_a", "laptop"),
            fn(1, "blink", "cute", 2, "type_b", "laptop"),
        ],
        "thinking": [
            fn(0, "focus", "cute", 0, "rest", "think_a"),
            fn(0, "focus", "cute", 1, "rest", "think_b"),
            fn(-1, "focus", "cute", 2, "rest", "think_a"),
            fn(0, "blink", "cute", 1, "rest", "think_b"),
        ],
        "celebrate": [
            fn(-1, "happy", "open", 0, "up", "confetti_a"),
            fn(-2, "happy", "open", 1, "up", "confetti_b"),
            fn(-1, "happy", "open", 2, "up", "confetti_a"),
            fn(0, "happy", "cute", 1, "rest", "confetti_b"),
        ],
        "error": [
            fn(0, "shock", "err", 0, "up", "alert_a"),
            fn(-1, "shock", "err", 2, "up", "alert_b"),
            fn(0, "shock", "err", 0, "up", "alert_a"),
            fn(0, "shock", "err", 1, "rest", "alert_b"),
        ],
        "sleep": [
            fn(0, "blink", "cute", 0, "rest", "sleep"),
            fn(0, "blink", "cute", 1, "rest", "sleep"),
        ],
        "talk": [
            fn(0, "open", "open", 0, "rest"),
            fn(0, "happy", "cute", 1, "rest"),
        ],
    }


def main():
    os.makedirs(BUILTIN_ROOT, exist_ok=True)
    os.makedirs(LEGACY_DEFAULT_DIR, exist_ok=True)
    os.makedirs(ICON_DIR, exist_ok=True)

    fps_map = {
        "idle": 4, "walk": 7, "coding": 8, "thinking": 5,
        "celebrate": 8, "error": 7, "sleep": 2, "talk": 6,
    }
    loop_map = {
        "idle": True, "walk": True, "coding": True, "thinking": True,
        "celebrate": False, "error": False, "sleep": True, "talk": True,
    }

    for spec in MASCOT_SPECS:
        pet_dir = os.path.join(BUILTIN_ROOT, spec["id"])
        os.makedirs(pet_dir, exist_ok=True)
        states = build_states(spec["fn"])
        manifest_states = {}
        for name, frames in states.items():
            png_data = stitch_frames(frames, scale=4)
            with open(os.path.join(pet_dir, f"{name}.png"), "wb") as f:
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
            "id": spec["id"],
            "name": spec["name"],
            "author": spec["author"],
            "defaultScale": 2.0,
            "personality": {
                "systemPrompt": spec["system_prompt"],
                "cannedResponses": spec["canned"],
            },
            "states": manifest_states,
        }
        with open(os.path.join(pet_dir, "manifest.json"), "w", encoding="utf-8") as f:
            json.dump(manifest, f, indent=2)

    # Mirror default pet to public/default-pet/ for backwards compatibility
    default_src = os.path.join(BUILTIN_ROOT, "vibe-cat-default")
    for fn in os.listdir(default_src):
        shutil.copy2(os.path.join(default_src, fn), os.path.join(LEGACY_DEFAULT_DIR, fn))

    # Generate app icons using Byte's hero idle frame
    hero_grid = make_cat_frame(0, "open", "cute", 0, "rest")

    def make_icon_png(size: int) -> bytes:
        scale = size // 16
        _, _, fg = render_grid(hero_grid, scale)
        buf = bytearray(size * size * 4)
        bg = (24, 24, 37, 255)
        border = (166, 227, 161, 255)
        radius = size * 0.22
        for y in range(size):
            for x in range(size):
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

    for name, data in [
        ("32x32.png", icon_32),
        ("128x128.png", icon_128),
        ("128x128@2x.png", icon_256),
        ("icon.png", icon_256),
        ("icon.ico", encode_ico([(32, icon_32), (128, icon_128), (256, icon_256)])),
    ]:
        with open(os.path.join(ICON_DIR, name), "wb") as f:
            f.write(data)

    print(f"Generated {len(MASCOT_SPECS)} built-in mascots in {BUILTIN_ROOT} + icons in {ICON_DIR}")


if __name__ == "__main__":
    main()
