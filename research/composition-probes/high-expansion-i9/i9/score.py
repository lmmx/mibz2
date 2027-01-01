"""Frozen verdict of bench-high-expansion-i9: wall time and peak RSS of two decoding calls.

`score.py EVIDENCE_DIR PIN` reads one final cooperative attempt: six paired arms at 1 and 10
threads over eight files, 60 rounds in 5 balanced 12-round cycles (df = 4). It judges
`decode_parallel` in both code layouts (`whole`) and `BzReader::parallel` through `Read` in the
default layout (`stream`), against 0.5.42.

LOSS (PERFORMANCE-POLICY.md section 2) is any of:
- a wikidata cell slower beyond noise;
- a text loss, in either call, outside the envelope of bench/primary_tradeoff.py;
- another file slower beyond noise by more than 5%;
- peak RSS that grows by more than 10% in any cell.

PASS needs no LOSS and both mechanisms working where they are meant to:
- one worker: wikidata@1T whole at most 0.95, its pooled 95% interval below 1, and below 1 in
  each layout;
- expansion: onebyte and runs, stream, at 1 and 10 threads, each with its interval below 1.
STOP otherwise. A secondary loss from 1.5% to 5% beyond noise is a note. Growth is the larger of
the ratios of the two arms' medians and of their maxima.
"""

import json
import math
from pathlib import Path
from statistics import fmean, median, stdev
import sys

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "bench"))
import coop_measure as measure
import cooperative as coop
import primary_tradeoff
from release_preflight import RSS_FREE_MAX

PLAN = ROOT / "bench/cooperative/bench-high-expansion-i9.json"
OUTPUT = {
    "wikidata": "a8830caee5c511a6",
    "text": "fc777964fd9417b8",
    "text-256k": "1d2b3885706da3af",
    "runs": "2327458fba6bc7db",
    "onebyte": "1aa4610b00f53f56",
    "pattern-gen": "7a63ce698ad422c9",
    "records": "077c6c54f38afda7",
    "random": "bb2c86aa2b3fdab2",
}
LAYOUTS = {"whole": "DJ", "stream": "D"}
ARMS = (
    "stock-whole-D",
    "cand-whole-D",
    "stock-whole-J",
    "cand-whole-J",
    "stock-stream-D",
    "cand-stream-D",
)
THREADS = (1, 10)
CYCLE = 12  # rounds in which each of the six arms takes every position forward and reversed
CYCLES = 5
T95 = 2.776445  # Student's t, 97.5%, 4 degrees of freedom
ONE_WORKER = ("wikidata", 1, "whole")
ONE_WORKER_MAX = 0.95
EXPANSION = [(s, t, "stream") for s in ("onebyte", "runs") for t in THREADS]
SMALL = 1.015
MOST = 1.05


def interval(logs):
    """Geometric mean of paired ratios and its 95% t interval over whole balanced cycles."""
    if len(logs) != CYCLES * CYCLE:
        raise ValueError(f"{len(logs)} rounds, not {CYCLES} cycles of {CYCLE}")
    cycles = [fmean(logs[i : i + CYCLE]) for i in range(0, len(logs), CYCLE)]
    mid, half = fmean(cycles), T95 * stdev(cycles) / math.sqrt(len(cycles))
    return [math.exp(mid), math.exp(mid - half), math.exp(mid + half)]


def table(plan, batches):
    """{(file stem, threads, arm): samples in round order}, every sample validated."""
    batches = list(batches)
    if not all((b.get("machine") or {}).get(k) for b in batches for k in measure.ALWAYS_EQUAL):
        raise ValueError("a batch without its machine record")
    cells = {}
    for s in measure.verify_grid(plan, batches):
        stem = Path(s["file"]).stem
        if s["hash"] != OUTPUT[stem] or s["termination"] != "success" or s["err"]:
            raise ValueError(f"wrong output or termination: {s}")
        for key in ("wall", "cpu"):
            v = s.get(key)
            if type(v) not in (int, float) or not math.isfinite(v) or v <= 0:
                raise ValueError(f"missing or impossible {key}: {s}")
        if type(s["rss_kb"]) is not int or s["rss_kb"] <= 0:
            raise ValueError(f"missing RSS: {s}")
        cells.setdefault((stem, s["threads"], s["arm"].split("@")[0]), []).append(s)
    return cells


def compare(cells, stem, threads, way):
    """Candidate over 0.5.42 in each layout and pooled, of the reader `way`."""
    logs = {}
    for x in LAYOUTS[way]:
        a, b = (cells[stem, threads, f"{kind}-{way}-{x}"] for kind in ("stock", "cand"))
        if [s["round"] for s in a] != [s["round"] for s in b]:
            raise ValueError("unpaired rounds")
        logs[x] = [math.log(q["wall"] / p["wall"]) for p, q in zip(a, b)]
    return {
        **{x: interval(v) for x, v in logs.items()},
        "pooled": interval([fmean(v) for v in zip(*logs.values())]),
    }


def memory(cells, stem, threads, way):
    """Peak RSS growth: the worse of the medians' and the maxima's ratios, and the medians in MiB."""

    def rss(kind, f):
        arms = (f"{kind}-{way}-{x}" for x in LAYOUTS[way])
        return f(s["rss_kb"] for a in arms for s in cells[stem, threads, a]) / 1024.0

    return {
        "ratio": max(rss("cand", f) / rss("stock", f) for f in (median, max)),
        "stock_mib": rss("stock", median),
        "cand_mib": rss("cand", median),
    }


def score(plan, batches):
    """Verdict, its reasons and every cell."""
    cells = table(plan, batches)
    stems = [Path(f).stem for f in plan["measure"]["files"]]
    if sorted(stems) != sorted(OUTPUT):
        raise ValueError("a registered input is not scored")
    keys = [(s, t, w) for s in stems for t in THREADS for w in LAYOUTS]
    wall = {k: compare(cells, *k) for k in keys}
    mem = {k: memory(cells, *k) for k in keys}

    losses, notes = [], []
    for way in LAYOUTS:
        primary = [
            dict(zip(("corpus", "threads", "point", "lo", "hi"), (s, t, *c["pooled"])))
            for (s, t, w), c in wall.items()
            if w == way and s in ("wikidata", "text")
        ]
        status, lines = primary_tradeoff.assess(primary)
        (losses if status == "owner" else notes).extend(f"{way}: {x}" for x in lines)
    for (s, t, w), c in wall.items():
        ratio, low, _ = c["pooled"]
        if s in ("wikidata", "text") or low <= 1:
            continue
        if ratio > SMALL:
            (losses if ratio > MOST else notes).append(f"{s}@{t}T {w} wall {ratio:.4f}")
    for (s, t, w), m in mem.items():
        if m["ratio"] > RSS_FREE_MAX:
            losses.append(f"{s}@{t}T {w} peak RSS {m['ratio']:.3f}x")

    one = wall[ONE_WORKER]
    missing = []
    if not (one["pooled"][0] <= ONE_WORKER_MAX and one["pooled"][2] < 1) or max(
        one["D"][0], one["J"][0]
    ) >= 1:
        missing.append("wikidata@1T whole")
    missing += [f"{s}@{t}T {w}" for s, t, w in EXPANSION if wall[s, t, w]["pooled"][2] >= 1]

    def medians(field, scale):
        return {
            f"{s}@{t}T {a}": round(scale * median(r[field] for r in v), 3)
            for (s, t, a), v in cells.items()
        }

    return {
        "verdict": "LOSS" if losses else "STOP" if missing else "PASS",
        "losses": losses,
        "gains_missing": missing,
        "notes": notes,
        "wall_ratio": {f"{s}@{t}T {w}": c for (s, t, w), c in wall.items()},
        "peak_rss": {f"{s}@{t}T {w}": m for (s, t, w), m in mem.items()},
        "wall_ms": medians("wall", 1000.0),
        "cpu_ms": medians("cpu", 1000.0),
    }


def readback(path, pin):
    """Score the final evidence of this registration at `pin`, and of nothing else."""
    plan = json.loads(PLAN.read_bytes())
    digest = coop.registration_digest(plan)
    identity, report, kept = (
        json.loads((path / f"{n}.json").read_bytes()) for n in ("identity", "completeness", "plan")
    )
    if (
        kept != plan
        or report["completeness"] != "final"
        or report["registration"] != digest
        or identity["registration"] != digest
        or identity["pin"] != pin
    ):
        raise ValueError("not the final evidence of this registration at this pin")
    return score(plan, coop.verify(path, plan, identity))


if __name__ == "__main__":
    print(json.dumps(readback(Path(sys.argv[1]), sys.argv[2]), indent=1))
