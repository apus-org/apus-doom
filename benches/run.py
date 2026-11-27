"""Bench on the board: the time per tic of the shareware demos.

usage: uv run benches/run.py [DEMO ...]

DEMO is 1, 2 or 3; all three if none is given. The board needs the WAD in its NOR flash.
"""

import json
import os
import re
import statistics
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CHIP = "STM32F072VBTx"


def firmware(demo: str) -> Path:
    out = subprocess.run(
        ["cargo", "bench", "--locked", "--bench", "demos", "--no-run", "--message-format=json"],
        cwd=ROOT,
        env={**os.environ, "BENCH_DEMO": demo},
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    for line in out.splitlines():
        message = json.loads(line)
        if message.get("reason") == "compiler-artifact" and message.get("target", {}).get("name") == "demos":
            return Path(message["executable"])
    sys.exit("cargo built no bench firmware")


def play(demo: str) -> list[float]:
    elf = firmware(demo)
    print(f"DEMO{demo} ...", flush=True)
    out = subprocess.run(
        ["probe-rs", "run", "--chip", CHIP, str(elf)], capture_output=True, text=True, check=False
    ).stdout
    if not re.search(r"\] END\b", out):
        sys.exit(f"DEMO{demo} did not play to its end:\n{out[-2000:]}")
    return [int(us) / 1000 for us in re.findall(r"\] TIC (\d+)\b", out)]


def main() -> None:
    demos = sys.argv[1:] or ["1", "2", "3"]
    rows = []
    for demo in demos:
        ms = sorted(play(demo))
        p99 = ms[min(len(ms) - 1, len(ms) * 99 // 100)]
        rows.append((f"DEMO{demo}", len(ms), statistics.fmean(ms), statistics.median(ms), p99, ms[-1]))
    print()
    print("| Demo | Tics | Mean ms | Median ms | p99 ms | Max ms |")
    print("|------|-----:|--------:|----------:|-------:|-------:|")
    for name, tics, mean, median, p99, longest in rows:
        print(f"| {name} | {tics} | {mean:.1f} | {median:.1f} | {p99:.1f} | {longest:.1f} |")


if __name__ == "__main__":
    main()
