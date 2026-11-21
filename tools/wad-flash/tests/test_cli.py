from pathlib import Path

import pytest

from wad_flash import cli, image


def test_image(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    graphics, maps, out = tmp_path / "GRAPHICS.WAD", tmp_path / "MAPS.WAD", tmp_path / "nor.img"
    graphics.write_bytes(b"graphics")
    maps.write_bytes(b"maps")
    monkeypatch.setattr("sys.argv", ["wad-flash", str(graphics), str(maps), "--image", str(out)])
    cli.main()
    assert out.read_bytes() == image.build(b"graphics", b"maps")


def test_port_or_image(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr("sys.argv", ["wad-flash", "g", "m", "--port", "COM1", "--image", str(tmp_path / "x")])
    with pytest.raises(SystemExit):
        cli.main()
