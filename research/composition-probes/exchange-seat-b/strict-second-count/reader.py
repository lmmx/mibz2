"""Read the two binary streams once. hist is public sorted (height, multiplicity)."""


class Packed:
    def __init__(self, bits):
        self.data = bytearray((bits + 7) // 8)

    def get(self, offset, width):
        start, shift = divmod(offset, 8)
        end = (offset + width + 7) // 8
        value = int.from_bytes(self.data[start:end], 'little') >> shift
        return value & ((1 << width) - 1)

    def put(self, offset, width, value):
        start, shift = divmod(offset, 8)
        end = (offset + width + 7) // 8
        mask = ((1 << width) - 1) << shift
        old = int.from_bytes(self.data[start:end], 'little')
        new = (old & ~mask) | (value << shift)
        self.data[start:end] = new.to_bytes(end - start, 'little')


def strict_count(xs, ys, hist):
    """Return the strict count and bit capacity of the packed live occupancies."""
    capacity = sum(c.bit_length() for _, c in hist)
    counts = Packed(capacity)
    xs = iter(xs)
    live = offset = 0
    for _, c in hist:
        hits = sum(next(xs) for _ in range(c))
        counts.put(offset, c.bit_length(), hits)
        offset += c.bit_length()
        live += hits
    assert next(xs, None) is None
    # At age h, visit every token that was alive at the start of the
    # sweep, once, in original-position order. A one survives to h+1.
    # The histogram tells us which sweeps contain no deletions at all.
    ys = iter(ys)
    previous = 0
    result = 0
    for age, multiplicity in hist:
        if not age:
            continue
        for _ in range((age - previous - 1) * live):
            bit = next(ys)
            assert bit == 1
        offset = removed = 0
        for band_height, c in hist:
            width = c.bit_length()
            size = counts.get(offset, width)
            survivors = sum(next(ys) for _ in range(size))
            zeros = size - survivors
            if band_height < age:
                result += zeros
            counts.put(offset, width, survivors)
            offset += width
            removed += zeros
        assert removed == multiplicity
        live -= removed
        previous = age
    assert live == 0 and next(ys, None) is None
    return result, capacity
