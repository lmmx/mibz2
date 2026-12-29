"""Paired log-ratio intervals from results/*.tsv: `python3 -I score.py`."""

import math
import statistics as st
from pathlib import Path

RESULTS = Path(__file__).parent / "results"


def rows(path: Path) -> dict[str, list[dict[str, float]]]:
    """Each arm's rows, in round order."""
    lines = path.read_text().splitlines()
    names = lines[0].split("\t")[2:]
    arms: dict[str, list[dict[str, float]]] = {}
    for line in lines[1:]:
        _, arm, *values = line.split("\t")
        arms.setdefault(arm, []).append(dict(zip(names, map(float, values))))
    return arms


def ratio(a: list, b: list, key: str) -> str:
    """Geometric mean of paired ratios `a / b`, with a 95% interval."""
    logs = [math.log(x[key] / y[key]) for x, y in zip(a, b, strict=True)]
    mid, half = st.mean(logs), 2.05 * st.stdev(logs) / math.sqrt(len(logs))
    return f"{math.exp(mid):.3f} [{math.exp(mid - half):.3f}, {math.exp(mid + half):.3f}]"


for path in sorted(RESULTS.glob("routes-*.tsv")):
    a = rows(path)
    med = {k: st.median(r["call"] for r in v) for k, v in a.items()}
    print(path.stem, *(f"{k} {v:.1f} ms" for k, v in med.items()), sep="  ")
    print(
        "  fresh/kept",
        ratio(a["fresh"], a["kept"], "call"),
        " kept/fused",
        ratio(a["kept"], a["fused"], "call"),
    )
for path in sorted(RESULTS.glob("oracle-*.tsv")):
    a = rows(path)
    print(path.stem)
    for arm, r in a.items():
        meds = " ".join(f"{k} {st.median(x[k] for x in r):.1f}" for k in r[0])
        print(f"  arm {arm}: call {ratio(r, a['0'], 'call')}  {meds}")
