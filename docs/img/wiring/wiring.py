# /// script
# requires-python = ">=3.12"
# dependencies = ["wireviz==0.4.1"]
# ///
"""Draws wiring.svg from wiring.yml.

usage: uv run docs/img/wiring/wiring.py

Needs Graphviz's dot on PATH.
"""

from pathlib import Path

from wireviz import wireviz

HERE = Path(__file__).resolve().parent

wireviz.parse(HERE / "wiring.yml", output_formats=("svg",), output_dir=HERE, output_name="wiring")
