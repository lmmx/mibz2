"""Price the two reopened inequalities in current paired API milliseconds.

This diagnostic only describes the frozen screen. The signing convention is
positive savings, positive headroom. Never subtract two marginal medians.
"""

import csv
from pathlib import Path
from statistics import median
import sys


def pairs(path, api, name, layout):
    """Include every post-warmup pair in this cell."""
    rounds = {}
    with path.open() as f:
        for r in csv.DictReader(f, delimiter="\t"):
            i = int(r["round"])
            if i and (r["api"], r["corpus"], r["layout"]) == (api, name, layout):
                a = int(r["arm"])
                row = rounds.setdefault(i, {})
                assert a not in row
                row[a] = int(r["ns"]) / 1e6
    n = 16 if name in ("wikidata", "text") else 12
    assert set(rounds) == set(range(1, n + 1))
    for row in rounds.values():
        assert set(row) == {0, 1, 2, 3}
        yield tuple(row[i] for i in range(4))


def prices(path):
    """Break-even budgets from B even where the immediate comparator is S."""
    print(
        "stop api input layout test limit required_saving_ms observed_saving_ms headroom_ms".replace(
            " ", "\t"
        )
    )
    for layout in ("default", "jcc"):
        for stop, api, name, control, arm, limit in [
            (59, "read", "text", 0, 2, 1.005),
            (59, "read", "runs", 0, 2, 1.015),
            (59, "read", "runs", 0, 3, 1.015),
            (59, "read", "onebyte", 0, 3, 1.015),
            (243, "read", "wikidata", 1, 3, 0.97),
            (243, "decode", "wikidata", 1, 3, 0.97),
        ]:
            groups = list(pairs(path, api, name, layout))
            required = [g[control] - limit * g[0] for g in groups]
            observed = [g[control] - g[arm] for g in groups]
            room = [o - r for o, r in zip(observed, required, strict=True)]
            print(
                stop,
                api,
                name,
                layout,
                "BSRX"[arm] + "/" + "BSRX"[control],
                limit,
                *(f"{median(x):.4f}" for x in (required, observed, room)),
                sep="\t",
            )


if __name__ == "__main__":
    prices(Path(sys.argv[1]))
