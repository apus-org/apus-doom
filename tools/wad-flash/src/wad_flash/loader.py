"""The nor-loader firmware's protocol on the VCOM port, as src/bin/nor-loader.rs describes it."""

import struct
import zlib
from collections.abc import Sequence
from types import TracebackType
from typing import Self

import serial
from serial.tools import list_ports

BAUD = 2_000_000
FT230X = (0x0403, 0x6015)
ATTEMPTS = 3
TIMEOUT = 2.0
CHECK_TIMEOUT = 10.0


class LoaderError(Exception):
    pass


def find_port() -> str:
    ports = [port.device for port in list_ports.comports() if (port.vid, port.pid) == FT230X]
    if len(ports) != 1:
        raise LoaderError(f"found {len(ports)} VCOM ports, pass --port")
    return ports[0]


class Loader:
    def __init__(self, port: str) -> None:
        self._serial = serial.Serial(port, BAUD, timeout=TIMEOUT)
        self.retries = 0

    def __enter__(self) -> Self:
        return self

    def __exit__(
        self, kind: type[BaseException] | None, error: BaseException | None, traceback: TracebackType | None
    ) -> None:
        self._serial.close()

    def _read(self, size: int, timeout: float = TIMEOUT) -> bytes:
        self._serial.timeout = timeout
        reply = self._serial.read(size)
        if len(reply) != size:
            raise LoaderError("no answer from nor-loader; is it running?")
        return reply

    def hello(self) -> None:
        self._serial.reset_input_buffer()
        self._serial.write(b"L")
        if self._read(1) != b"L":
            raise LoaderError("unexpected answer to hello")

    def differing(self, crcs: Sequence[int]) -> list[int]:
        """The sectors whose CRC-32 in the flash differs from `crcs`."""
        request = b"C" + struct.pack(f"<H{len(crcs)}I", len(crcs), *crcs)
        for _ in range(ATTEMPTS):
            self._serial.write(request)
            if self._read(1, CHECK_TIMEOUT) == b"C":
                bitmap = self._read((len(crcs) + 7) // 8)
                return [index for index in range(len(crcs)) if bitmap[index // 8] >> (index % 8) & 1]
            self.retries += 1
        raise LoaderError("sector check failed")

    def write(self, index: int, sector: bytes) -> None:
        request = b"W" + struct.pack("<HI", index, zlib.crc32(sector)) + sector
        for _ in range(ATTEMPTS):
            self._serial.write(request)
            match self._read(1):
                case b"+":
                    return
                case b"!":
                    self.retries += 1
                case reply:
                    raise LoaderError(f"sector {index} not written ({reply!r})")
        raise LoaderError(f"sector {index} arrived damaged {ATTEMPTS} times")

    def end(self) -> None:
        self._serial.write(b"E")
        self._read(1)
