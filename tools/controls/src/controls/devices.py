"""The keyboard and a gamepad, read as femto-doom's keys."""

import pygame
from pygame._sdl2 import controller

from .frame import DOWN, LEFT, RIGHT, SELECT, START, UP, A, B, L, R

KEYBOARD = {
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

BUTTONS = {
    pygame.CONTROLLER_BUTTON_DPAD_UP: UP,
    pygame.CONTROLLER_BUTTON_DPAD_DOWN: DOWN,
    pygame.CONTROLLER_BUTTON_DPAD_LEFT: LEFT,
    pygame.CONTROLLER_BUTTON_DPAD_RIGHT: RIGHT,
    pygame.CONTROLLER_BUTTON_LEFTSHOULDER: L,
    pygame.CONTROLLER_BUTTON_RIGHTSHOULDER: R,
    pygame.CONTROLLER_BUTTON_A: A,
    pygame.CONTROLLER_BUTTON_B: B,
    pygame.CONTROLLER_BUTTON_START: START,
    pygame.CONTROLLER_BUTTON_BACK: SELECT,
}

PRESSED = 16_384
"""Travel of the left stick or the right trigger, of 32 767, from which it counts as pressed."""

MAPPING = [
    (UP, "forward", "Up", "D-pad, left stick"),
    (DOWN, "back", "Down", "D-pad, left stick"),
    (LEFT, "turn left", "Left", "D-pad, left stick"),
    (RIGHT, "turn right", "Right", "D-pad, left stick"),
    (L, "strafe left", "Alt+Left, comma", "LB"),
    (R, "strafe right", "Alt+Right, period", "RB"),
    (B, "fire", "Ctrl", "RT, B"),
    (A, "use, select", "Space, Enter", "A"),
    (START, "menu", "Escape", "Start"),
    (SELECT, "automap", "Tab", "Back"),
]
"""Each key's action and its keys on the keyboard and the gamepad."""


def keyboard() -> int:
    pressed = pygame.key.get_pressed()
    keys = 0
    for key, bit in KEYBOARD.items():
        if pressed[key]:
            keys |= bit
    if pygame.key.get_mods() & pygame.KMOD_ALT:
        turns = keys & (LEFT | RIGHT)
        keys ^= turns
        keys |= (L if turns & LEFT else 0) | (R if turns & RIGHT else 0)
    return keys


class Gamepad:
    """The first gamepad attached, opened when it appears."""

    def __init__(self) -> None:
        controller.init()
        self._pad: controller.Controller | None = None

    @property
    def name(self) -> str | None:
        return self._pad.name if self._pad else None

    def keys(self) -> int:
        if self._pad is None or not self._pad.attached():
            self._pad = next(
                (controller.Controller(i) for i in range(controller.get_count()) if controller.is_controller(i)),
                None,
            )
        if self._pad is None:
            return 0
        keys = 0
        for button, bit in BUTTONS.items():
            if self._pad.get_button(button):
                keys |= bit
        x = self._pad.get_axis(pygame.CONTROLLER_AXIS_LEFTX)
        y = self._pad.get_axis(pygame.CONTROLLER_AXIS_LEFTY)
        keys |= (UP if y < -PRESSED else 0) | (DOWN if y > PRESSED else 0)
        keys |= (LEFT if x < -PRESSED else 0) | (RIGHT if x > PRESSED else 0)
        if self._pad.get_axis(pygame.CONTROLLER_AXIS_TRIGGERRIGHT) > PRESSED:
            keys |= B
        return keys
