"""Run the published Lean composition and compare observed Rust reader prefixes."""

from itertools import product
from pathlib import Path
import re
import subprocess
import sys

from cases import block, stream, fixtures, first_stream, walk
from model import unrle


def suite():
    """Generate fixtures, byte prefixes, isolated bit flips and all small (column, row) pairs."""
    yield from fixtures()
    rows = dict(fixtures())
    rows["bad-marker"] = b"BZh1" + b"x" * 6
    rows["H"] = stream(block(b"H", 0, b"H"))
    for name in ("empty", "single", "bad-marker", "bad-block", "random-flag", "two", "concat", "H"):
        data = rows[name]
        for i in range(len(data) + 1):
            yield f"{name}.{i}", data[:i]
    for name in ("single", "partial-cycle"):
        data = rows[name]
        for i in range(8 * len(data)):
            x = bytearray(data)
            x[i // 8] ^= 1 << (7 - i % 8)
            yield f"flip.{name}.{i}", bytes(x)
    for n in range(1, 7):
        for t in product(b"AB", repeat=n):
            col = bytes(t)
            for o in range(n):
                raw = unrle(walk(col, o))
                data = stream(block(col, o, raw or b""))
                yield f"binary.{col.decode()}.{o}", data


def observe(exe, data):
    """Obtain prefix bytes and the complete terminal Rust status."""
    status, out = subprocess.check_output([exe], input=data, timeout=30).decode().splitlines()
    clean = re.sub(r" \{ stored: (\d+), computed: (\d+) \}", r" \1 \2", status)
    return clean, bytes.fromhex(out)


def lean(rows):
    """Execute the pinned Lean models with identical input bytes and normalise error names."""
    script = Path(__file__).with_name("OracleProbe.lean")
    items = "".join(" ".join(map(str, data)) + "\n" for _, data in rows)
    cmd = ["lean", "-DwarningAsError=true", "--run", str(script)]
    lines = subprocess.check_output(cmd, input=items, text=True).splitlines()
    for line in lines:
        status, out = line.split("|")
        status = re.sub(r"LeanBwt\.Parallel\.ErrorKind\.(\w)", lambda m: m[1].upper(), status)
        yield status, bytes(map(int, out.split(","))) if out else b""


def main(exe):
    """Emit only the disagreements after comparing full observations."""
    rows = list(suite())
    assert len(rows) == 1577 and len({data for _, data in rows}) == 1446
    matched = 0
    print("fixture\tLean\tRust\tlib-first\tLean-prefix-hex\tRust-prefix-hex")
    for (name, data), (ls, lb) in zip(rows, lean(rows), strict=True):
        rs, rb = observe(exe, data)
        if (ls, lb) == (rs, rb):
            matched += 1
        else:
            print(name, ls, rs, first_stream(data), lb.hex() or "-", rb.hex() or "-", sep="\t")
    assert matched == 1569
    print(f"{matched} identical / {len(rows)} observations", file=sys.stderr)


if __name__ == "__main__":
    main(sys.argv[1])
