"""Compare all integer fields with Lean on synthetic events and small real block traces."""

from collections import Counter
from pathlib import Path
import argparse
import hashlib
import random
import subprocess

HERE = Path(__file__).resolve().parent
LEAN = HERE.parents[1] / "lean-bwt"


def generated():
    """Generate boundary cases and reproducible structured and random traces."""
    r = random.Random(1220)
    edge = [
        0,
        1,
        2,
        3,
        7,
        8,
        15,
        16,
        17,
        31,
        32,
        33,
        63,
        64,
        65,
        69,
        70,
        95,
        96,
        127,
        128,
        129,
        130,
        191,
        192,
        193,
        255,
        256,
        257,
    ]
    for i in range(240):
        n = r.choice(edge)
        yield [0, *r.choices(range(6), k=n)]
        a, b, c = (r.choices(range(1, 21), k=n + j) for j in range(3))
        if i % 2:
            b = a
        if i % 3:
            c = a
        yield [1, n, *a, len(b), *b, *c]
        eob = r.choice([129, 130, 131, 239, 240, 241, 257])
        yield [
            2,
            eob,
            *(r.randint(1, 3) * 65536 + r.randrange(12) * 256 + r.randrange(12) for _ in range(n)),
        ]
        yield [3, eob, *r.choices([0, 1, 2, 2, 2, 3, 9, 255], k=n)]
        yield [4, i % 2, *(r.randrange(256) * 256 + r.choice([1, 1, 2, 8, 16]) for _ in range(n))]
        rows = sorted(r.sample(range(190000), n))
        yield [5, *rows]
        flags = [0, 1, 2, 0, 0, 1, 2]
        trace = []
        for _ in range(i % 17):
            p, a, b = r.randrange(1000), r.choice(edge + [8191]), r.choice(edge + [8191])
            q = r.choice([p + a, 891, 60])
            trace += [
                r.randrange(1, 7),
                r.randrange(1, 7),
                r.randrange(1, 4),
                r.randrange(1, 4),
                (a << 19) + p if a else 0,
                (b << 19) + q if b else 0,
                r.choice([p + a, 1200]),
            ]
        yield [6, len(flags), *flags, *trace]
        d = r.choice([0, 255, 4092, 65529, 65536, 133131])
        for q in (rows, range(d + 1, d + n + 1)):
            yield [7, d, d + n // 2, *(2 * x + r.randrange(2) for x in q)]
        r.shuffle(rows)
        yield [8, *rows]
        yield [
            9,
            r.choice([16, 17, 18, 19, 20]),
            r.choice([300, 8132, 8191, 8192, 8193]),
            *(
                r.choice([1, 1, 1, *edge[4:]]) * 65536 + r.choice([0, 50, 127, 128, 500])
                for _ in range(n)
            ),
        ]
        data = list(range(n))
        if i % 2 and n >= 4:
            j = r.choice([0, n - 4, r.randrange(n - 3)])
            data[j : j + 4] = [33] * 4
        yield [10, r.randrange(1, 600), *data]
        yield [11, min(n, r.choice([0, 4])), i % 2, *data]
    for n in edge:
        yield [12, *(x for _ in range(11) for x in (r.randint(17, 200), n))]
        yield [13, *r.choices([1, 2, 3, 4, 15, 16, 17, 25, 100, 350], k=2 * n)]
    yield [13, 3000, 19, 19, *[1] * 120]
    for j in range(64):
        for digits in ([0] * 4, [0] * 5, [0, 0, 1, 0], [1, 1], [2] * 9):
            yield [3, 130, *([3] * j + [2] + digits + [3] * (128 - j - len(digits) - 1))]
    for n in [4095, 4096, 4097]:
        yield [4, 0, 1, *[16] * n]
    # A partial epoch and a complete one with deliberately colliding sets.
    yield [8, *(i * 16384 + j for j in range(16384) for i in range(4)), *range(65536, 65664)]


def check(work, additional=None, generate=generated, source=HERE):
    """Compare every integer on each identical event trace."""
    assert subprocess.check_output(["rustc", "-V"], text=True).startswith("rustc 1.99.1 ")
    work.mkdir(exist_ok=True, parents=True)
    cases = work / "cases.txt"
    with cases.open("w") as f:
        for fields in generate():
            print(*fields, file=f)
        if additional:
            f.write(additional.read_text())
    subprocess.run(
        ["rustc", "--edition=2021", "-O", source / "small.rs", "-o", work / "small"], check=True
    )
    with cases.open("rb") as f:
        rust = subprocess.check_output([work / "small"], stdin=f).splitlines()
    lean = subprocess.check_output(
        ["lake", "env", "lean", "--run", source / "Verify.lean", cases], cwd=LEAN
    ).splitlines()
    inputs = cases.read_bytes().splitlines()
    lengths = Counter()
    for row, (sample, a, b) in enumerate(zip(inputs, rust, lean, strict=True)):
        tag = int(sample.split(b" ", 1)[0])
        if a != b:
            raise ValueError((row, tag, sample[:200], a, b))
        lengths[tag] += 1
    print(f"{len(inputs)} traces, {sum(len(x.split()) for x in lean)} integer fields equal")
    print("traces per tag", sorted(lengths.items()))
    print("sha256", hashlib.sha256(cases.read_bytes()).hexdigest())


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("work", type=Path)
    ap.add_argument("--trace", type=Path)
    args = ap.parse_args()
    check(args.work.resolve(), args.trace)
