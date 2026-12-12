"""Reference readers and ternary-height selector for the strict ordered CRC."""

POLY = 0x04C11DB7
MASK = 0xFFFFFFFF


def crc_byte(state, value):
    state ^= value << 24
    for _ in range(8):
        state = ((state << 1) & MASK) ^ (POLY if state >> 31 else 0)
    return state


def crc(data):
    state = MASK
    for value in data:
        state = crc_byte(state, value)
    return state ^ MASK


def strict_crc_two_heights(xs, ys, hist):
    """Consume two one-way iterators. hist is the public nonempty (age,count) list."""
    positive = [(h, c) for h, c in hist if h > 0]
    assert len(positive) <= 2
    first = positive[0][0] if positive else 0
    live = sum(c for _, c in positive)
    xs, ys = iter(xs), iter(ys)
    # Earlier empty sweeps contain only ones, with known total length.
    for _ in range(max(0, first - 1) * live):
        bit = next(ys)
        assert bit == 1
    state = MASK
    for threshold, width in hist:
        for _ in range(width):
            active = next(xs)
            survives = next(ys) if active else 0
            flag = active if threshold == 0 else threshold == first and survives
            state = crc_byte(state, int(flag))
    if len(positive) == 2:
        last, remaining = positive[1]
        for _ in range((last - first - 1) * remaining):
            bit = next(ys)
            assert bit == 1
        for _ in range(remaining):
            bit = next(ys)
            assert bit == 0
    assert next(xs, None) is None and next(ys, None) is None
    return state ^ MASK


def selector(inner, s):
    """Input inner is a balanced primitive binary last column on the middle band."""
    m = len(inner) // 2
    assert inner.count(1) == m and 1 <= s <= m
    # Band M has height 1 on inner zeros, 2 on early ones, 3 on its last s ones.
    # The upper band gets height 2 at its first s-1 positions and at the last.
    low = bytes([2]) * m
    middle = bytearray()
    preceding_ones = 0
    for bit in inner:
        if bit:
            middle.append(2 if preceding_ones < m - s else 3)
            preceding_ones += 1
        else:
            middle.append(1)
    upper = bytes([2]) * (s-1) + bytes([3]) * (m-s) + bytes([2])
    heights = low + middle + upper
    sweeps = [bytes(h > age for h in heights if h >= age) for age in (1, 2, 3)]
    return bytes([1]) * (4*m), sweeps, heights
