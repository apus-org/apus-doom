"""Regression run on the board: plays the demo and prints the hash of the drawing calls.

usage: uv run tests/regression/board/run.py

The board needs the WAD in its NOR flash.
"""

import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]


def main() -> None:
    sys.exit(
        subprocess.run(
            ["cargo", "test", "--release", "--locked", "--test", "regression"], cwd=ROOT, check=False
        ).returncode
    )


if __name__ == "__main__":
    main()
