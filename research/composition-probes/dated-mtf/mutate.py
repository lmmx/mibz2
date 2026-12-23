"""Differential test of complete reader outputs, public errors and delivered prefixes."""

import argparse
import bz2
import hashlib
import json
import os
import random
import subprocess as sp
import tempfile
from collections import Counter
from pathlib import Path


def cases():
    rng = random.Random(42561260)

    def packed(raw):
        return bz2.compress(raw, compresslevel=1)

    for n in (0, 1, 8191, 8192, 8193, 16384, 99980, 100000, 100017, 200000):
        data = rng.randbytes(n)
        yield f"good{n}", packed(data), data
    for i, data in enumerate(
        (
            bytes(range(256)) * 950,
            bytes(120000),
            b"\2" * 120000 + b"\3" * 130000,
            rng.randbytes(30000) * 3,
        )
    ):
        yield f"runs{i}", packed(data), data
    for n in (8959, 8960, 8961, 65534, 65535, 65536, 65537, 899977, 900083):
        values = rng.randbytes(n)
        yield f"phase-{n}", bz2.compress(values), values
        yield f"crc-{n}", bz2.compress(values)[:-5], None
    for n in (99_981, 145_630, 259_900):
        values = b"".join(
            rng.randbytes(19) + bytes([i % 256]) * (i % 7) for i in range(n // 22)
        )
        yield f"mixed-{n}", packed(values), values
    data = rng.randbytes(16384)
    a = packed(data)
    b = packed(bytes(reversed(data)))
    yield "concat", a + b, data + bytes(reversed(data))
    yield "bad-after-good", a + b[:-3], None
    for i in (
        list(range(24))
        + [len(a) - j for j in range(1, 25)]
        + [rng.randrange(len(a)) for _ in range(80)]
    ):
        yield f"truncated{i}", a[:i], None
    for i in (
        list(range(200))
        + [8 * len(a) - 1 - j for j in range(112)]
        + [rng.randrange(8 * len(a)) for _ in range(480)]
    ):
        damaged = bytearray(a)
        damaged[i // 8] ^= 1 << (i % 8)
        yield f"flip{i}", damaged, None
    for i in range(24):
        damaged = bytearray(b)
        damaged[rng.randrange(10, len(b))] ^= 128
        yield f"second{i}", a + damaged, None


def test(copies, report):
    env = {k: v for k, v in os.environ.items() if not k.startswith("AB_")}
    env["AB_SHA256"] = "1"
    exe = {
        arm: copies / arm / "target/release/examples/ab"
        for arm in ("stock", "recency", "dates", "dates-lf")
    }
    keys = ("err", "err_kind", "err_block", "out", "sha256", "hash")
    count = Counter()
    records = hashlib.sha256()
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / "case.bz2"
        for name, encoded, raw in cases():
            path.write_bytes(encoded)
            for t in (1, 4):
                found = []
                for binary in exe.values():
                    cmd = [
                        "taskset",
                        "-c",
                        "0-3",
                        binary,
                        "child",
                        "mibz2",
                        str(t),
                        path,
                    ]
                    row = json.loads(sp.check_output(cmd, env=env, timeout=20))
                    found.append({k: row[k] for k in keys})
                if not all(x == found[0] for x in found[1:]):
                    raise ValueError((name, t, found))
                if raw is not None and (
                    row["err"]
                    or row["out"] != len(raw)
                    or row["sha256"] != hashlib.sha256(raw).hexdigest()
                ):
                    raise ValueError((name, t, row))
                count[f"{t}T/{row['err_kind'] or 'ok'}"] += 1
                records.update(json.dumps([name, t, found[0]], sort_keys=True).encode())
    summary = {
        "counts": dict(sorted(count.items())),
        "cases": sum(count.values()),
        "arms": list(exe),
        "sha256": records.hexdigest(),
    }
    with report.open("x") as f:
        print(json.dumps(summary, indent=2), file=f)
    print(summary)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("copies", type=Path)
    p.add_argument("report", type=Path)
    a = p.parse_args()
    test(a.copies, a.report)
