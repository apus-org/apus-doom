"""Regression run in Renode: plays the demo and prints the hash of the drawing calls.

usage: uv run tests/regression/renode/run.py [WAD]

Needs renode-test on PATH and apus-renode cloned next to apus-doom. The WAD defaults to
target/femto.wad.
"""

import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]


def firmware() -> Path:
    out = subprocess.run(
        ["cargo", "test", "--release", "--locked", "--test", "regression", "--no-run", "--message-format=json"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    for line in out.splitlines():
        message = json.loads(line)
        target = message.get("target", {})
        if (
            message.get("reason") == "compiler-artifact"
            and target.get("name") == "regression"
            and message["profile"]["test"]
        ):
            return Path(message["executable"])
    sys.exit("cargo built no regression firmware")


def without_this_python() -> dict[str, str]:
    """The environment with PATH as it was before uv put its Python first."""
    prefix = Path(sys.prefix).resolve()
    folders = [f for f in os.environ["PATH"].split(os.pathsep) if f and not Path(f).resolve().is_relative_to(prefix)]
    return {**os.environ, "PATH": os.pathsep.join(folders)}


def main() -> None:
    wad = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT / "target" / "femto.wad"
    env = without_this_python()
    renode_test = shutil.which("renode-test", path=env["PATH"])
    if not renode_test:
        sys.exit("renode-test is not on PATH")
    image = ROOT / "target" / "nor.img"
    tool = ROOT / "tools" / "wad-flash"
    subprocess.run(["uv", "run", "--project", str(tool), "wad-flash", str(wad), "--image", str(image)], check=True)
    results = ROOT / "target" / "renode"
    results.mkdir(parents=True, exist_ok=True)
    hash_file = results / "hash.txt"
    hash_file.unlink(missing_ok=True)
    command = [
        renode_test,
        str(HERE / "regression.robot"),
        "--results-dir", results.as_posix(),
        "--variable", f"FIRMWARE:{firmware().as_posix()}",
        "--variable", f"IMAGE:{image.as_posix()}",
        "--variable", f"HASH_FILE:{hash_file.as_posix()}",
    ]  # fmt: skip
    code = subprocess.run(command, cwd=results, env=env, check=False).returncode
    if code:
        sys.exit(code)
    print(f"HASH {hash_file.read_text().strip()}")


if __name__ == "__main__":
    main()
