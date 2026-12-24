"""Price real paired constructor and traversal, five matched pairs only."""

from pathlib import Path
import subprocess as sp
import sys
from statistics import median, geometric_mean

scratch = Path(sys.argv[1])
variant = sys.argv[2]
out = Path(__file__).resolve().parent / "results"
for label in sys.argv[3:] or ["text", "wiki"]:
    ref = scratch / "data" / (label + ".out")
    times = {k: [] for k in ("oracle", variant)}
    with (out / (variant + "-" + label + ".tsv")).open("x") as f:
        print("round arm n records fill walk bytes", file=f)
        for i in range(5):
            seen = None
            for arm in list(times)[:: 1 - 2 * (i % 2)]:
                run = sp.run(
                    [scratch / arm, ref.with_suffix(".bz2"), "0", str(ref.stat().st_size), ref],
                    text=True,
                    capture_output=True,
                    check=True,
                )
                sums = [0] * 5
                ids = []
                for line in run.stderr.splitlines():
                    tag, n, r, p, size, c, e, *_ = line.split()
                    if int(n) < 65536 or int(r) * 64 < int(n):
                        assert tag == "B"
                        continue
                    ids.append((n, r, p))
                    mem = (
                        4 * int(n)
                        if tag == "B"
                        else int(size)
                        + (
                            14352
                            if variant.startswith("cursor")
                            else (8208 + 8704 if variant.startswith("staged") else 8208)
                        )
                    )
                    sums = [x + int(y) for x, y in zip(sums, [n, r, c, e, mem], strict=True)]
                assert ids and (seen is None or seen == ids)
                seen = ids
                times[arm].append(sums)
                print(i, arm, *sums, file=f, flush=True)

    def price(a):
        """Charge both stages in each measured process."""
        return [p[2] + p[3] for p in times[a]]

    b, v = map(price, times)
    ratio = geometric_mean(y / x for x, y in zip(b, v))
    print(label, "C+E", ratio, "cut", 1 - times[variant][0][4] / times["oracle"][0][4])
    for arm in times:
        print(
            arm, "median fill, walk ms", *[median(x[k] for x in times[arm]) / 1e6 for k in (2, 3)]
        )
    if label == "text":
        print(
            "scenario room ms",
            360 * (1 - 0.2273 / 0.6489) - median((y - x) / 1e6 for x, y in zip(b, v)),
        )
