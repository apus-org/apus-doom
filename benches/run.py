"""Bench on the board: the time per tic of the shareware demos, or where the time goes.

usage: uv run benches/run.py [--profile] [DEMO ...]

DEMO is 1, 2 or 3; all three if none is given. With --profile, the profiler samples the program
counter while each demo plays and sums the samples by function and source file. The board needs
the WAD in its NOR flash.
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


def executable(command: list[str], cwd: Path, name: str, env: dict[str, str] | None = None) -> Path:
    out = subprocess.run(
        [*command, "--message-format=json"], cwd=cwd, env=env, capture_output=True, text=True, check=True
    ).stdout
    for line in out.splitlines():
        message = json.loads(line)
        if message.get("reason") == "compiler-artifact" and message.get("target", {}).get("name") == name:
            return Path(message["executable"])
    sys.exit(f"cargo built no {name}")


def firmware(demo: str) -> Path:
    command = ["cargo", "bench", "--locked", "--bench", "demos", "--no-run"]
    return executable(command, ROOT, "demos", {**os.environ, "BENCH_DEMO": demo})


def play(demo: str) -> list[float]:
    elf = firmware(demo)
    print(f"DEMO{demo} ...", flush=True)
    out = subprocess.run(
        ["probe-rs", "run", "--chip", CHIP, str(elf)], capture_output=True, text=True, check=False
    ).stdout
    if not re.search(r"\] END\b", out):
        sys.exit(f"DEMO{demo} did not play to its end:\n{out[-2000:]}")
    return [int(us) / 1000 for us in re.findall(r"\] TIC (\d+)\b", out)]


def bench(demos: list[str]) -> None:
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


def profile(demos: list[str]) -> None:
    profiler = executable(["cargo", "build", "--release", "--locked"], ROOT / "tools" / "profile", "profile")
    for demo in demos:
        elf = firmware(demo)
        print(f"\n## DEMO{demo}\n", flush=True)
        subprocess.run([str(profiler), "--chip", CHIP, str(elf)], cwd=ROOT, check=True)


def main() -> None:
    args = sys.argv[1:]
    with_profile = "--profile" in args
    demos = [arg for arg in args if arg != "--profile"] or ["1", "2", "3"]
    (profile if with_profile else bench)(demos)


if __name__ == "__main__":
    main()
