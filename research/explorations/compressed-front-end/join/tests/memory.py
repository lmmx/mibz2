#!/usr/bin/env python3
"""The most bytes allocated at once beside the input, stock against other builds of tests/compare: medians and ranges.

usage: memory.py DIR STOCK OTHER.. [--runs 7] [--workers 1,4,10] [--limit 5] [--files FILE..]
DIR: where the made files are kept; STOCK, OTHER: programs that `run.py build` made. Ends with 1 if a median is more than LIMIT per cent above stock's.

The protocol's rule is 5% on any input (`../../prices/J-protocol.md`). The files of `corpora` do not show the most, so without FILE it is these:
  base64      24 blocks of base64 text: nearly all literals, 0.7 MB of symbols a block, and a lane reads them
  no-zero     24 blocks of random bytes without the value 0: the same with 0.9 MB
  by-turns    the same, every second block with all 256 values, so for the shipped reader
  rows        a first block that takes long to read (16 MiB of steps that lead nowhere in its first table), then 40 times a block that counts as full and a tiny one,
              both of 900,000 rows and 180,000 runs: what tiny blocks hold which do not count for the window (`claim.rs`, `FREE`)
  letters     the same with full blocks of 60 letters
  small       the same first block, then 44 times a full block of 8,400 bytes and one of 48: twice as many blocks wait, and none holds much
Counts of bytes, not times. They depend on how the threads fall, so look at the ranges."""
import base64
import bz2
import pathlib
import random
import re
import subprocess
import sys

from made_files import bits, compressed, file


def slow(block, steps):
    """The block with as many bytes of steps up and down before the first length of its first table"""
    at = 48 + 32 + 25
    used = block[at : at + 16].count("1")
    at += 16 + 16 * used
    selectors = int(block[at + 3 : at + 18], 2)
    at += 18
    for _ in range(selectors):
        at = block.index("0", at) + 1
    at += 5
    assert 1 <= int(block[at - 5 : at], 2) < 20
    return block[:at] + "1011" * (2 * steps) + block[at:]


def make(to):
    to.mkdir(parents=True, exist_ok=True)
    r = random.Random(9)
    no_zero = lambda n: r.randbytes(n * 257 // 256 + 2000).replace(b"\\0", b"")[:n]
    fours = lambda letters, n: b"".join(bytes([97 + c]) * 4 for c in (r.randrange(letters) for _ in range(n)))
    write = lambda name, make: (to / f"{name}.bz2").exists() or (to / f"{name}.bz2").write_bytes(make())
    write("base64", lambda: bz2.compress(base64.encodebytes(r.randbytes(24 * 660_000)), 9))
    write("no-zero", lambda: bz2.compress(no_zero(24 * 899_900), 9))
    write("by-turns", lambda: file([compressed(x) for _ in range(12) for x in (no_zero(890_000), r.randbytes(890_000))]))
    sys.set_int_max_str_digits(0)
    first = slow(compressed(no_zero(8400)), 16 << 20)
    whole = lambda raw: (lambda s: s[32 : s.rindex(f"{0x177245385090:048b}")])(bits(bz2.compress(raw, 9)))
    rows = whole(b"aaaabbbb" * 89_990)
    write("rows", lambda: file([first] + [slow(rows, 8300), rows] * 40))
    write("letters", lambda: file([first] + [whole(fours(60, 175_000)), rows] * 40))
    write("small", lambda: file([first] + [compressed(no_zero(8400)), compressed(b"the last bytes that a writer had when it flushed")] * 44))
    return [to / f"{n}.bz2" for n in ("base64", "no-zero", "by-turns", "rows", "letters", "small")]


def most(program, workers, path):
    r = subprocess.run(["nice", program, "once", str(workers), str(path)], capture_output=True, text=True)
    m = re.search(r"bytes( by the fallback)?; (\\d+) kB at most beside the input", r.stdout)
    assert r.returncode == 0 and m and not m[1], (program, path, r.stdout, r.stderr[-300:])
    return int(m[2])


def main():
    a, opt, files = sys.argv[1:], {"--runs": "7", "--workers": "1,4,10", "--limit": "5"}, None
    if "--files" in a:
        files = [pathlib.Path(p) for p in a[a.index("--files") + 1 :]]
        a = a[: a.index("--files")]
    for k in opt:
        if k in a:
            opt[k] = a.pop(a.index(k) + 1)
            a.remove(k)
    where, programs, runs, over = pathlib.Path(a[0]), a[1:], int(opt["--runs"]), []
    for path in files or make(where):
        for workers in opt["--workers"].split(","):
            line, base = f"{path.stem:12} {workers:>2}", None
            for p in programs:
                v = sorted(most(p, workers, path) for _ in range(runs if workers != "1" else 1))
                mid = v[len(v) // 2]
                line += f" | {pathlib.Path(p).name} {mid / 1000:.1f} ({v[0] / 1000:.1f} to {v[-1] / 1000:.1f})"
                if base:
                    more = 100 * mid / base - 100
                    line += f" {more:+.1f}%"
                    if more > float(opt["--limit"]):
                        over.append(f"{path.stem} at {workers}: {pathlib.Path(p).name} {more:+.1f}%")
                base = base or mid
            print(line, flush=True)
    print(f"medians more than {opt['--limit']}% above the first program's: {'; '.join(over) or 'none'}")
    sys.exit(bool(over))


if __name__ == "__main__":
    main()
