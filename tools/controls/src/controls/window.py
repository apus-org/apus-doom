"""The window: which keys do what, the ones being sent highlighted."""

import pygame

from .devices import MAPPING

SIZE = (600, 420)
MARGIN = 16
LINE = 26
COLUMNS = (MARGIN, 240, 420)
BACKGROUND = (24, 24, 24)
TEXT = (200, 200, 200)
DIM = (120, 120, 120)
HELD = (255, 200, 60)


class Window:
    def __init__(self, port: str) -> None:
        pygame.display.set_caption("apus-doom")
        self._screen = pygame.display.set_mode(SIZE)
        self._font = pygame.font.Font(None, 24)
        self._port = port
        self._shown: tuple[int, str | None] | None = None

    def show(self, keys: int, gamepad: str | None) -> None:
        if self._shown == (keys, gamepad):
            return
        self._shown = (keys, gamepad)
        self._screen.fill(BACKGROUND)
        self._row(0, (f"sending to {self._port}", "", ""), DIM)
        self._row(1, (f"gamepad: {gamepad or 'none'}", "", ""), DIM)
        self._row(2.5, ("action", "keyboard", "gamepad"), DIM)
        for line, (bit, *texts) in enumerate(MAPPING, 3):
            self._row(line + 0.5, texts, HELD if keys & bit else TEXT)
        self._row(len(MAPPING) + 4, ("use and strafe together change the weapon", "", ""), DIM)
        pygame.display.flip()

    def _row(self, line: float, texts: tuple[str, ...] | list[str], color: tuple[int, int, int]) -> None:
        for x, text in zip(COLUMNS, texts, strict=True):
            self._screen.blit(self._font.render(text, True, color), (x, MARGIN + line * LINE))
