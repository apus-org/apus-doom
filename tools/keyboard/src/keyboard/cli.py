"""Sends the keys held in its window to apus-doom over the VCOM port.

Arrows move and turn, Alt+arrows or comma and period strafe, Ctrl fires, Space and Enter use,
Escape opens the menu, Tab the automap.
"""

import argparse
import sys
import time

import pygame
import serial
from serial.tools import list_ports

from .frame import DOWN, LEFT, RIGHT, SELECT, START, UP, A, B, L, R, frame

BAUD = 115_200
FT230X = (0x0403, 0x6015)
REPEAT = 0.03
"""Seconds between frames while the keys stay the same."""

KEYS = {
    pygame.K_UP: UP,
    pygame.K_DOWN: DOWN,
    pygame.K_LEFT: LEFT,
    pygame.K_RIGHT: RIGHT,
    pygame.K_COMMA: L,
    pygame.K_PERIOD: R,
    pygame.K_LCTRL: B,
    pygame.K_RCTRL: B,
    pygame.K_SPACE: A,
    pygame.K_RETURN: A,
    pygame.K_ESCAPE: START,
    pygame.K_TAB: SELECT,
}


def held() -> int:
    pressed = pygame.key.get_pressed()
    keys = 0
    for key, bit in KEYS.items():
        if pressed[key]:
            keys |= bit
    if pygame.key.get_mods() & pygame.KMOD_ALT:
        turns = keys & (LEFT | RIGHT)
        keys ^= turns
        keys |= (L if turns & LEFT else 0) | (R if turns & RIGHT else 0)
    return keys


def find_port() -> str:
    ports = [port.device for port in list_ports.comports() if (port.vid, port.pid) == FT230X]
    if len(ports) != 1:
        sys.exit(f"found {len(ports)} VCOM ports, pass --port")
    return ports[0]


def run(port: str) -> None:
    pygame.init()
    pygame.display.set_mode((320, 80))
    pygame.display.set_caption("apus-doom")
    clock = pygame.time.Clock()
    with serial.Serial(port, BAUD) as line:
        sent, last = -1, 0.0
        while not any(event.type == pygame.QUIT for event in pygame.event.get()):
            keys = held()
            now = time.monotonic()
            if keys != sent or now - last >= REPEAT:
                line.write(frame(keys))
                sent, last = keys, now
            clock.tick(100)
        line.write(frame(0))
    pygame.quit()


def main() -> None:
    parser = argparse.ArgumentParser(
        prog="keyboard", description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("--port", help="the VCOM serial port; found by its USB ID if left out")
    args = parser.parse_args()
    try:
        run(args.port or find_port())
    except serial.SerialException as error:
        sys.exit(str(error))
