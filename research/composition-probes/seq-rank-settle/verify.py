"""Recompute every price and score without rebuilding or repeating a timed call."""

import csv
from pathlib import Path
from statistics import median
import subprocess
import sys

HERE = Path(__file__).resolve().parent
RESULTS = HERE / "results"


def screen_order():
    """Include round zero and compare the executed arm order with probe.rs."""
    seen = {}
    with (RESULTS / "screen.tsv").open() as f:
        for r in csv.DictReader(f, delimiter="\t"):
            key = r["corpus"], r["layout"], r["api"]
            i = int(r["round"])
            arms = "03" if key[0] == "distinct" else "0123"
            n = len(arms)
            index = seen.setdefault(key, 0)
            j = index % n
            assert i == index // n
            assert r["arm"] == arms[(i + (j if i // n % 2 == 0 else n - 1 - j)) % n]
            seen[key] += 1


def resources():
    """Reproduce the expansion cost and the final process memory and steal totals."""

    def rows(name):
        with (RESULTS / (name + ".tsv")).open() as f:
            return list(csv.DictReader(f, delimiter="\t"))

    before, owned, lazy = (rows(k) for k in ("expansion", "owned", "lazy"))
    for layout in ("default", "jcc"):
        x = [r for r in before if r["layout"] == layout]
        assert [int(r["round"]) for r in x] == list(range(5))
        print(
            layout,
            "swapped peak KiB, faults",
            *[median(int(r[k]) for r in x) for k in ("peak_kib", "minflt")],
        )
        for arm in ("0", "3"):
            one = [
                r for r in owned if (r["layout"], r["corpus"], r["arm"]) == (layout, "onebyte", arm)
            ]
            print(
                layout,
                "onebyte arm",
                arm,
                "peak KiB, faults",
                *[median(int(r[k]) for r in one) for k in ("peak_kib", "faults")],
            )
    print(
        "lazy process steal ticks",
        *[sum(int(r["steal_ticks"]) for r in lazy if r["arm"] == arm) for arm in ("0", "3")],
    )


def coverage():
    """Check the screen's route predictions against the actual winner and both controls."""

    def counts(stem):
        with (RESULTS / (stem + ".txt")).open() as f:
            rows = list(csv.DictReader(f, delimiter=" "))
        result = {}
        for row in rows:
            key = row.pop("corpus")
            assert key not in result
            values = {k: int(v) for k, v in row.items()}
            assert values["blocks"] == values["fallback"] + values["settled"]
            assert values["queued"] == values["late_refusal"] + values["settled"]
            assert values["settled"] <= values["admitted"] <= values["queued"]
            assert values["queued"] <= values["bitmap"] <= values["blocks"]
            result[key] = values
        return result

    screen = counts("audit")
    primary = {name: screen[name] for name in ("wikidata", "distinct")}
    lazy = counts("lazy-coverage")
    assert lazy == {**primary, **counts("audit-scale16")}
    assert counts("plain-coverage") == counts("direct-coverage") == primary
    for name, row in lazy.items():
        assert 0 <= row["bytes"] <= sizes[name]
        print(name, "settled", row["settled"], "of", row["blocks"], "late", row["late_refusal"])


def replay(scorer, data, summary):
    """Reject partial results, inconsistent output lengths and stale summaries."""
    raw = RESULTS / f"{data}.tsv"
    with raw.open() as f:
        for r in csv.DictReader(f, delimiter="\t"):
            n = int(r["bytes"])
            assert n == sizes.setdefault(r["corpus"], n) and n > 0
            assert int(r["ns"]) > 0 and int(r["peak_kib"]) > 0
    artifact = RESULTS / f"{summary}.tsv"
    got = subprocess.check_output([sys.executable, HERE / f"{scorer}.py", raw])
    if got != artifact.read_bytes():
        raise ValueError(f"drift in {artifact}")
    with artifact.open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("run verification with Python assertions enabled")
    sizes = {}
    print("Historical scatter cap ns per thin run", round(122.29 / (4 * 14.39), 3))
    moved = 96.2 - 69.0
    print("Proposal front increment in cycles per nominal thin run", round(moved / 14.39, 3))
    print("Two-worker constructor scale check M cycles", round(70.8 - 0.5 - moved, 1))
    screen_order()
    screen = replay("score", "screen", "screen-summary")
    rss = replay("score", "rss", "rss-summary")
    bounds = replay("reprice", "screen", "bounds")
    for b in bounds:
        matches = [
            s
            for s in screen
            if (s["layout"], s["api"], s["corpus"], s["ratio"])
            == (b["layout"], b["api"], b["input"], b["test"])
        ]
        assert len(matches) == 1 and matches[0]["margin_vs_B_ms"] == b["headroom_ms"]
    print(f"Reproduced {len(screen)} time ratios, {len(rss)} peak ratios and {len(bounds)} bounds")
    for variant in ("owned", "lazy"):
        cells = replay("owned", variant, variant + "-summary")
        missed = [f"{r['corpus']}/{r['layout']}" for r in cells if r["pass"] != "True"]
        print(variant, "missed" if missed else "screen passed", *missed)
    resources()
    matched = replay("owned", "matched", "matched-summary")
    coverage()
    for row in matched:
        print("settlement", row["corpus"], row["layout"], row["verdict"])
