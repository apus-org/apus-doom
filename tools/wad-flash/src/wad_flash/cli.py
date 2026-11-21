"""Writes femto-doom's two WADs into the NOR flash through the nor-loader firmware, skipping sectors
that already hold the right bytes.

usage: wad-flash <GRAPHICS.WAD> <MAPS.WAD> [--port PORT | --image FILE]
"""

import argparse
import sys
import time
import zlib
from pathlib import Path

from . import image
from .loader import Loader, LoaderError, find_port


def load(graphics: bytes, maps: bytes, port: str) -> None:
    data = image.build(graphics, maps)
    sectors = image.sectors(data)
    start = time.monotonic()
    with Loader(port) as loader:
        loader.hello()
        todo = loader.differing([zlib.crc32(sector) for sector in sectors])
        print(f"{len(data)} bytes, {len(sectors)} sectors, {len(todo)} to write")
        for done, index in enumerate(todo, 1):
            loader.write(index, sectors[index])
            print(f"\r{done}/{len(todo)}", end="", flush=True)
        loader.end()
    print(f"\rdone in {time.monotonic() - start:.1f} s, {loader.retries} retries")


def main() -> None:
    parser = argparse.ArgumentParser(prog="wad-flash", description=__doc__.splitlines()[0])
    parser.add_argument("graphics", type=Path, help="GRAPHICS.WAD")
    parser.add_argument("maps", type=Path, help="MAPS.WAD")
    target = parser.add_mutually_exclusive_group()
    target.add_argument("--port", help="the VCOM serial port; found by its USB ID if left out")
    target.add_argument("--image", type=Path, help="write the flash image to this file instead")
    args = parser.parse_args()
    if args.image:
        args.image.write_bytes(image.build(args.graphics.read_bytes(), args.maps.read_bytes()))
        return
    try:
        load(args.graphics.read_bytes(), args.maps.read_bytes(), args.port or find_port())
    except LoaderError as error:
        sys.exit(str(error))
