import zlib

from wad_flash import image
from wad_flash.image import SECTOR


def test_layout() -> None:
    wad = bytes(range(256)) * 20
    data = image.build(wad)

    assert image.HEADER.unpack_from(data) == (image.MAGIC, image.VERSION, SECTOR, len(wad), zlib.crc32(wad))
    assert data[SECTOR:] == wad + b"\xff" * (2 * SECTOR - len(wad))


def test_sectors() -> None:
    data = image.build(b"w")
    assert [len(sector) for sector in image.sectors(data)] == [SECTOR] * 2
