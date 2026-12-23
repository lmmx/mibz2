"""Test-only builds and complete-reader error/byte differential at the frozen heads."""

import argparse
import bz2
import hashlib
import random
import runpy
import tempfile
from pathlib import Path

from build import ARMS, build
from stage import HERE, PD, D, git, replace


def stage_checks(base, arm):
    build(base, arm, False)
    if arm not in ("fused", "dated16"):
        return
    root = base / arm / "src/bwt"
    source = root / "pages.rs"
    # Keep tests nested to reach emit without exposing the primitive.
    s = source.read_text()
    marker = s.rindex("}", 0, s.index("\nmod dated {"))
    source.write_text(s[:marker] + "\n#[cfg(test)] mod late_checks;\n" + s[marker:])
    tests = root / "pages/carry/late_checks.rs"
    tests.parent.mkdir(parents=True)
    checks = (HERE / "late_checks.rs").read_text()
    if arm == "dated16":
        # Check only this control's integration. Its emitter is the two-pass one.
        checks = (
            checks[: checks.index("#[test]\nfn small()")]
            + checks[checks.index("#[test]\nfn ownership()") :]
        )
    tests.write_text(checks)


def dense():
    rng = random.Random(0x6FA16)
    for n in [131071, 131072, 131073, 131100, 256001, 899980, 899981, 900100]:
        raw = rng.randbytes(n)
        a = bz2.compress(raw)
        yield f"dense-{n}", a, raw
        yield f"block-crc-{n}", a[:10] + bytes([a[10] ^ 128]) + a[11:], None
        yield (
            f"origin-{n}",
            a[:14] + bytes([a[14] | 127, 255, 255, a[17] | 128]) + a[18:],
            None,
        )
        yield f"stream-crc-{n}", a[:-2] + bytes([a[-2] ^ 1, a[-1]]), None
    raw = rng.randbytes(176091)
    a = bz2.compress(raw)
    b = bz2.compress(raw[::-1])
    yield "concat-dense", a + b, raw + raw[::-1]
    for i in range(100):
        k = rng.randrange(2200, len(b) - 16)
        damaged = bytearray(b)
        damaged[k] ^= 1 << rng.randrange(8)
        yield f"dense-flip-{i}", (a if i % 2 else b"") + damaged, None
    for i in [4, 10, 14, 17, 18, 19, len(b) // 2, *range(len(b) - 16, len(b))]:
        yield f"dense-cut-{i}", a + b[:i], None


def compare(base, report):
    source = git("show", f"{D}:{PD}/mutate.py").decode()
    controls = ("stock", *ARMS[4:])
    frozen = dict(
        line.split() for line in (HERE / "locked.sha256").read_text().splitlines()
    )
    for arm in controls:
        binary = base / arm / "target/release/examples/ab"
        assert hashlib.sha256(binary.read_bytes()).hexdigest() == frozen[arm]
    source = replace(
        source, '("stock", "recency", "dates", "dates-lf")', repr(controls)
    )
    source = replace(source, "def cases():", "def cases():\n    yield from dense()")
    with tempfile.TemporaryDirectory() as d:
        p = Path(d) / "compare.py"
        p.write_text(source)
        runpy.run_path(str(p), init_globals={"dense": dense})["test"](base, report)


if __name__ == "__main__":
    assert __debug__
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    action = parser.add_mutually_exclusive_group(required=True)
    action.add_argument("--arm", choices=ARMS[4:])
    action.add_argument("--compare", type=Path)
    arg = parser.parse_args()
    if arg.arm:
        stage_checks(arg.root, arg.arm)
    else:
        compare(arg.root, arg.compare)
