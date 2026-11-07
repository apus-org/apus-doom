"""Plays apus-doom over the VCOM port with the keyboard or a gamepad; the window shows which keys do
what."""

import argparse
import sys
import time

import pygame
import serial
from serial.tools import list_ports

from . import devices
from .frame import frame
from .window import Window

BAUD = 115_200
FT230X = (0x0403, 0x6015)
REPEAT = 0.03
"""Seconds between frames while the keys stay the same."""


def find_port() -> str:
    ports = [port.device for port in list_ports.comports() if (port.vid, port.pid) == FT230X]
    if len(ports) != 1:
        sys.exit(f"found {len(ports)} VCOM ports, pass --port")
    return ports[0]


def run(port: str) -> None:
    pygame.init()
    window = Window(port)
    gamepad = devices.Gamepad()
    clock = pygame.time.Clock()
    with serial.Serial(port, BAUD) as line:
        sent, last = -1, 0.0
        while not any(event.type == pygame.QUIT for event in pygame.event.get()):
            keys = devices.keyboard() | gamepad.keys()
            now = time.monotonic()
            if keys != sent or now - last >= REPEAT:
                line.write(frame(keys))
                sent, last = keys, now
            window.show(keys, gamepad.name)
            clock.tick(100)
        line.write(frame(0))
    pygame.quit()


def main() -> None:
    parser = argparse.ArgumentParser(prog="controls", description=__doc__)
    parser.add_argument("--port", help="the VCOM serial port; found by its USB ID if left out")
    args = parser.parse_args()
    try:
        run(args.port or find_port())
    except serial.SerialException as error:
        sys.exit(str(error))
