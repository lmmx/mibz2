"""Frozen reading of bench-sparse-open-long-i9: what the candidate costs, and gains, on long files.

`score.py EVIDENCE_DIR PIN` reads one final cooperative attempt at 10 threads, default code layout:
0.5.43 (`stock`) against PR #4250's source (`cand`) through `BzReader::parallel`, over Wikidata x4,
`text` joined 100 and 400 times, and `records` and `random` joined 100 and 200 times. Wall and CPU
time come from `stock-D` and `cand-D` in 4 balanced 8-round cycles (32 paired rounds, df = 3).
`stock-pause-D` and `cand-pause-D` sleep 3 ms after each read, in the first 4 rounds, and are read
for peak RSS alone.

This run does not re-judge bench-sparse-open-stream-i9, whose PASS stands. It answers what that run did
not measure, and it has three answers.

LOSS, any of:
- Wikidata x4 or a `text` file slower beyond noise (95% interval above 1);
- a `records` or `random` file more than 3% slower beyond noise;
- peak RSS up by more than 10% and more than 64 MiB on a file, paused or not, that is not at least 5%
  faster beyond noise: memory spent with nothing to show for it on that file;
- peak RSS up by more than 160 MiB on any file;
- peak RSS growth on a kind's longer file above that on its shorter one, paused or not, by more than
  32 MiB for `text` (2.4 GB more output) or 48 MiB for `records` and `random` (240 and 200 MB more):
  growth that follows the input's length. `text` is the strict test; the other two are weaker, because
  the run has no time for files as long.
COSTS, where nothing above holds, any of:
- peak RSS up by more than 10% and more than 64 MiB (PERFORMANCE-POLICY.md section 2 rule 4);
- a file whose CPU time rises beyond noise and whose wall reduction, at the conservative end of its
  interval, is less than 1.5 times the CPU increase at its conservative end. Section 2d says "clearly
  exceeds" and gives no number; 1.5 is this run's reading of it;
- Wikidata x4 not at least 5% faster beyond noise, which both rules lean on.
  The owner decides. The verdict never becomes an acceptance by itself.
CLEAR otherwise: every cost on long files is inside the policy's rules.

Growth is the larger of the medians' and of the maxima's difference.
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

PLAN = ROOT / "bench/cooperative/bench-sparse-open-long-i9.json"
PRIMARY = "wikidata-x4"
LENGTHS = {"text": (100, 400), "records": (100, 200), "random": (100, 200)}
OUTPUT = {
    "wikidata-x4": "0bb184f44d120804",
    "text-x100": "7189320184c91dfe",
    "text-x400": "b4976ea0b8b39b1e",
    "records-x100": "d5f0f0e8c13f0017",
    "records-x200": "5b657587af1db00b",
    "random-x100": "47609962403fe347",
    "random-x200": "4439b86ccb18f405",
}
ARMS = ("stock-D", "cand-D", "stock-pause-D", "cand-pause-D")
THREADS = (10,)
CYCLE = 8  # rounds in which each of the four arms takes every position forward and reversed
CYCLES = 4
PAUSED_ROUNDS = 4
T95 = 3.182446  # Student's t, 97.5%, 3 degrees of freedom: four balanced cycles

SECONDARY_MAX = 1.030
PAYING = 0.95
RSS_FREE = 1.10
RSS_LINE_MIB = 64.0
RSS_MOST_MIB = 160.0
RSS_LENGTH_MIB = {"text": 32.0, "records": 48.0, "random": 48.0}
CLEARLY = 1.5


def interval(logs):
    """Geometric mean of paired ratios and its 95% t interval over whole balanced cycles."""
    if len(logs) != CYCLES * CYCLE:
        raise ValueError(f"{len(logs)} rounds, not {CYCLES} cycles of {CYCLE}")
    cycles = [fmean(logs[i : i + CYCLE]) for i in range(0, len(logs), CYCLE)]
    mid, half = fmean(cycles), T95 * stdev(cycles) / math.sqrt(len(cycles))
    return [math.exp(mid), math.exp(mid - half), math.exp(mid + half)]


def table(plan, batches):
    """{(file stem, arm): samples in round order}, every sample validated."""
    batches = list(batches)
    if not all((b.get("machine") or {}).get(k) for b in batches for k in measure.ALWAYS_EQUAL):
        raise ValueError("a batch without its machine record")
    cells = {}
    for s in measure.verify_grid(plan, batches):
        stem = Path(s["file"]).stem
        if s["hash"] != OUTPUT[stem] or s["termination"] != "success" or s["err"]:
            raise ValueError(f"wrong output or termination: {s}")
        for k in ("wall", "cpu"):
            if type(s.get(k)) not in (int, float) or not math.isfinite(s[k]) or s[k] <= 0:
                raise ValueError(f"missing or impossible {k}: {s}")
        if type(s["rss_kb"]) is not int or s["rss_kb"] <= 0:
            raise ValueError(f"missing RSS: {s}")
        cells.setdefault((stem, s["arm"].split("@")[0]), []).append(s)
    return cells


def ratio(cells, stem, field):
    """cand over stock, paired by round."""
    a, b = cells[stem, "stock-D"], cells[stem, "cand-D"]
    if [s["round"] for s in a] != [s["round"] for s in b]:
        raise ValueError("unpaired rounds")
    return interval([math.log(y[field] / x[field]) for x, y in zip(a, b)])


def growth(cells, stem, paused):
    """Peak RSS of both builds, and the worse growth of the medians' and the maxima's."""
    end = "pause-D" if paused else "D"
    rss = {k: [s["rss_kb"] / 1024 for s in cells[stem, f"{k}-{end}"]] for k in ("stock", "cand")}
    if paused and {len(v) for v in rss.values()} != {PAUSED_ROUNDS}:
        raise ValueError("not the registered paused rounds")
    pairs = [(f(rss["stock"]), f(rss["cand"])) for f in (median, max)]
    return {
        "ratio": max(c / s for s, c in pairs),
        "mib": max(c - s for s, c in pairs),
        "stock_median_max_mib": [s for s, _ in pairs],
        "cand_median_max_mib": [c for _, c in pairs],
    }


def score(plan, batches):
    cells = table(plan, batches)
    stems = [Path(f).stem for f in plan["measure"]["files"]]
    if stems != list(OUTPUT):
        raise ValueError("the files are not the registered ones, in order")
    wall = {s: ratio(cells, s, "wall") for s in stems}
    cpu = {s: ratio(cells, s, "cpu") for s in stems}
    rss = {(s, p): growth(cells, s, p) for s in stems for p in (False, True)}
    name = lambda s, p: s + (" paused" if p else "")
    losses, costs, weighed = [], [], {}

    for s in stems:
        w, c = wall[s], cpu[s]
        most = 1.0 if s == PRIMARY or s.startswith("text") else SECONDARY_MAX
        if w[1] > 1.0 and w[0] > most:
            losses.append(f"{s} wall {w[0]:.3f} [{w[1]:.3f}, {w[2]:.3f}]")
        less, more = 1.0 - w[2], c[2] - 1.0
        weighed[s] = {"wall_reduction": less, "cpu_increase": more, "met": not (c[1] > 1.0 and less < CLEARLY * more)}
        if not weighed[s]["met"]:
            costs.append(f"{s} CPU: {100 * less:.1f}% less wall for {100 * more:.1f}% more CPU, conservative ends")

    for (s, p), g in rss.items():
        what = f"{name(s, p)} peak RSS {g['ratio']:.3f}x ({g['mib']:+.1f} MiB)"
        pays = wall[s][0] <= PAYING and wall[s][2] < 1.0
        if g["mib"] > RSS_MOST_MIB:
            losses.append(f"{what}: above {RSS_MOST_MIB:.0f} MiB")
        elif g["mib"] > RSS_LINE_MIB and g["ratio"] > RSS_FREE:
            (costs if pays else losses).append(what if pays else f"{what}: the file is not 5% faster")
    for k, (short, long) in LENGTHS.items():
        for p in (False, True):
            a, b = (rss[f"{k}-x{n}", p]["mib"] for n in (short, long))
            if b - max(a, 0.0) > RSS_LENGTH_MIB[k]:
                losses.append(f"{name(k, p)} peak RSS growth rises {b - max(a, 0.0):.1f} MiB from x{short} to x{long}")
    w = wall[PRIMARY]
    if not (w[0] <= PAYING and w[2] < 1.0):
        costs.append(f"{PRIMARY} is not 5% faster beyond noise: {w[0]:.3f} [{w[1]:.3f}, {w[2]:.3f}]")

    med = lambda s, a, k, m: round(m * median(x[k] for x in cells[s, a]), 2)
    return {
        "verdict": "LOSS" if losses else "COSTS" if costs else "CLEAR",
        "losses": losses,
        "costs_for_the_owner": costs,
        "wall": wall,
        "cpu": cpu,
        "section_2d": weighed,
        "peak_rss": {name(s, p): g for (s, p), g in rss.items()},
        "wall_ms": {f"{s} {a}": med(s, a, "wall", 1e3) for s in stems for a in ARMS},
        "cpu_ms": {f"{s} {a}": med(s, a, "cpu", 1e3) for s in stems for a in ARMS},
    }


def readback(path, pin):
    plan = json.loads(PLAN.read_bytes())
    digest = coop.registration_digest(plan)
    identity, report, kept = (
        json.loads((path / f"{n}.json").read_bytes())
        for n in ("identity", "completeness", "plan")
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
