"""Compute paired unit deltas and the current flat-wire split. No candidate observations."""

from collections import defaultdict
import csv
from pathlib import Path
from statistics import median
import sys
import json

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from run import OUT, FLAGS, prices  # noqa: E402

sys.path.insert(0, str(HERE.parents[2] / "cost-map"))
from plan import CostPlanner  # noqa: E402


def records(p):
    """Read all fields of an integer TSV."""
    with (OUT / p).open() as f:
        return [{k: int(v) for k, v in row.items()} for row in csv.DictReader(f, delimiter="\t")]


def wire_fit(build):
    """Recover the interval share of total wire cost from the control alone."""
    rows = [r for r in records("counts.tsv") if r["m"]]
    t = defaultdict(list)
    for r in records(f"wire-control-{build}.tsv"):
        t[r["block"]].append(r["wire_ns"])
    assert list(t) == [r["block"] for r in rows[:117]]
    assert {len(v) for v in t.values()} == {11}
    pts = [(r["m"], r["clips"], median(t[r["block"]])) for r in rows[:117]]
    a = sum(m * m for m, c, y in pts)
    b = sum(m * c for m, c, y in pts)
    d = sum(c * c for m, c, y in pts)
    e = sum(m * y for m, c, y in pts)
    f = sum(c * y for m, c, y in pts)
    row = (d * e - b * f) / (a * d - b * b)
    clip = (a * f - b * e) / (a * d - b * b)
    avg = sum(y for m, c, y in pts) / len(pts)
    rmse = (sum((y - m * row - c * clip) ** 2 for m, c, y in pts) / len(pts)) ** 0.5
    r2 = 1 - len(pts) * rmse**2 / sum((y - avg) ** 2 for m, c, y in pts)
    rows_ns = sum(r["m"] for r in rows) * row
    clips_ns = sum(r["clips"] for r in rows) * clip
    return dict(
        n=117,
        ns_per_row=row,
        ns_per_clip=clip,
        r2_centred=r2,
        relative_rmse=rmse / avg,
        clip_share=clips_ns / (rows_ns + clips_ns),
    )


def fit(build):
    """Translate local times using the appropriate L1 or L2 dependency price."""
    p = CostPlanner(build)
    raw = prices(build)
    scales = [
        p.atlas_primitives[op]["ns_10t"] / raw[base]
        for op, base in [("rand_hop_l1_32k", "hop1"), ("rand_hop_l2_128k", "hop2")]
    ]
    ns = {k: v * scales[int(k in ("hop2", "walk2"))] for k, v in raw.items()}
    return dict(wire=wire_fit(build), local_ns=raw, ns=ns, scales=scales)


if __name__ == "__main__":
    info = {k: fit(k) for k in FLAGS}
    for k, v in info.items():
        print(k, v["wire"])
    (OUT / "units.json").write_text(json.dumps(info, indent=2, sort_keys=True) + "\n")
