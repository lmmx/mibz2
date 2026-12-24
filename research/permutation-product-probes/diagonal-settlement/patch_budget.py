"""Algebra checks and accounting from existing receipts only. No benchmark."""
import bz2
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
MASK = (1 << 32) - 1
POLY = 0x104C11DB7


def shift(value, length):
    """Multiply an internal CRC by x^(8 * length), including signed lengths."""
    for _ in range(8 * abs(length)):
        if length < 0:
            value = (value ^ (POLY if value & 1 else 0)) >> 1
        else:
            value = (value << 1) ^ (POLY if value >> 31 else 0)
    return value


def residue(data):
    value = 0
    for byte in data:
        value = shift(value ^ (byte << 24), 1)
    return value


def check(before, kept, after, left, right):
    """Only the verifier sees the kept bytes on the edited side."""
    raw = residue(before + kept + after)
    old_center = raw ^ shift(residue(before), len(kept) + len(after)) ^ residue(after)
    new_center = shift(old_center, len(right) - len(after))
    result = shift(residue(left), len(kept) + len(right)) ^ new_center ^ residue(right)
    final = left + kept + right
    assert residue(final) == result
    # One short block, or the empty CRC for a zero-width replacement word.
    assert len(final) < 1000
    expected = int.from_bytes(bz2.compress(final)[10:14], "big") if final else 0
    assert MASK ^ shift(MASK, len(final)) ^ result == expected
    return result


def identities():
    # The caller supplies checked edits. These are algebra cases, including
    # byte patterns on which the isolation check itself would refuse.
    for n in range(256):
        count = bytes([n])
        check(count, b"", b"", b"A" * n, b"")
        check(b"", b"shared", count, b"", b"B" * n)
        check(count, b"shared", b"\0", b"C" * n, b"")
        check(b"\0", b"span", count + b"\0", b"", b"D" * n)
    # Split a certified frame before zero to four of its literals have
    # been consumed. Append the corrected residue to a nonempty prefix.
    for n in (0, 1, 2, 251, 255):
        for consumed in range(5):
            prefix = b"x" + b"A" * consumed
            pending = b"A" * (4 - consumed)
            emitted = pending + b"A" * n
            correction = check(pending + bytes([n]), b"tail", b"", emitted, b"")
            state = shift(MASK, len(prefix)) ^ residue(prefix)
            actual = MASK ^ shift(state, len(emitted) + 4) ^ correction
            plain = b"x" + b"A" * (4 + n) + b"tail"
            assert actual == int.from_bytes(bz2.compress(plain)[10:14], "big")
    # Same code with two different incoming quartets and one plain entry.
    for previous in (b"A", b"B"):
        check(b"\x02", b"tail", b"", previous * 2, b"")
    check(b"", b"\x02tail", b"", b"", b"")


def budget():
    prices = json.loads((HERE.parents[1] / "cost-map/results/i9-prices.json").read_text())
    rows = (HERE / "terminal.txt").read_text().splitlines()
    labels = rows[0].split()
    data = [dict(zip(labels, map(int, row.split()), strict=True)) for row in rows[1:]]
    assert len(data) == prices["counts_x1"]["blocks_open"]
    assert all(r["success"] and not r["head"] for r in data)
    touched = sum(r["new"] for r in data)
    words = sum(r["words"] for r in data)
    fraction = touched / prices["counts_x1"]["out_bytes"]
    print(f"{words} touched rows, {touched} patched bytes, {100*fraction:.4f}%")
    for build in ("default", "jcc32"):
        run = prices["stage_counters_i9"][build]["10t_direct"]
        wall = run["wall_ms_x4"]["median"]
        stages = [role["stages_ms_med"] for role in run["roles"].values()]
        crc = sum(stage["crc"] for stage in stages)
        rle = sum(stage["rle1"] for stage in stages)
        bar = wall * 10 * 0.01
        print(f"{build} wall={wall:.3f} CRC={crc:.6f} RLE1={rle:.6f}")
        print(f"  free touched CRC={crc*fraction/bar:.4f}% with free RLE1={(crc*fraction+rle)/bar:.4f}%")
        print(f"  CRC fraction for 1% alone={100*bar/crc:.2f}% with free RLE1={100*(bar-rle)/crc:.2f}%")


if __name__ == "__main__":
    identities()
    budget()
