import zlib

from wad_flash import image
from wad_flash.image import SECTOR


def test_layout() -> None:
    graphics = bytes(range(256)) * 20
    maps = b"maps" * 1000
    data = image.build(graphics, maps)

    magic, version, *wads = image.HEADER.unpack_from(data)
    assert (magic, version) == (image.MAGIC, image.VERSION)
    assert wads == [SECTOR, len(graphics), zlib.crc32(graphics), 3 * SECTOR, len(maps), zlib.crc32(maps)]
    assert data[SECTOR : SECTOR + len(graphics)] == graphics
    assert data[3 * SECTOR :] == maps + b"\xff" * (SECTOR - len(maps))


def test_sectors() -> None:
    data = image.build(b"g", b"m")
    assert [len(sector) for sector in image.sectors(data)] == [SECTOR] * 3
