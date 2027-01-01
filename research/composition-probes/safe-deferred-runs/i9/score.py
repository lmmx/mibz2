"""Frozen verdict of bench-safe-runs-i9: wall time and peak RSS of the streaming reader.

`score.py EVIDENCE_DIR PIN` reads one final cooperative attempt: four paired arms (0.5.42 and the
candidate, each in both code layouts) at 1, 4 and 10 threads over ten files, 48 rounds in 6
balanced 8-round cycles (df = 5).

LOSS (PERFORMANCE-POLICY.md section 2) is any of:
- wikidata slower beyond noise, the two layouts pooled;
- a text loss outside the envelope of bench/primary_tradeoff.py, the two layouts pooled;
- another file slower beyond noise, pooled, by more than 10%, or by more than 5% unless wikidata is
  faster beyond noise at the same worker count by at least twice as much;
- peak RSS that grows by more than 64 MiB, or by more than 10% without a wikidata cell at least
  5% faster beyond noise.

PASS needs no LOSS, and onebyte and runs each at most 0.80 at 1, 4 and 10 threads, with every
pooled 95% interval below 1 and each layout below 1. STOP otherwise. A primary loss in one layout
that the pooled interval does not show is a note, and so is any other secondary loss above 1.5% beyond
noise, and RSS growth above 10%. Growth is the larger of the medians' and of
the maxima's.

PASS is not admission. No primary file is forecast to gain, and section 2 rule 1 asks for one: the
change then ships beside a change with a primary gain, or by the owner's decision.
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
from release_preflight import RSS_FREE_MAX, RSS_TRADEOFF_MAX_MB, RSS_TRADEOFF_MIN_WALL_GAIN

PLAN = ROOT / "bench/cooperative/bench-safe-runs-i9.json"
OUTPUT = {
    "wikidata": "a8830caee5c511a6",
    "text": "fc777964fd9417b8",
    "runs4k": "202916946b671bd7",
    "short40": "2a64217cddb3babd",
    "runs": "2327458fba6bc7db",
    "onebyte": "1aa4610b00f53f56",
    "pattern": "ef99ff17b498f7af",
    "pattern-gen": "7a63ce698ad422c9",
    "records": "077c6c54f38afda7",
    "random": "bb2c86aa2b3fdab2",
}
LAYOUTS = {"stream": "DJ"}
ARMS = ("stock-stream-D", "cand-stream-D", "stock-stream-J", "cand-stream-J")
THREADS = (1, 4, 10)
CYCLE = 8  # rounds in which each of the four arms takes every position forward and reversed
CYCLES = 6
T95 = 2.570582  # Student's t, 97.5%, 5 degrees of freedom
GAINS = [(s, t, "stream") for s in ("onebyte", "runs") for t in THREADS]
GAIN_MAX = 0.80
SMALL = 1.015
MOST = 1.05
NEVER = 1.10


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
    """Peak RSS growth, as a ratio and in MiB: the worse of the medians' and of the maxima's."""

    def rss(kind, f):
        arms = (f"{kind}-{way}-{x}" for x in LAYOUTS[way])
        return f(s["rss_kb"] for a in arms for s in cells[stem, threads, a]) / 1024.0

    pairs = [(rss("stock", f), rss("cand", f)) for f in (median, max)]
    return {
        "ratio": max(c / s for s, c in pairs),
        "growth_mib": max(c - s for s, c in pairs),
        "stock_mib": pairs[0][0],
        "cand_mib": pairs[0][1],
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
    for view in ("pooled", "D", "J"):
        primary = [
            dict(zip(("corpus", "threads", "point", "lo", "hi"), (s, t, *c[view])))
            for (s, t, _), c in wall.items()
            if s in ("wikidata", "text")
        ]
        status, lines = primary_tradeoff.assess(primary)
        lost = status == "owner" and view == "pooled"
        (losses if lost else notes).extend(f"{view}: {x}" for x in lines)
    for (s, t, _), c in wall.items():
        ratio, low, _ = c["pooled"]
        if s not in ("wikidata", "text") and low > 1 and ratio > SMALL:
            gain = wall["wikidata", t, "stream"]["pooled"]
            bought = gain[2] < 1 and 1 - gain[0] >= 2 * (ratio - 1)
            lost = ratio > NEVER or (ratio > MOST and not bought)
            (losses if lost else notes).append(f"{s}@{t}T wall {ratio:.4f}")
    substantial = any(
        c["pooled"][2] < 1 and 1 - c["pooled"][0] >= RSS_TRADEOFF_MIN_WALL_GAIN
        for (s, _, _), c in wall.items()
        if s == "wikidata"
    )
    for (s, t, _), m in mem.items():
        what = f"{s}@{t}T peak RSS {m['ratio']:.3f}x ({m['growth_mib']:+.1f} MiB)"
        if m["growth_mib"] > RSS_TRADEOFF_MAX_MB or (m["ratio"] > RSS_FREE_MAX and not substantial):
            losses.append(what)
        elif m["ratio"] > RSS_FREE_MAX:
            notes.append(what)

    missing = [
        f"{s}@{t}T"
        for s, t, w in GAINS
        for c in [wall[s, t, w]]
        if c["pooled"][0] > GAIN_MAX or c["pooled"][2] >= 1 or max(c["D"][0], c["J"][0]) >= 1
    ]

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
