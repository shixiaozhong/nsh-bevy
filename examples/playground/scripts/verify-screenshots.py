#!/usr/bin/env python3
"""Cross-platform PNG screenshot verification matching verify-*.ps1."""

from __future__ import annotations

import functools
import pathlib
import struct
import sys
import zlib

NSH_DIR = pathlib.Path(__file__).resolve().parent.parent / ".nsh"


def _paeth(a: int, b: int, c: int) -> int:
    p = a + b - c
    pa = abs(p - a)
    pb = abs(p - b)
    pc = abs(p - c)
    if pa <= pb and pa <= pc:
        return a
    if pb <= pc:
        return b
    return c


@functools.lru_cache(maxsize=None)
def load_png(path: pathlib.Path) -> tuple[int, int, int, bytes]:
    """Decode an 8-bit non-interlaced RGB or RGBA PNG using stdlib only."""
    data = path.read_bytes()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"Not a PNG file: {path}")

    pos = 8
    width = height = bit_depth = color_type = interlace = 0
    idat = bytearray()
    while pos < len(data):
        length, ctype = struct.unpack(">I4s", data[pos : pos + 8])
        chunk = data[pos + 8 : pos + 8 + length]
        pos += 12 + length
        if ctype == b"IHDR":
            width, height, bit_depth, color_type, _, _, interlace = struct.unpack(
                ">IIBBBBB", chunk
            )
        elif ctype == b"IDAT":
            idat.extend(chunk)
        elif ctype == b"IEND":
            break

    if bit_depth != 8 or interlace != 0 or color_type not in (2, 6):
        raise ValueError(
            f"Unsupported PNG format in {path}: depth={bit_depth} color={color_type} interlace={interlace}"
        )

    bpp = 3 if color_type == 2 else 4
    stride = width * bpp
    raw = zlib.decompress(bytes(idat))
    out = bytearray(height * stride)

    for y in range(height):
        src_row = y * (stride + 1)
        ftype = raw[src_row]
        dst_row = y * stride
        prev_row = (y - 1) * stride
        if ftype == 0:
            out[dst_row : dst_row + stride] = raw[src_row + 1 : src_row + 1 + stride]
        elif ftype == 1:
            for i in range(stride):
                left = out[dst_row + i - bpp] if i >= bpp else 0
                out[dst_row + i] = (raw[src_row + 1 + i] + left) & 0xFF
        elif ftype == 2:
            for i in range(stride):
                up = out[prev_row + i] if y > 0 else 0
                out[dst_row + i] = (raw[src_row + 1 + i] + up) & 0xFF
        elif ftype == 3:
            for i in range(stride):
                left = out[dst_row + i - bpp] if i >= bpp else 0
                up = out[prev_row + i] if y > 0 else 0
                out[dst_row + i] = (raw[src_row + 1 + i] + ((left + up) >> 1)) & 0xFF
        elif ftype == 4:
            for i in range(stride):
                left = out[dst_row + i - bpp] if i >= bpp else 0
                up = out[prev_row + i] if y > 0 else 0
                up_left = out[prev_row + i - bpp] if (y > 0 and i >= bpp) else 0
                out[dst_row + i] = (
                    raw[src_row + 1 + i] + _paeth(left, up, up_left)
                ) & 0xFF
        else:
            raise ValueError(f"Unsupported PNG filter {ftype} in {path}")

    return width, height, bpp, bytes(out)


def pixel_diff(
    a_buf: bytes, b_buf: bytes, bpp: int, stride: int, x: int, y: int
) -> bool:
    idx = y * stride + x * bpp
    return any(abs(a_buf[idx + c] - b_buf[idx + c]) > 1 for c in range(bpp))


def assert_pane_change(before: str, after: str, left: bool, right: bool) -> None:
    aw, ah, abpp, abuf = load_png(NSH_DIR / f"dual-{before}.png")
    bw, bh, bbpp, bbuf = load_png(NSH_DIR / f"dual-{after}.png")
    if (aw, ah, abpp) != (bw, bh, bbpp):
        raise AssertionError(f"Mismatched sizes for dual-{before} and dual-{after}")
    count = [0, 0]
    step = max(1, int(aw / 300))
    stride = aw * abpp
    y = int(ah * 0.21)
    y_end = ah * 0.83
    while y < y_end:
        x = step
        while x < aw:
            if abs(x - aw / 2) >= step * 2 and pixel_diff(abuf, bbuf, abpp, stride, x, y):
                count[1 if x > aw / 2 else 0] += 1
            x += step
        y += step
    print(f"{before} -> {after}   left {count[0]}   right {count[1]}")
    for i, expected in enumerate((left, right)):
        if expected and count[i] < 50:
            raise AssertionError(f"Missing change in pane {i} after {before}")
        if not expected and count[i] > 5:
            raise AssertionError(f"Unexpected change in pane {i} after {before}")


def assert_region_change(
    before_path: pathlib.Path,
    after_path: pathlib.Path,
    label: str,
    step_div: int,
    y_start_ratio: float | None,
    y_end_ratio: float,
    x_end_ratio: float,
    stable: bool = False,
) -> None:
    aw, ah, abpp, abuf = load_png(before_path)
    bw, bh, bbpp, bbuf = load_png(after_path)
    if (aw, ah, abpp) != (bw, bh, bbpp):
        raise AssertionError(f"Screenshot sizes differ for {label}")
    step = max(1, int(aw / step_div))
    stride = aw * abpp
    y = step if y_start_ratio is None else int(ah * y_start_ratio)
    y_end = ah * y_end_ratio
    x_end = aw * x_end_ratio
    changes = 0
    while y < y_end:
        x = step
        while x < x_end:
            if pixel_diff(abuf, bbuf, abpp, stride, x, y):
                changes += 1
            x += step
        y += step
    print(f"{label}   {changes} changed samples")
    if stable and changes > 5:
        raise AssertionError(f"Expected a stable image for {label}")
    if not stable and changes < 25:
        raise AssertionError(f"No visible change for {label}")


def verify_compare() -> None:
    for before, after, left, right in [
        ("start", "focus", True, False),
        ("focus", "recovered", False, False),
        ("start", "reset", False, False),
        ("reset", "single", True, True),
        ("start", "dark", False, False),
        ("dark", "both", False, False),
    ]:
        assert_pane_change(before, after, left, right)


def verify_workshop() -> None:
    for before, after, stable in [
        ("weave", "hover", True),
        ("weave", "copper", False),
        ("copper", "plain", False),
        ("plain", "sky", False),
        ("sky", "blue", False),
        ("blue", "glow", False),
        ("glow", "hidden", False),
        ("hidden", "ring", False),
        ("ring", "keyboard", True),
    ]:
        assert_region_change(
            NSH_DIR / f"surface-{before}.png",
            NSH_DIR / f"surface-{after}.png",
            f"surface:{before} -> {after}",
            320,
            None,
            0.91,
            0.71,
            stable=stable,
        )


def verify_studio() -> None:
    for before, after, stable in [
        ("measure", "hidden", False),
        ("edit", "drag", False),
        ("assembly", "cut", False),
        ("cut", "offset", False),
        ("assembly", "explode", False),
        ("explode", "isolate", False),
        ("isolate", "xray", False),
        ("original", "aces", False),
        ("aces", "bloom", False),
        ("bloom", "fxaa", False),
        ("fxaa", "ssao", False),
        ("original", "restored", True),
        ("near", "outside", False),
        ("mid", "far", False),
        ("far", "limit", True),
        ("near", "back", True),
        ("start", "moved", False),
        ("start", "undo", True),
        ("moved", "redo", True),
        ("start", "imported", True),
        ("moved", "loaded", True),
    ]:
        assert_region_change(
            NSH_DIR / f"studio-{before}.png",
            NSH_DIR / f"studio-{after}.png",
            f"studio:{before} -> {after}",
            320,
            0.16,
            0.91,
            0.68,
            stable=stable,
        )


def verify_frames() -> None:
    checks: list[tuple[str, str, bool, float]] = [
        ("studio", "disassembled", False, 1.0),
        ("studio", "seek", False, 1.0),
        ("seek", "seek-still", True, 1.0),
        ("disassembled", "paused", True, 1.0),
        ("studio", "restarted", True, 1.0),
        ("restarted", "unshadowed", False, 1.0),
        ("unshadowed", "plain", False, 1.0),
        ("plain", "point", False, 1.0),
        ("point", "spot", False, 1.0),
        ("field-blue", "field-green", False, 1.0),
        ("field-green", "field-turn", False, 1.0),
        ("lab-result", "lab-empty", False, 1.0),
        ("runtime-raised", "runtime-lowered", False, 1.0),
        ("view-perspective", "view-ortho", False, 0.8),
        ("view-ortho", "view-drag", True, 0.8),
        ("view-drag", "view-side", False, 0.8),
        ("view-side", "view-focus", False, 0.8),
        ("resources-base", "resources-moved", False, 0.7),
        ("resources-base", "resources-restored", True, 0.7),
        ("resources-restored", "resources-applied", False, 0.7),
        ("ext-bands", "ext-fine", False, 1.0),
        ("ext-fine", "ext-turned", False, 1.0),
        ("ext-turned", "ext-side", False, 1.0),
        ("ext-side", "ext-off", False, 1.0),
        ("ext-side", "ext-standard", False, 1.0),
        ("ext-side", "ext-restored", True, 1.0),
        ("ext-restored", "ext-effect", False, 1.0),
        ("ext-effect", "ext-rebuilt", True, 1.0),
        ("ext-restored", "ext-clear", True, 1.0),
        ("sim-ready", "sim-rest", False, 1.0),
        ("sim-rest", "sim-sparks", False, 1.0),
        ("sim-sparks", "sim-moving", False, 1.0),
        ("sim-rest", "sim-off", True, 1.0),
        ("sim-ready", "sim-reset", True, 1.0),
        ("sim-reset", "sim-focus", False, 1.0),
        ("sim-reset", "sim-wide", True, 1.0),
    ]
    for before, after, stable, height in checks:
        assert_region_change(
            NSH_DIR / f"{before}.png",
            NSH_DIR / f"{after}.png",
            f"frames:{before} -> {after}",
            260,
            None,
            height,
            0.71,
            stable=stable,
        )


def main() -> int:
    suites = {
        "compare": verify_compare,
        "workshop": verify_workshop,
        "studio": verify_studio,
        "frames": verify_frames,
    }
    selected = sys.argv[1:] or list(suites.keys())
    for name in selected:
        if name not in suites:
            print(f"Unknown suite '{name}'. Choose from: {', '.join(suites)}", file=sys.stderr)
            return 1
        suites[name]()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
