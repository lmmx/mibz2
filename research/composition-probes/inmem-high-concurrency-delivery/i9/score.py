"""Frozen verdict of bench-inmem-high-concurrency-i9: wall time and peak RSS of the in-memory reader.

`score.py EVIDENCE_DIR PIN` reads one final cooperative attempt: six paired arms at six thread
counts (2, 3, 10, 20 unpinned, plus 13 and 14 which child.sh runs as 3 and 4 threads pinned one a
core) over ten files, 60 rounds in 5 balanced 12-round cycles (df = 4). The counts cover all four
counts where `#4258` was qualified (2, 3, 13, 14) plus the primary 10-core high-concurrency
operating point (10) and full SMT concurrency (20). The verdict judges
`BzReader::parallel_in_memory` lent through `fill_buf` in both code layouts (`lent`, D and JCC32),
with the same reader through `Read` in the default layout (`read`) as a full-byte copy guard and
secondary consumer.

PASS needs:
- `wikidata-x4@10T lent`, `wikidata@10T lent`, and `wikidata-x4@20T lent` below 1 in both D and J
  and their pooled 95% intervals below 1;
- `wikidata-x4@10T read` pooled 95% interval below 1;
- and zero losses.
It is a STOP without that. A LOSS, whatever Wikidata gains, is any of:
- at high concurrency (10, 20): a Wikidata file (`wikidata` or `wikidata-x4`), lent or read,
  slower beyond noise;
- at `#4258`'s low counts (2, 3, 13, 14), where no gain is expected: a Wikidata file, lent or
  read, slower beyond noise by more than 1.5% (slower beyond noise within 1.5% is a note);
- any other file, lent or read, at any count, slower beyond noise by more than 3%;
- any other file slower beyond noise by more than 1.5% when `wikidata-x4@10T lent` is not at least
  5% faster beyond noise (when it is, the cell is a note);
- peak RSS, lent or read, that grows by more than 10% when `wikidata-x4@10T lent` is not at least
  5% faster beyond noise, or by more than 64 MiB (PERFORMANCE-POLICY.md section 2 rule 4);
- peak RSS that follows the input's length: `wikidata-x4` growing by more than 32 MiB beyond
  `wikidata`, or `json-x16` growing by more than 32 MiB.
Growth is the larger of the ratios (or differences) of the two arms' medians and of their maxima.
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
from release_preflight import RSS_FREE_MAX, RSS_TRADEOFF_MAX_MB, RSS_TRADEOFF_MIN_WALL_GAIN

PLAN = ROOT / "bench/cooperative/bench-inmem-high-concurrency-i9.json"
BYTES = {"wikidata": 209_700_196, "wikidata-x4": 838_800_784}
WIKIDATA = tuple(BYTES)
PRIMARY = "wikidata-x4"
PRIMARY_THREADS = 10
OUTPUT = {
    "wikidata": "a8830caee5c511a6",
    "wikidata-x4": "0bb184f44d120804",
    "text": "fc777964fd9417b8",
    "runs": "2327458fba6bc7db",
    "pattern": "ef99ff17b498f7af",
    "pattern-gen": "7a63ce698ad422c9",
    "json-x16": "d8ef34d5d1890120",
    "records": "077c6c54f38afda7",
    "random": "bb2c86aa2b3fdab2",
    "onebyte": "1aa4610b00f53f56",
}
LAYOUTS = {"lent": "DJ", "read": "D"}
ARMS = ("stock-lent-D", "cand-lent-D", "stock-lent-J", "cand-lent-J", "stock-read-D", "cand-read-D")
LOW_THREADS = (2, 3, 13, 14)
HIGH_THREADS = (10, 20)
THREADS = LOW_THREADS + HIGH_THREADS
CYCLE = 12  # rounds in which each of the six arms takes every position forward and reversed
CYCLES = 5
T95 = 2.776445  # Student's t, 97.5%, 4 degrees of freedom
SMALL = 1.015
MOST = 1.03
RSS_LENGTH_MAX_MB = 32.0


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
    """Candidate over its baseline in each layout and pooled, of the reader `way`."""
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
    """Peak RSS of both arms and its growth: the worse of the medians' and the maxima's."""

    def rss(kind, f):
        arms = (f"{kind}-{way}-{x}" for x in LAYOUTS[way])
        return f(s["rss_kb"] for a in arms for s in cells[stem, threads, a]) / 1024.0

    pairs = [(rss("stock", f), rss("cand", f)) for f in (median, max)]
    return {
        "ratio": max(c / s for s, c in pairs),
        "growth_mib": max(c - s for s, c in pairs),
        "stock_mib": [s for s, _ in pairs],
        "cand_mib": [c for _, c in pairs],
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

    primary = wall[PRIMARY, PRIMARY_THREADS, "lent"]
    lent_gains = [
        wall["wikidata-x4", 10, "lent"],
        wall["wikidata", 10, "lent"],
        wall["wikidata-x4", 20, "lent"],
    ]
    read_gain = wall["wikidata-x4", 10, "read"]
    faster = (
        all(c["D"][0] < 1 and c["J"][0] < 1 and c["pooled"][2] < 1 for c in lent_gains)
        and read_gain["pooled"][2] < 1
    )
    substantial = (
        primary["pooled"][2] < 1 and 1 - primary["pooled"][0] >= RSS_TRADEOFF_MIN_WALL_GAIN
    )

    losses, notes = [], []
    for (s, t, w), c in wall.items():
        ratio, low, _ = c["pooled"]
        if low <= 1:
            continue
        what = f"{s}@{t}T {w} wall {ratio:.4f}"
        if s in WIKIDATA:
            if t in HIGH_THREADS or ratio > SMALL:
                losses.append(what)
            else:
                notes.append(what)
        elif ratio > MOST or (ratio > SMALL and not substantial):
            losses.append(what)
        elif ratio > SMALL:
            notes.append(what)
    for (s, t, w), m in mem.items():
        what = f"{s}@{t}T {w} peak RSS {m['ratio']:.3f}x ({m['growth_mib']:+.1f} MiB)"
        if m["growth_mib"] > RSS_TRADEOFF_MAX_MB or (m["ratio"] > RSS_FREE_MAX and not substantial):
            losses.append(what)
        elif m["ratio"] > RSS_FREE_MAX:
            notes.append(what)
    for t in THREADS:
        for w in LAYOUTS:
            x1 = max(mem["wikidata", t, w]["growth_mib"], 0.0)
            for s, over in (("wikidata-x4", x1), ("json-x16", 0.0)):
                more = mem[s, t, w]["growth_mib"] - over
                if more > RSS_LENGTH_MAX_MB:
                    losses.append(f"{s}@{t}T {w} peak RSS follows the length: {more:+.1f} MiB")

    def medians(field, scale):
        return {
            f"{s}@{t}T {a}": round(scale * median(r[field] for r in v), 3)
            for (s, t, a), v in cells.items()
        }

    return {
        "verdict": "LOSS" if losses else "PASS" if faster else "STOP",
        "losses": losses,
        "notes": notes,
        "gbs": {
            f"{s}@{t}T {a}": round(n / 1e9 / median(r["wall"] for r in cells[s, t, a]), 3)
            for s, n in BYTES.items()
            for t in THREADS
            for a in ARMS
        },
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
