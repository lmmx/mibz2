"""Reconcile paid cells and the frozen transfer decision."""
import csv
from pathlib import Path
import random
import sys

from campaign import select
from fixtures import GUARDS
from score import estimate, read

EXPECTED_X4 = (838800784, 0x7A6D88E87877BA40)
EXPECTED_POOL = (838800784, 0x1EA2B7A30B78FB48)


def check(folder):
    winner = select(folder / "dev.tsv")
    print("Development winner", winner)
    executables = {}
    samples = {}
    seconds = 0
    for i, (name, route, rounds, data) in enumerate((
        ("dev", "direct", 8, ["train"]),
        ("direct", "direct", 8, ["wikidata_x4"]),
        ("held", "direct", 4, ["held"]),
        ("jcc", "direct", 4, ["wikidata_x4"]),
        ("native", "native", 3, ["wikidata_x4"]),
        ("pool", "pool", 3, ["wikidata_x4"]),
        ("guards", "direct", 4, GUARDS),
    )):
        file = folder / (name + ".tsv")
        seed = 163498 + i
        rng = random.Random(seed)
        layout = "jcc32" if name == "jcc" else "base"
        arms = "SWABC" if name == "dev" else "SW" + winner
        with file.open() as f:
            rows = csv.DictReader(f, delimiter="\t")
            for corpus in data:
                fold = None
                for turn in range(1, rounds + 1):
                    order = list(arms)
                    rng.shuffle(order)
                    for idx, arm in enumerate(order):
                        row = next(rows)
                        key = arm + "-" + layout
                        assert (row["route"], row["corpus"], row["arm"]) == (route, corpus, key)
                        assert (int(row["seed"]), int(row["round"]), int(row["order"])) == (seed, turn, idx)
                        assert executables.setdefault(key, row["sha256"]) == row["sha256"]
                        assert 0 < int(row["api_ns"]) <= int(row["full_ns"]) <= int(row["process_ns"])
                        pair = (int(row["len"]), int(row["fold"]))
                        if fold is None:
                            fold = pair
                        assert fold == pair
                        if corpus == "wikidata_x4":
                            assert pair == (EXPECTED_POOL if route == "pool" else EXPECTED_X4)
                        seconds += (int(row["user_us"]) + int(row["sys_us"])) / 1e6
            assert not list(rows)
        for (corpus, _), cell in read(file).items():
            samples[name if name != "guards" else corpus] = {
                key[0]: values for key, values in cell.items()
            }
    with (folder / "legacy-jcc.tsv").open() as f:
        legacy = list(csv.DictReader(f, delimiter="\t"))
    assert len(legacy) == 12
    for row in legacy:
        assert (int(row["out_len"]), int(row["fold"], 16)) == EXPECTED_POOL
        seconds += float(row["cpu_ms"]) / 1000
    print(f"Total timed CPU {seconds:.3f} s")
    assert seconds <= 1800

    def ratio(cell, metric, control="S"):
        d = samples[cell]
        return estimate(
            r[metric] / d[control][t][metric] for t, r in d[winner].items()
        )

    api = ratio("direct", "api")
    peak = {k: max(r["rss"] for r in a.values()) for k, a in samples["direct"].items()}
    guards = {g: ratio(g, "cpu")[0] for g in GUARDS}
    print("Peak RSS KiB", peak)
    print("Largest guard CPU ratio", max(guards.items(), key=lambda kv: kv[1]))
    checks = {
        "primary": api[0] <= .95 and api[2] < 1,
        "W": all(ratio("direct", m, "W")[0] < 1 for m in ("api", "cpu")),
        "held": ratio("held", "api")[0] < 1,
        "jcc": ratio("jcc", "api")[0] < 1,
        "guards": max(guards.values()) <= 1.03,
        "peak": peak[winner] / peak["S"] <= 1.01,
    }
    print("Screen", checks, all(checks.values()))


if __name__ == "__main__":
    check(Path(sys.argv[1]))
