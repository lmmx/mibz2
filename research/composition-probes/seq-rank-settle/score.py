"""Paired ratios. Bootstrap the median of complete rounds, never individual arm times."""

from collections import defaultdict
from pathlib import Path
from statistics import median
import csv, random, sys


def interval(x):
    """Bootstrap the median over paired rounds."""
    # Percentile bootstrap, deterministic per cell.
    rng = random.Random(2397)
    samples = sorted(median(rng.choices(x, k=len(x))) for _ in range(10000))
    return (median(x), samples[249], samples[9749])


def score(path):
    """Compute arm ratios and signed room against the original baseline."""
    rows = defaultdict(lambda: defaultdict(dict))
    sizes = {}
    rss = path.stem.endswith("rss")
    with path.open() as f:
        for item in csv.DictReader(f, delimiter="\t"):
            key = tuple(item[k] for k in ("layout", "corpus", "api"))
            r = int(item["round"])
            if not r:
                continue
            a = int(item["arm"])
            assert a not in rows[key][r]
            assert sizes.setdefault(key[1], item["bytes"]) == item["bytes"]
            rows[key][r][a] = float(item["peak_kib"] if rss else item["ns"]) / (
                1024 if rss else 1e6
            )
    expected = {"wikidata", "text", "records", "random", "onebyte", "pattern", "runs", "distinct"}
    if rss:
        expected = {"wikidata"}
    if path.stem == "rank":
        expected = {"distinct"}
    assert set(rows) == {
        (layout, corpus, api)
        for layout in ("default", "jcc")
        for corpus in expected
        for api in ("read", "decode")
    }
    unit = "MiB" if rss else "ms"
    print(
        f"layout corpus api n ratio base_{unit} candidate_{unit} median lo hi wins margin_vs_B_{unit}".replace(
            " ", "\t"
        )
    )
    for key, rounds in rows.items():
        n = len(rounds)
        assert n == (5 if rss else {"wikidata": 16, "text": 16, "distinct": 8}.get(key[1], 12)), key
        assert set(rounds) == set(range(1, n + 1))
        arms = set(rounds[1])
        required = {0, 2} if path.stem == "rank" else {0, 3}
        if path.stem == "screen" and key[1] != "distinct":
            required = {0, 1, 2, 3}
        assert arms == required
        assert all(set(row) == arms for row in rounds.values())
        for a, b in [(3, 0), (2, 0), (1, 0), (3, 1), (3, 2)]:
            if not {a, b} <= arms:
                continue
            x = [row[a] / row[b] for row in rounds.values()]
            times = [median(row[i] for row in rounds.values()) for i in [b, a]]
            limit = (
                1.05
                if rss
                else {"wikidata": 0.97, "distinct": 0.97, "text": 1.005}.get(key[1], 1.015)
            )
            margin = median(limit * row[0] - row[a] for row in rounds.values())
            print(
                *key,
                n,
                "BSRX"[a] + "/" + "BSRX"[b],
                *(f"{v:.5f}" for v in [*times, *interval(x)]),
                sum(v < 1 for v in x),
                f"{margin:.4f}",
                sep="\t",
            )


if __name__ == "__main__":
    score(Path(sys.argv[1]))
