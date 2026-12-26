#!/usr/bin/env python3
"""Price whole wire brackets on the three overlap cohorts without changing the binaries."""

import argparse
from collections import Counter
from fractions import Fraction as F
from itertools import product
from pathlib import Path

import density
import local
import read_s
from inputs import digest

SIZES = {"L": 44, "M": 34, "H": 22}
RANGES = {
    "L": ((54, 78), (54, 78), (0, 20)),
    "M": ((62, 87), (62, 90), (16, 48)),
    "H": ((85, 115), (82, 115), (50, 140)),
}


def group(row):
    """Use only the observed algorithmic read ratio, never a profile cost, for selection."""
    a, b = row["keys"], row["baseline_keys"]
    if row["recovered"] == 0:
        return None
    assert b > 0
    return "L" if 10 * a <= b else "H" if 2 * a > b else "M"


def prepare(root):
    """Split the original streams without recompression or sorting."""
    folder = root / "density"
    data = folder / "inputs"
    cells = density.manifest(folder)
    rows = read_s.pair(folder / "out", "density", local.LAYOUTS)
    assert len(rows) == len(cells)
    assert Counter(group(r) for r in rows) == {None: 140, **SIZES}
    for k in SIZES:
        name = "density-" + k
        with (
            (data / "density.bz2").open("rb") as z,
            (data / "density.raw").open("rb") as dec,
            (data / (name + ".bz2")).open("xb") as dest,
            (data / (name + ".raw")).open("xb") as raw,
        ):
            for c, r in zip(cells, rows, strict=True):
                frame = z.read(int(c["compressed"]))
                plain = dec.read(int(c["raw"]))
                assert (
                    density.sha(plain) == c["sha_raw"] and density.sha(frame) == c["sha_compressed"]
                )
                if group(r) == k:
                    dest.write(frame)
                    raw.write(plain)
    (folder / "build").symlink_to(root / "build", target_is_directory=True)


def run(root, debug):
    """One profile per arm, layout and cohort."""
    data = root / "density" / "inputs"
    for k, layout, arm in product(SIZES, local.LAYOUTS, local.ARMS):
        name = "density-" + k
        print(name, layout, arm, flush=True)
        local.collect(
            root / "density",
            layout,
            arm,
            name,
            data / (name + ".bz2"),
            data / (name + ".raw"),
            debug,
        )


def compare(name, base, trial, part):
    """Calculate ratios from whole numerator and denominator counters, using exact fractions."""
    cost = read_s.cost
    gross = cost(base) - cost(trial) + cost(part)
    ratios = [F(trial[k], base[k]) for k in read_s.EVENTS[:3]]
    ratios.extend([F(cost(trial), cost(base)), F(cost(part), gross) if gross > 0 else None])
    print(
        "ratio",
        name,
        *("unresolved" if x is None else f"{float(x):.7f}" for x in ratios),
        "gross",
        gross,
        "recovery",
        cost(part),
        "net",
        cost(base) - cost(trial),
        "nondecrease",
        cost(base) <= cost(trial),
    )
    return ratios[0], ratios[3], ratios[4]


def verify(folder):
    """Verify full outputs, dynamic writers, forecasts and weighted denominators."""
    rows = read_s.pair(folder / "out", "density", local.LAYOUTS)
    cells = density.manifest(folder)
    assert Counter(group(r) for r in rows) == {None: 140, **SIZES}
    data = folder / "inputs"
    print("ratios layout cohort Ir Bc Bcm U recovery_over_gross")
    for k, n in SIZES.items():
        name = "density-" + k
        keep = [(r, c) for r, c in zip(rows, cells, strict=True) if group(r) == k]
        with (data / (name + ".bz2")).open("rb") as z, (data / (name + ".raw")).open("rb") as raw:
            for row, c in keep:
                assert density.sha(z.read(int(c["compressed"]))) == c["sha_compressed"]
                assert density.sha(raw.read(row["len"])) == c["sha_raw"]
            assert not z.read(1) and not raw.read(1)
        print("cohort", name, n, digest(data / (name + ".bz2")), digest(data / (name + ".raw")))
        print("members", k, *(r["block"] for r, c in keep))
        print("shapes", k, dict(sorted(read_s.group([r for r, c in keep]).items())))

    for layout in local.LAYOUTS:
        total = [Counter() for _ in range(3)]
        scores = {}
        for k, n in SIZES.items():
            print("profile", layout, k, *read_s.EVENTS)
            reads = []
            for arm in local.ARMS:
                out = folder / "out" / f"count-{layout}-{arm}-density-{k}"
                read_s.match(out / "raw", data / f"density-{k}.raw")
                reads.append(read_s.counters(out, arm, n))
            (base, zero), (trial, part) = reads
            assert not any(zero.values())
            for dst, values in zip(total, (base, trial, part), strict=True):
                dst.update(values)
            label = f"{layout} {k}"
            scores[k] = compare(label, base, trial, part)
            for field, r, (lo, hi) in zip(["Ir", "U", "share"], scores[k], RANGES[k], strict=True):
                density.test(label + " " + field, r is not None and lo <= 100 * r <= hi)
        for label, values in zip(("base", "s", "recover"), total, strict=True):
            print("total", layout, label, *(values[k] for k in read_s.EVENTS))
        compare(layout + " weighted", *total)
        low, mid, high = (scores[k] for k in SIZES)
        for i, t in enumerate(("Ir", "U")):
            density.test(layout + " ordering_" + t, low[i] < mid[i] < high[i])
        density.test(layout + " separation", high[1] - low[1] >= F(1, 10))


def main():
    """Run from the directory that produced the four audited block lists."""
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("root", type=Path)
    ap.add_argument("phase", choices=["prepare", "count", "verify"])
    ap.add_argument("--debug", type=Path)
    args = ap.parse_args()
    root = args.root.resolve()
    if args.phase == "prepare":
        prepare(root)
    elif args.phase == "count":
        run(root, args.debug)
    else:
        verify(root / "density")


if __name__ == "__main__":
    assert __debug__
    main()
