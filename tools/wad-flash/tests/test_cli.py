from pathlib import Path

import pytest

from wad_flash import cli, image


def test_image(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    wad, out = tmp_path / "femto.wad", tmp_path / "nor.img"
    wad.write_bytes(b"wad")
    monkeypatch.setattr("sys.argv", ["wad-flash", str(wad), "--image", str(out)])
    cli.main()
    assert out.read_bytes() == image.build(b"wad")


def test_port_or_image(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr("sys.argv", ["wad-flash", "w", "--port", "COM1", "--image", str(tmp_path / "x")])
    with pytest.raises(SystemExit):
        cli.main()
