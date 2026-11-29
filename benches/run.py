"""Bench on the board: the time per tic of the shareware demos, or where the time goes.

usage: uv run benches/run.py [--play | --profile | --nor] [DEMO ...]

DEMO is 1, 2 or 3; all three if none is given. With --play, each demo plays in real time and the
bench gives the frames per second a player sees. With --profile, the profiler samples the program
counter while each demo plays and sums the samples by function and source file. With --nor, the
firmware counts the NOR flash reads by the call site of the WAD fetch, per tic. The board needs the WAD
in its NOR flash.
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
MODES = ("--play", "--profile", "--nor")


def executable(command: list[str], cwd: Path, name: str, env: dict[str, str] | None = None) -> Path:
    out = subprocess.run(
        [*command, "--message-format=json"], cwd=cwd, env=env, capture_output=True, text=True, check=True
    ).stdout
    for line in out.splitlines():
        message = json.loads(line)
        if message.get("reason") == "compiler-artifact" and message.get("target", {}).get("name") == name:
            return Path(message["executable"])
    sys.exit(f"cargo built no {name}")


def firmware(demo: str, features: list[str] | None = None, realtime: bool = False) -> Path:
    command = ["cargo", "bench", "--locked", "--bench", "demos", "--no-run", *(features or [])]
    env = {**os.environ, "BENCH_DEMO": demo}
    if realtime:
        env["BENCH_REALTIME"] = "1"
    else:
        env.pop("BENCH_REALTIME", None)
    return executable(command, ROOT, "demos", env)


def run(demo: str, features: list[str] | None = None, realtime: bool = False) -> str:
    elf = firmware(demo, features, realtime)
    print(f"DEMO{demo} ...", flush=True)
    out = subprocess.run(
        ["probe-rs", "run", "--chip", CHIP, str(elf)], capture_output=True, text=True, check=False
    ).stdout
    if not re.search(r"\] END\b", out):
        sys.exit(f"DEMO{demo} did not play to its end:\n{out[-2000:]}")
    return out


def times(out: str) -> list[float]:
    return [int(us) / 1000 for us in re.findall(r"\] STEP (\d+)\b", out)]


def bench(demos: list[str]) -> None:
    rows = []
    for demo in demos:
        ms = sorted(times(run(demo)))
        p99 = ms[min(len(ms) - 1, len(ms) * 99 // 100)]
        rows.append((f"DEMO{demo}", len(ms), statistics.fmean(ms), statistics.median(ms), p99, ms[-1]))
    print()
    print("| Demo | Tics | Mean ms | Median ms | p99 ms | Max ms |")
    print("|------|-----:|--------:|----------:|-------:|-------:|")
    for name, tics, mean, median, p99, longest in rows:
        print(f"| {name} | {tics} | {mean:.1f} | {median:.1f} | {p99:.1f} | {longest:.1f} |")


def play(demos: list[str]) -> None:
    rows = []
    for demo in demos:
        ms = sorted(times(run(demo, realtime=True)))
        seconds = sum(ms) / 1000
        p99 = ms[min(len(ms) - 1, len(ms) * 99 // 100)]
        rows.append((f"DEMO{demo}", len(ms), seconds, len(ms) / seconds, statistics.median(ms), p99))
    print()
    print("| Demo | Frames | Seconds | fps | Median frame ms | p99 frame ms |")
    print("|------|-------:|--------:|----:|----------------:|-------------:|")
    for name, frames, seconds, fps, median, p99 in rows:
        print(f"| {name} | {frames} | {seconds:.0f} | {fps:.1f} | {median:.1f} | {p99:.1f} |")


def nor(demos: list[str]) -> None:
    pattern = re.compile(r"\] NOR flash (\S+) calls (\d+) reads (\d+) bytes (\d+)")
    for demo in demos:
        out = run(demo, ["--features", "stats"])
        tics = len(times(out))
        sites = [(site, int(c), int(r), int(b)) for site, c, r, b in pattern.findall(out)]
        sites.sort(key=lambda s: -s[3])
        total = sum(s[3] for s in sites) or 1
        print(f"\n## DEMO{demo}, {tics} tics\n")
        print("| Call site | Calls/tic | Reads/tic | KB/tic | Bytes |")
        print("|-----------|----------:|----------:|-------:|------:|")
        for site, calls, reads, size in sites:
            print(
                f"| {site} | {calls / tics:.0f} | {reads / tics:.0f} | {size / tics / 1024:.1f} | {100 * size / total:.0f} % |"
            )
        reads = sum(s[2] for s in sites)
        print(f"| all | {sum(s[1] for s in sites) / tics:.0f} | {reads / tics:.0f} | {total / tics / 1024:.1f} | |")


def profile(demos: list[str]) -> None:
    profiler = executable(["cargo", "build", "--release", "--locked"], ROOT / "tools" / "profile", "profile")
    for demo in demos:
        elf = firmware(demo)
        print(f"\n## DEMO{demo}\n", flush=True)
        subprocess.run([str(profiler), "--chip", CHIP, str(elf)], cwd=ROOT, check=True)


def main() -> None:
    args = sys.argv[1:]
    demos = [arg for arg in args if arg not in MODES] or ["1", "2", "3"]
    if "--play" in args:
        play(demos)
    elif "--profile" in args:
        profile(demos)
    elif "--nor" in args:
        nor(demos)
    else:
        bench(demos)


if __name__ == "__main__":
    main()
