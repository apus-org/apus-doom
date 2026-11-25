"""The image in the NOR flash: a header at 0, then the WAD at the next sector. The header holds
b"WADS", the version, and offset, length and CRC-32 of the WAD, all u32 little-endian."""

import struct
import zlib

SECTOR = 4096
MAGIC = b"WADS"
VERSION = 2
HEADER = struct.Struct("<4s4I")


def _align(size: int) -> int:
    return (size + SECTOR - 1) // SECTOR * SECTOR


def build(wad: bytes) -> bytes:
    image = bytearray(b"\xff" * _align(SECTOR + len(wad)))
    HEADER.pack_into(image, 0, MAGIC, VERSION, SECTOR, len(wad), zlib.crc32(wad))
    image[SECTOR : SECTOR + len(wad)] = wad
    return bytes(image)


def sectors(image: bytes) -> list[bytes]:
    return [image[offset : offset + SECTOR] for offset in range(0, len(image), SECTOR)]
