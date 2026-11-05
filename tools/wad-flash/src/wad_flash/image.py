"""The image in the NOR flash: a 32-byte header at 0, then the graphics WAD and the map WAD, each at
a sector boundary. The header holds b"WADS", the version, and offset, length and CRC-32 of each
WAD, all u32 little-endian."""

import struct
import zlib

SECTOR = 4096
MAGIC = b"WADS"
VERSION = 1
HEADER = struct.Struct("<4s7I")


def _align(size: int) -> int:
    return (size + SECTOR - 1) // SECTOR * SECTOR


def _entry(offset: int, wad: bytes) -> tuple[int, int, int]:
    return offset, len(wad), zlib.crc32(wad)


def build(graphics: bytes, maps: bytes) -> bytes:
    graphics_at = SECTOR
    maps_at = _align(graphics_at + len(graphics))
    image = bytearray(b"\xff" * _align(maps_at + len(maps)))
    HEADER.pack_into(image, 0, MAGIC, VERSION, *_entry(graphics_at, graphics), *_entry(maps_at, maps))
    image[graphics_at : graphics_at + len(graphics)] = graphics
    image[maps_at : maps_at + len(maps)] = maps
    return bytes(image)


def sectors(image: bytes) -> list[bytes]:
    return [image[offset : offset + SECTOR] for offset in range(0, len(image), SECTOR)]
