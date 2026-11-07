"""The firmware's key frames: femto-doom's key bits split into 0b100 + bits 0-4, 0b010 + bits 5-9
and 0b001 + both XORed."""

A = 1 << 0
B = 1 << 1
L = 1 << 2
R = 1 << 3
UP = 1 << 4
DOWN = 1 << 5
LEFT = 1 << 6
RIGHT = 1 << 7
START = 1 << 8
SELECT = 1 << 9


def frame(keys: int) -> bytes:
    low, high = keys & 0x1F, keys >> 5 & 0x1F
    return bytes([0x80 | low, 0x40 | high, 0x20 | (low ^ high)])
