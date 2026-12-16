"""Compare even the length, digest and error position of the delivered prefix."""

import argparse
import bz2
import hashlib
import random
import runpy
import tempfile
from pathlib import Path

from complete import ROLES, git

BASE_CHECK = "a1405d9c0828d858d85877c8ba040ed77d635ea8"
CHECK_FILE = "research/composition-probes/dated-mtf/mutate.py"


def more_cases():
    rng = random.Random(2850418)
    for alphabet in [96, 105, 112, 120, 124, 125, 126, 127, 128, 129, 130, 138, 150, 171, 256]:
        raw = bytes(v % alphabet for v in rng.randbytes(175919))
        a = bz2.compress(raw)
        yield f"seven{alphabet}", a, raw
        b = bz2.compress(raw[::-1], compresslevel=1)
        yield f"concat{alphabet}", a + b, raw + raw[::-1]
        for i in [0, 4, 10, 14, 18, 25, 100, 200, 404, len(a) // 2, *range(len(a) - 14, len(a))]:
            yield f"cut{alphabet}-{i}", b + a[:i], None
        for i in range(24):
            v = bytearray(a)
            v[rng.randrange(10, len(v))] ^= 1 << (i % 8)
            yield f"flip{alphabet}-{i}", v, None


def compare(base, report):
    assert __debug__
    code = git("show", f"{BASE_CHECK}:{CHECK_FILE}").decode()
    frozen = dict(
        line.split() for line in Path(__file__).with_name("locked.sha256").read_text().splitlines()
    )
    for role in ROLES:
        binary = base / role / "target/release/examples/ab"
        assert hashlib.sha256(binary.read_bytes()).hexdigest() == frozen[role]
    marker = '("stock", "recency", "dates", "dates-lf")'
    assert code.count(marker) == code.count("def cases():") == 1
    code = code.replace(marker, repr(ROLES)).replace(
        "def cases():", "def cases():\n    yield from more_cases()"
    )
    with tempfile.TemporaryDirectory() as d:
        f = Path(d) / "diff.py"
        f.write_text(code)
        runpy.run_path(str(f), init_globals={"more_cases": more_cases})["test"](base, report)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("base", type=Path)
    p.add_argument("report", type=Path)
    args = p.parse_args()
    compare(args.base, args.report)
