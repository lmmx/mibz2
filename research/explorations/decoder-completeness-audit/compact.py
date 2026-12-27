"""Short CRC-valid false positives inside an outer Huffman payload."""

from pathlib import Path
import re
import subprocess
import sys

from cases import bits, block, crc, first_stream, lib, rust, stream, walk
from model import bwt, unrle
from routes import inspect


def lower_bound():
    """For cases.block, with a whole 176-bit item inside non-EOB codewords."""
    magic = bits(0x314159265359, 48)
    for w in range(2, 10):
        # Keep complete codewords only, whichever phase the magic starts at.
        forced = min(
            max(int(magic[i : i + w], 2) for i in range(phase, 49 - w, w)) for phase in range(w)
        )
        # With u letters the non-EOB symbols are 0..u, EOB is u+1.
        if w == 2:
            assert forced == 3  # EOB or unassigned
            continue
        u = max(forced, 2 ** (w - 1) - 1)
        symbols = (176 + w - 1) // w + 1
        selectors = (symbols + 49) // 50
        # Header through nSelectors, at least one unary bit per selector,
        # two flat tables, symbol bits, footer. Ignore extra bitmap groups.
        total = 187 + selectors + 2 * (5 + u + 2) + w * symbols + 80
        assert total > 59 * 8, (w, u, total)


def build(value, prefix, suffix, origin, width, alphabet_size):
    """Interpret the literal inner block as outer codes and invert MTF."""
    ch = bytes([value])
    inner = block(ch, 0, ch)[0]
    tape = prefix + inner + suffix
    assert len(inner) == 176 and len(tape) % width == 0
    table = list(range(alphabet_size))
    column = bytearray()
    weight = 1
    for start in range(0, len(tape), width):
        sym = int(tape[start : start + width], 2)
        assert sym <= alphabet_size
        if sym < 2:
            column.extend([table[0]] * ((1 + sym) * weight))
            weight *= 2
        else:
            weight = 1
            table.insert(0, table.pop(sym - 1))
            column.append(table[0])
    col = bytes(column)
    raw = walk(col, origin)
    plain = unrle(raw)
    outer = block(col, origin, plain, alphabet=list(range(alphabet_size)))
    data = stream(outer)
    eob = 32 + len(outer[0])
    at = eob - width - len(tape) + len(prefix)
    bitstring = bits(int.from_bytes(data, "big"), len(data) * 8)
    assert bitstring[at : at + 176] == inner
    return data, col, raw, plain, at, eob


def check(routes, probe, use_lean=False):
    """Check the two ranges and the actual chain separately."""
    lower_bound()
    inputs = []
    for value, prefix, suffix, o, w, u in [
        (26, "00", "00", 0, 3, 6),
        (27, "100", "0", 5, 3, 6),
        (65, "", "", 0, 4, 13),
    ]:
        data, col, raw, plain, at, end = build(value, prefix, suffix, o, w, u)
        assert len(data) == (61 if value == 65 else 60)
        if value == 26:
            assert plain == bytes(455) and bwt(raw) != col
        else:
            rotations = sorted(raw[i:] + raw[:i] for i in range(len(raw)))
            assert bwt(raw) == col and rotations.index(raw) == o
            assert len(set(rotations)) == len(col)
        if value == 27:
            assert (at, end, len(plain)) == (218, 398, 592)
            assert all(len(set(raw[i : i + 4])) != 1 for i in range(len(raw) - 3))
            assert set(raw) == set(range(6))
            source = Path(__file__).with_name("NestedCheck.lean").read_text()
            literal = source.split("def data : List UInt8 := [")[1].split("]")[0]
            assert data == bytes(map(int, re.findall(r"\d+", literal)))
            canonical = subprocess.check_output(["bzip2", "-1c"], input=plain)
            assert (
                subprocess.run([routes], input=canonical, capture_output=True, check=True).stdout
                == col + raw
            )
        inspect(routes, col, o, data, end)
        assert lib(data) == first_stream(data) == plain
        for mode in ("plain", "segmented", "open", "cells", "serial", "parallel"):
            assert rust(probe, mode, data) == plain
        assert rust(probe, "span", data) == f"32 {end} {crc(plain):08x}\n".encode()
        for a, b, expected in [(32, end, plain), (at, at + 176, bytes([value]))]:
            assert subprocess.check_output([probe, "range", str(a), str(b)], input=data) == expected
        assert subprocess.check_output([probe, "place", "1024"], input=data).startswith(b"None ")
        retry = subprocess.run(
            [probe, "budget", "1024"], input=data, capture_output=True, check=True
        )
        assert retry.stdout == plain and retry.stderr.strip() == b"retry=true"
        inputs.append((str(value), data, plain))
        print(
            f"{len(data)} bytes, outer [32,{end}) gives {len(plain)}, inner [{at},{at + 176}) gives {value:02x}"
        )
    if use_lean:
        from compare import lean

        observed = list(lean([(name, data) for name, data, _ in inputs]))
        assert observed == [("ok", plain) for _, _, plain in inputs]


if __name__ == "__main__":
    check(sys.argv[1], sys.argv[2], "--lean" in sys.argv[3:])
