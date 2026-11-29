"""The shareware demos must play to their end in the firmware's zone.

usage: uv run tests/demos/run.py [WAD]

Reads the zone size from the firmware's ZONE symbol and plays DEMO1, DEMO2 and DEMO3 on the host,
built for 32 bits, where the engine needs the same zone as on the board. Needs llvm-nm of the Arm
Toolchain for Embedded on PATH. The WAD defaults to target/femto.wad.
"""

import platform
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HOST = ROOT / "tests" / "regression" / "host"
DEMOS = ("demo1", "demo2", "demo3")


def zone_size() -> int:
    subprocess.run(["cargo", "build", "--release", "--locked"], cwd=ROOT, check=True)
    elf = ROOT / "target" / "thumbv6m-none-eabi" / "release" / "apus-doom"
    out = subprocess.run(["llvm-nm", "-S", str(elf)], capture_output=True, text=True, check=True).stdout
    for line in out.splitlines():
        fields = line.split()
        if len(fields) == 4 and fields[3] == "ZONE":
            return int(fields[1], 16)
    sys.exit("the firmware has no ZONE symbol")


def host_32_bit() -> Path:
    target = {"Windows": "i686-pc-windows-msvc", "Linux": "i686-unknown-linux-gnu"}.get(platform.system())
    if not target:
        sys.exit(f"no 32-bit host target for {platform.system()}")
    subprocess.run(["cargo", "build", "--release", "--locked", "--target", target], cwd=HOST, check=True)
    return HOST / "target" / target / "release" / "regression-host"


def main() -> None:
    wad = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT / "target" / "femto.wad"
    zone = zone_size()
    host = host_32_bit()
    print(f"zone {zone} B")
    failed = []
    for demo in DEMOS:
        played = subprocess.run([str(host), str(wad), demo, str(zone)], capture_output=True, text=True, check=False)
        if played.returncode == 0:
            print(f"{demo}: plays to its end")
        else:
            print(f"{demo}: stops: {played.stderr.strip()}")
            failed.append(demo)
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
