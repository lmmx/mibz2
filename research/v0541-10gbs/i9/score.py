"""Frozen decision rule for bench-v0541-c4-i9: `score.py EVIDENCE_DIR PIN` reads one final attempt.

`verdict` is the registered rule's. `forecast_rule` is what the earlier and stricter rule in
FORECASTS.md section 5.3, frozen before C4 was written, says of the same samples. It is reported
beside the verdict and does not change it.

A partial grid, a wrong output hash, a missing span, a missing machine record, or a mismatched pin
is refused, not scored.
"""

import json
import math
from pathlib import Path
from statistics import fmean, median, stdev
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "bench"))
import coop_measure as measure
import cooperative as coop

PLAN = ROOT / "bench/cooperative/bench-v0541-c4-i9.json"
X4 = "wikidata-x4"
# ab's FNV-1a hash of each file's decoded bytes
OUTPUT = {
    X4: "0bb184f44d120804",
    "wikidata": "a8830caee5c511a6",
    "wikidata-h06": "8016454411cca984",
    "text": "fc777964fd9417b8",
    "runs": "2327458fba6bc7db",
    "pattern": "ef99ff17b498f7af",
    "records": "077c6c54f38afda7",
    "random": "bb2c86aa2b3fdab2",
    "onebyte": "1aa4610b00f53f56",
}
WIKIDATA_GUARDS = ("wikidata", "wikidata-h06")
OTHER_GUARDS = ("text", "runs", "pattern", "records", "random", "onebyte")
KINDS = ("stock", "c4")
CYCLE = (
    8  # rounds in which each of the four arms takes every position once forward and once reversed
)
CYCLES = 16
T95 = 2.131450  # Student's t, 97.5%, 15 degrees of freedom: sixteen balanced cycles
RSS_MOST = 1.05
SECONDARY_MOST = 1.015  # docs/team/PERFORMANCE-POLICY.md delegated envelope


def interval(logs):
    """The geometric mean of paired ratios and its 95% interval over whole balanced cycles."""
    if len(logs) != CYCLES * CYCLE:
        raise ValueError(f"{len(logs)} rounds, not {CYCLES} cycles of {CYCLE}")
    cycles = [fmean(logs[i : i + CYCLE]) for i in range(0, len(logs), CYCLE)]
    mid, half = fmean(cycles), T95 * stdev(cycles) / math.sqrt(len(cycles))
    return [math.exp(mid), math.exp(mid - half), math.exp(mid + half)]


def table(plan, batches):
    """{(file stem, arm): its samples in round order}, every sample validated."""
    batches = list(batches)
    if not all((b.get("machine") or {}).get(k) for b in batches for k in measure.ALWAYS_EQUAL):
        raise ValueError("a batch without its machine record")
    cells = {}
    for s in measure.verify_grid(plan, batches):
        stem = Path(s["file"]).stem
        if s["hash"] != OUTPUT[stem] or s["termination"] != "success" or s["err"]:
            raise ValueError(f"wrong output or termination: {s}")
        spans = [s.get(k) for k in ("read_s", "api_s", "verify_s")]
        if not all(type(v) in (int, float) and 0 < v <= s["wall"] for v in spans):
            raise ValueError(f"missing or impossible span: {s}")
        if type(s["rss_kb"]) is not int or s["rss_kb"] <= 0:
            raise ValueError(f"missing RSS: {s}")
        cells.setdefault((stem, s["arm"].split("@")[0]), []).append(s)
    return cells


def compare(cells, stem, new="c4", old="stock"):
    logs = {}
    for layout in "DJ":
        a, b = cells[stem, f"{old}-{layout}"], cells[stem, f"{new}-{layout}"]
        if [s["round"] for s in a] != [s["round"] for s in b]:
            raise ValueError("unpaired rounds")
        logs[layout] = [math.log(y["api_s"] / x["api_s"]) for x, y in zip(a, b)]

    def rss(kind):
        return max(s["rss_kb"] for x in "DJ" for s in cells[stem, f"{kind}-{x}"])

    return {
        **{x: interval(v) for x, v in logs.items()},
        "pooled": interval([fmean(v) for v in zip(*logs.values())]),
        "peak_rss": rss(new) / rss(old),
    }


def faster(c):
    return c["D"][0] < 1 and c["J"][0] < 1 and c["pooled"][2] < 1


def losses(rows, stem_list_wikidata=WIKIDATA_GUARDS, stem_list_other=OTHER_GUARDS):
    """The registered guards on which `c4` loses to `stock`."""
    out = []
    for stem in stem_list_wikidata:
        if rows[stem]["pooled"][1] > 1:
            out.append(stem)
    for stem in stem_list_other:
        ratio, low, _ = rows[stem]["pooled"]
        if low > 1 and ratio > SECONDARY_MOST:
            out.append(stem)
    return out


def forecast_rule(rows):
    """FORECASTS.md section 5.3: SHIP, STOP, or NEITHER where it names no outcome."""
    x4 = rows[X4]
    if x4["D"][2] >= 1 or x4["J"][2] >= 1:
        return "STOP"
    breadth = all(rows[s]["pooled"][0] <= 1.02 for s in OTHER_GUARDS)
    clear = x4["D"][2] < 0.990 and x4["J"][2] < 0.990
    return "SHIP" if clear and rows["wikidata-h06"]["pooled"][0] < 1 and breadth else "NEITHER"


def score(plan, batches):
    cells = table(plan, batches)
    stems = [Path(f).stem for f in plan["measure"]["files"]]
    if sorted(stems) != sorted((X4, *WIKIDATA_GUARDS, *OTHER_GUARDS)):
        raise ValueError("a registered input is not scored")
    rows = {s: compare(cells, s, "c4", "stock") for s in stems}
    lost = losses(rows)
    heavy = [s for s in stems if rows[s]["peak_rss"] > RSS_MOST]
    if not faster(rows[X4]):
        verdict = "STOP"
    elif heavy or lost:
        verdict = "LOSS"
    else:
        verdict = "PASS"
    return {
        "verdict": verdict,
        "forecast_rule": forecast_rule(rows),
        "lost": lost,
        "heavy": heavy,
        "rows": rows,
        "x4_medians_s": {
            arm: round(median(s["api_s"] for s in cells[X4, arm]), 5)
            for arm in ("stock-D", "c4-D", "stock-J", "c4-J")
        },
    }


def readback(path, pin):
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
