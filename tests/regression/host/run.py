"""Regression run on the host: plays the demo and prints the hash of the drawing calls.

usage: uv run tests/regression/host/run.py [WAD]

The WAD defaults to target/femto.wad.
"""

import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]


def main() -> None:
    wad = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT / "target" / "femto.wad"
    sys.exit(
        subprocess.run(["cargo", "run", "--release", "--locked", "--", str(wad)], cwd=HERE, check=False).returncode
    )


if __name__ == "__main__":
    main()
