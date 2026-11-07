from keyboard.frame import LEFT, SELECT, START, A, frame


def test_no_keys() -> None:
    assert frame(0) == bytes([0x80, 0x40, 0x20])


def test_bits_split_and_checked() -> None:
    keys = A | LEFT | START | SELECT
    low, high = keys & 0x1F, keys >> 5
    assert frame(keys) == bytes([0x80 | low, 0x40 | high, 0x20 | low ^ high])


def test_marks_tell_bytes_apart() -> None:
    for keys in range(1 << 10):
        assert [byte >> 5 for byte in frame(keys)] == [0b100, 0b010, 0b001]
