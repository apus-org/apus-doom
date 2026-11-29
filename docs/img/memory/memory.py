"""Sets the bars and labels of memory.drawio from the firmware and the WAD.

usage: python docs/img/memory/memory.py [WAD]

Run from the repository after `cargo build --release`, with llvm-nm and llvm-size of the Arm
Toolchain for Embedded on PATH; the WAD defaults to target/femto.wad. Then export memory.svg with
draw.io.
"""

import re
import struct
import subprocess
import sys
from pathlib import Path

FLASH = 128 * 1024
RAM = 16 * 1024
NOR_FLASH = 16 * 1024 * 1024
IMAGE_HEADER = 4096
HEIGHT = 420.0

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
RELEASE = ROOT / "target" / "thumbv6m-none-eabi" / "release"


def run(*command: str) -> list[list[str]]:
    out = subprocess.run(command, capture_output=True, text=True, check=True).stdout
    return [line.split() for line in out.splitlines()]


def engine_library() -> Path:
    libraries = sorted(RELEASE.glob("build/apus-doom*/**/libfemtodoom.a"), key=lambda p: p.stat().st_mtime)
    if not libraries:
        sys.exit("no libfemtodoom.a: cargo build --release first")
    return libraries[-1]


def firmware(elf: Path) -> dict[str, int]:
    engine = {p[2] for p in run("llvm-nm", "--defined-only", str(engine_library())) if len(p) == 3}
    sizes = {"code": 0, "tables": 0, "statics": 0, "zone": 0}
    for _address, size, kind, name in (p for p in run("llvm-nm", "-S", "-t", "d", str(elf)) if len(p) == 4):
        if name == "ZONE":
            sizes["zone"] = int(size)
        elif name in engine:
            key = {"t": "code", "r": "tables", "b": "statics", "d": "statics"}.get(kind.lower())
            if key:
                sizes[key] += int(size)
    sections = {p[0]: int(p[1]) for p in run("llvm-size", "-A", str(elf)) if len(p) == 3 and p[1].isdigit()}
    sizes["flash"] = sum(sections.get(s, 0) for s in (".vector_table", ".text", ".rodata", ".data"))
    sizes["ram"] = sum(sections.get(s, 0) for s in (".data", ".bss", ".uninit"))
    return sizes


def wad(path: Path) -> tuple[int, int]:
    data = path.read_bytes()
    count, directory = struct.unpack_from("<4xII", data)
    lumps = (struct.unpack_from("<II8s", data, directory + 16 * i) for i in range(count))
    maps = next(position for position, _size, name in lumps if name.rstrip(b"\0") == b"FEMTOWAD")
    return IMAGE_HEADER + maps, len(data) - maps


def kb(n: int) -> str:
    v = n / 1024
    return f"~{v:.0f} KB" if v >= 8 or abs(v - round(v)) < 0.05 else f"~{v:.1f} KB"


def mb(n: int) -> str:
    v = n / 1024 / 1024
    return f"~{v:.0f} MB" if v >= 8 else f"~{v:.1f} MB"


def set_geometry(drawing: str, cell: str, **values: float) -> str:
    m = re.search(rf'(<mxCell id="{cell}" .*?<mxGeometry )([^/]*)(/>)', drawing, re.DOTALL)
    if not m:
        sys.exit(f"memory.drawio has no cell {cell}")
    geometry = m.group(2)
    for key, value in values.items():
        geometry = re.sub(rf'{key}="[^"]*"', f'{key}="{value:.1f}"', geometry)
    return drawing[: m.start(2)] + geometry + drawing[m.end(2) :]


def set_value(drawing: str, cell: str, value: str) -> str:
    return re.sub(rf'(<mxCell id="{cell}" value=")[^"]*"', lambda m: m.group(1) + value + '"', drawing)


def main() -> None:
    f = firmware(RELEASE / "apus-doom")
    graphics, maps = wad(Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "target" / "femto.wad")
    columns = [
        (FLASH, [
            ("c3", "c4", f["code"], "femto-doom code", kb),
            ("c5", "c6", f["tables"], "femto-doom tables", kb),
            ("c7", "c8", f["flash"] - f["code"] - f["tables"], "apus-doom, apus-rs, libraries", kb),
            ("c9", "c10", FLASH - f["flash"], "free", kb),
        ]),
        (RAM, [
            ("c12", "c13", f["zone"], "zone: the level", kb),
            ("c14", "c15", f["statics"], "femto-doom statics", kb),
            ("c16", "c17", f["ram"] - f["zone"] - f["statics"], "apus-doom statics, log", kb),
            ("c18", "c19", RAM - f["ram"], "stack", kb),
        ]),
        (NOR_FLASH, [
            ("c21", "c22", graphics, "graphics, sound, demos", mb),
            ("c23", "c24", maps, "maps", mb),
            ("c25", "c26", NOR_FLASH - graphics - maps, "free", mb),
        ]),
    ]  # fmt: skip
    path = HERE / "memory.drawio"
    drawing = path.read_text(encoding="utf-8")
    for total, parts in columns:
        y = 0.0
        for i, (bar, label, size, name, unit) in enumerate(parts):
            height = HEIGHT * size / total if i < len(parts) - 1 else HEIGHT - y
            drawing = set_geometry(drawing, bar, y=y, height=height)
            drawing = set_geometry(drawing, label, y=y + height / 2 - 14)
            drawing = set_value(drawing, label, f"{name} &lt;b&gt;{unit(size)}&lt;/b&gt;")
            print(f"{name}: {size} B, {unit(size)}")
            y += height
    path.write_text(drawing, encoding="utf-8", newline="")


if __name__ == "__main__":
    main()
