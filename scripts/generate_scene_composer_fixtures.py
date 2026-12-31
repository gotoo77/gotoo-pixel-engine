#!/usr/bin/env python3
"""Generates the tiny GSC P00 demo sprite atlases (pure stdlib, deterministic)."""
from __future__ import annotations

from pathlib import Path
import struct
import zlib

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "examples" / "scene_composer" / "assets"


def png(width: int, height: int, pixels: list[list[tuple[int, int, int, int]]]) -> bytes:
    raw = bytearray()
    for row in pixels:
        raw.append(0)
        for r, g, b, a in row:
            raw.extend((r, g, b, a))

    def chunk(kind: bytes, data: bytes) -> bytes:
        return (
            struct.pack(">I", len(data))
            + kind
            + data
            + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)
        )

    header = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )


def blank(size: int = 16) -> list[list[tuple[int, int, int, int]]]:
    return [[(0, 0, 0, 0) for _ in range(size)] for _ in range(size)]


def put(
    tile: list[list[tuple[int, int, int, int]]],
    x: int,
    y: int,
    color: tuple[int, int, int, int],
) -> None:
    if 0 <= x < len(tile[0]) and 0 <= y < len(tile):
        tile[y][x] = color


def rect(
    tile: list[list[tuple[int, int, int, int]]],
    x: int,
    y: int,
    w: int,
    h: int,
    color: tuple[int, int, int, int],
) -> None:
    for yy in range(y, y + h):
        for xx in range(x, x + w):
            put(tile, xx, yy, color)


def goods_icons() -> list[list[tuple[int, int, int, int]]]:
    tiles = []
    # 0: cargo crate
    crate = blank()
    rect(crate, 3, 4, 10, 9, (150, 96, 54, 255))
    rect(crate, 4, 5, 8, 7, (196, 134, 78, 255))
    rect(crate, 3, 8, 10, 1, (112, 68, 38, 255))
    rect(crate, 7, 4, 2, 9, (112, 68, 38, 255))
    rect(crate, 4, 5, 3, 2, (232, 184, 120, 255))
    tiles.append(crate)

    # 1: glass lens
    lens = blank()
    for y in range(16):
        for x in range(16):
            d = (x - 8) ** 2 + (y - 8) ** 2
            if 18 <= d <= 34:
                put(lens, x, y, (124, 224, 238, 255))
            elif d < 18:
                put(lens, x, y, (42, 118, 146, 160))
    rect(lens, 5, 4, 3, 2, (230, 252, 255, 255))
    tiles.append(lens)

    # 2: copper coil
    coil = blank()
    for y in range(16):
        for x in range(16):
            d = (x - 8) ** 2 + (y - 8) ** 2
            if d in {4, 5, 6} or 17 <= d <= 21 or 32 <= d <= 36:
                put(coil, x, y, (236, 148, 60, 255))
    rect(coil, 7, 8, 2, 2, (255, 220, 140, 255))
    tiles.append(coil)

    # 3: amber star
    star = blank()
    for y in range(16):
        for x in range(16):
            dx, dy = abs(x - 8), abs(y - 8)
            if dx + dy == 6 or (dx == 0 and dy <= 4) or (dy == 0 and dx <= 4):
                put(star, x, y, (250, 204, 92, 255))
            elif dx + dy == 5:
                put(star, x, y, (180, 126, 46, 255))
    tiles.append(star)
    return tiles


def island_sprites() -> list[list[tuple[int, int, int, int]]]:
    tiles = []
    # 0: tree
    tree = blank()
    rect(tree, 7, 9, 2, 5, (106, 64, 36, 255))
    rect(tree, 5, 3, 6, 6, (42, 132, 68, 255))
    rect(tree, 4, 5, 8, 3, (56, 164, 84, 255))
    rect(tree, 6, 2, 4, 2, (88, 198, 108, 255))
    tiles.append(tree)

    # 1: palm
    palm = blank()
    rect(palm, 7, 8, 2, 6, (120, 78, 42, 255))
    rect(palm, 4, 3, 8, 2, (34, 150, 92, 255))
    rect(palm, 5, 5, 6, 2, (52, 176, 110, 255))
    rect(palm, 2, 5, 3, 1, (34, 150, 92, 255))
    rect(palm, 11, 5, 3, 1, (34, 150, 92, 255))
    tiles.append(palm)

    # 2: rock
    rock = blank()
    rect(rock, 4, 8, 8, 5, (116, 120, 128, 255))
    rect(rock, 5, 6, 6, 3, (148, 152, 160, 255))
    rect(rock, 6, 5, 3, 2, (188, 192, 198, 255))
    rect(rock, 4, 11, 8, 2, (74, 78, 86, 255))
    tiles.append(rock)

    # 3: flower
    flower = blank()
    rect(flower, 7, 7, 2, 6, (40, 142, 74, 255))
    rect(flower, 6, 4, 4, 4, (244, 122, 160, 255))
    rect(flower, 7, 5, 2, 2, (255, 226, 120, 255))
    rect(flower, 5, 9, 2, 2, (66, 176, 94, 255))
    rect(flower, 9, 10, 2, 2, (66, 176, 94, 255))
    tiles.append(flower)
    return tiles


def atlas(tiles: list[list[list[tuple[int, int, int, int]]]]) -> bytes:
    height = 16
    width = 16 * len(tiles)
    pixels = [[(0, 0, 0, 0) for _ in range(width)] for _ in range(height)]
    for index, tile in enumerate(tiles):
        for y in range(height):
            for x in range(16):
                pixels[y][index * 16 + x] = tile[y][x]
    return png(width, height, pixels)


def main() -> None:
    ASSETS.mkdir(parents=True, exist_ok=True)
    (ASSETS / "goods_icons.png").write_bytes(atlas(goods_icons()))
    (ASSETS / "island_sprites.png").write_bytes(atlas(island_sprites()))
    print(f"wrote fixtures to {ASSETS}")


if __name__ == "__main__":
    main()
