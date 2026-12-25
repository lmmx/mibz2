"""Offline description of the exploratory panel, for use only at the registered pin."""

import csv
import math
import random
from pathlib import Path
import statistics as st
import sys

from cells import ARMS, CELLS, N

SIZES = {
    "text": 48_968_936,
    "pattern": 100_400_000,
    "phase": 52_360_000,
    "wiki": 97_200_000,
    "wikidata": 209_700_196,
}


def layout():
    """Reconstruct every chronological call independently of the recorded observations."""
    gen = random.Random(154135)
    arms = list(ARMS)
    for name, w in CELLS:
        for i in range(N // 2):
            gen.shuffle(arms)
            for k, order in enumerate((arms, arms[::-1])):
                for j, a in enumerate(order):
                    yield name, w, str(2 * i + k), str(j), a
            arms.reverse()


def ratio(a, b):
    """Paired log-t interval on twelve fresh calls per arm."""
    d = [math.log(x / y) for x, y in zip(a, b, strict=True)]
    z = st.mean(d)
    h = 2.200985 * st.stdev(d) / math.sqrt(N)
    return tuple(math.exp(v) for v in [z, z - h, z + h])


def main(path):
    """Verify the physical grid and report all cells."""
    if not __debug__:
        raise ValueError("enable Python assertions for replay")
    with path.open() as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    assert len(rows) == len(CELLS) * N * len(ARMS)
    for row, expected in zip(rows, layout(), strict=True):
        assert tuple(row[k] for k in ("input", "request", "round", "position", "arm")) == expected
        assert int(row["bytes"]) == SIZES[row["input"]]
        assert all(int(row[k]) > 0 for k in ("ticks", "wall_ns", "faults", "rss_kib"))
    noise = []
    harm = []
    focus = {}
    print("label request workers arm, candidate / base [95%] base/arm medians ms, ms, KiB, faults")
    for label, w in CELLS:
        group = [r for r in rows if r["input"] == label and r["request"] == w]
        assert len(group) == 3 * N
        assert len({r["threads"] for r in group}) == 1 and len({r["bytes"] for r in group}) == 1
        threads = group[0]["threads"]
        assert threads == w[1:] if w.startswith("w") else 0 < int(threads) <= int(w)
        for i in range(N):
            sample = [r for r in group if int(r["round"]) == i]
            assert [int(r["position"]) for r in sample] == [0, 1, 2]
            arms = [r["arm"] for r in sample]
            assert set(arms) == set(ARMS)
            if i % 2:
                assert arms == prior[::-1]
            prior = arms
        for arm in ARMS[1:]:
            fields = []
            for key, scale in [("wall_ns", 1e-6), ("ticks", 10), ("rss_kib", 1), ("faults", 1)]:
                a, b = [[int(r[key]) for r in group if r["arm"] == k] for k in (arm, "base")]
                m, lo, hi = ratio(a, b)
                fields.append(
                    f"{key} {m:.4f} [{lo:.4f},{hi:.4f}] {st.median(b) * scale:.2f}/{st.median(a) * scale:.2f}"
                )
                if arm == "aa" and key in ("ticks", "wall_ns") and (lo > 1.05 or hi < 0.95):
                    noise.append((label, w, key))
                if arm == "strip":
                    if key == "wall_ns" and lo > 1:
                        harm.append((label, w))
                    if label == "text" and w == "w10":
                        focus[key] = (m, hi)
            print(label, w, threads, arm, *fields)
    gain = all(focus[k][0] <= 0.95 and focus[k][1] < 1 for k in ("wall_ns", "ticks"))
    memory = focus["rss_kib"][1] < 0.9
    if noise:
        transfer = "inconclusive A/A"
    elif any(label in {"text", "wikidata"} for label, _ in harm):
        transfer = "stop on primary wall"
    elif not (gain or memory):
        transfer = "stop without qualifying signal"
    elif harm:
        transfer = "assess secondary losses"
    else:
        transfer = "separate production comparison warranted"
    print(
        "exploratory only, no acceptance",
        "A/A",
        noise,
        "slower",
        harm,
        "text w10 joint",
        gain,
        "text w10 memory",
        memory,
        "disposition",
        transfer,
    )


if __name__ == "__main__":
    main(Path(sys.argv[1]))
