"""Compare exact decoder errors as well as valid outputs against the stock binary."""

import bz2
import random
import struct
import subprocess
import sys
from pathlib import Path

p = Path(__file__).resolve().parent
base = p.parents[2] / "target" / "sentinel-tour"
r = random.Random(112122)
valid = []
for raw in [
    b"",
    b"Q",
    b"Q" * 800000,
    b"abc" * 400000,
    bytes(range(256)) * 678,
    r.randbytes(170111),
    ((b"a" * 7 + b"Z" * 5 + b"z" * 151) * 2600),
    (b"aabaaab" * 112000),
]:
    valid.append(bz2.compress(raw, compresslevel=1))
text = b"".join(
    b'{"id":"Q%d","value":%d,"padding":%s}\n' % (n, r.randrange(10**7), b"x" * (n % 16))
    for n in range(16000)
)
valid.extend([bz2.compress(text), bz2.compress(text, 1), bz2.compress(text + text)])
data = Path(sys.argv[1]).read_bytes()
valid.append(data)
broken = [x[:i] for x in valid[:-1] for i in (2, 13, len(x) // 2, len(x) - 1)]
for buf in [valid[-4], data]:
    for i in sorted(
        {
            0,
            8,
            80,
            94,
            110,
            113,
            128,
            192,
            400,
            777,
            1012,
            *[r.randrange(128, 12000) for _ in range(40)],
        }
    ):
        # One bit, with low maximum length enforced by the real scanner.
        damaged = bytearray(buf[:900000])
        damaged[i // 8] ^= 1 << (7 - i % 8)
        broken.append(bytes(damaged))
fixtures = base / "guards.bin"
with fixtures.open("wb") as f:
    for b in valid + broken:
        f.write(struct.pack("<I", len(b)))
        f.write(b)


def run(binary):
    target = base / (binary + "-guard")
    subprocess.run(
        [
            "rustc",
            "--edition=2021",
            "-O",
            "--extern",
            "mibz2=" + str(base / ("lib" + binary + ".rlib")),
            p / "guard.rs",
            "-o",
            target,
        ]
        + (["--cfg", "overlay"] if binary == "paired" else []),
        check=True,
    )
    return target


stock, paired = run("stock"), run("paired")
mode_name = sys.argv[2] if len(sys.argv) > 2 else "T"
assert mode_name in ("T", "L")
results = []
for binary, mode in [(stock, "S"), (paired, "C"), (paired, mode_name)]:
    rows = subprocess.check_output([binary, mode, fixtures], timeout=180).splitlines()
    assert len(rows) == len(valid) + len(broken) and all(
        x.startswith(b"ok") for x in rows[: len(valid)]
    )
    results.append(rows)
assert results[0] == results[1] == results[2]
print(
    f"routes S C {mode_name}, valid",
    len(valid),
    "damaged",
    len(broken),
    "errors",
    sum(x.startswith(b"err") for x in results[0]),
)
