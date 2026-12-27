"""The frozen rule of README.md: `score.py EVIDENCE_DIR PIN` reads one final attempt.

A partial grid, a wrong output, a missing span or a different pin is refused, not scored.
"""
import json
import math
from pathlib import Path
from statistics import fmean, median, stdev
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[4]
sys.path.insert(0, str(ROOT / "bench"))
import coop_measure as measure
import cooperative as coop

# (once registered: bench/cooperative/bench-joined-front-i9.json, the same bytes)
PLAN = HERE / "plan.json"
X4 = "wikidata-x4"
# ab's hash of each file's decoded bytes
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
KINDS = ("stock", "j1", "j")
PAIRS = (("j1", "stock"), ("j", "stock"), ("j", "j1"))
CYCLE = 6  # rounds in which each of the six arms takes each position once
CYCLES = 12
T95 = 2.200985  # Student's t, 97.5%, 11 degrees of freedom: twelve cycles
# J against stock on x4: at or above this, less than half of the modelled saving arrived (README.md, "What it says of the model")
HALF = 0.947
RSS_MOST = 1.05
SECONDARY_MOST = 1.015  # docs/team/PERFORMANCE-POLICY.md, section 2


def interval(logs):
    """The geometric mean of paired ratios and its 95% interval over whole cycles."""
    cycles = [fmean(logs[i:i + CYCLE]) for i in range(0, len(logs), CYCLE)]
    if len(logs) != CYCLES * CYCLE:
        raise ValueError(f"{len(logs)} rounds, not {CYCLES} cycles")
    mid, half = fmean(cycles), T95 * stdev(cycles) / math.sqrt(len(cycles))
    return [math.exp(mid), math.exp(mid - half), math.exp(mid + half)]


def table(plan, batches):
    """{(file stem, arm): its samples in round order}, every one of them checked."""
    batches = list(batches)
    # (`verify_grid` compares these between batches; absent from all of them, they would agree)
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


def compare(cells, stem, new, old):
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


def losses(rows, new, old):
    """The registered guards on which `new` loses to `old`."""
    out = []
    for stem in WIKIDATA_GUARDS:
        if rows[stem, new, old]["pooled"][1] > 1:
            out.append(stem)
    for stem in OTHER_GUARDS:
        ratio, low, _ = rows[stem, new, old]["pooled"]
        if low > 1 and ratio > SECONDARY_MOST:
            out.append(stem)
    return out


def score(plan, batches):
    cells = table(plan, batches)
    stems = [Path(f).stem for f in plan["measure"]["files"]]
    if sorted(stems) != sorted((X4, *WIKIDATA_GUARDS, *OTHER_GUARDS)):
        raise ValueError("a registered input is not scored")
    rows = {(s, a, b): compare(cells, s, a, b) for s in stems for a, b in PAIRS}

    def verdict(new, *olds):
        """PASS, LOSS (faster on x4, a guard or memory loses: Louis's decision) or STOP."""
        lost = {old: losses(rows, new, old) for old in olds}
        heavy = [s for s in stems for old in olds if rows[s, new, old]["peak_rss"] > RSS_MOST]
        if not all(faster(rows[X4, new, old]) for old in olds):
            return {"verdict": "STOP", "losses": lost, "memory": heavy}
        return {"verdict": "LOSS" if heavy or any(lost.values()) else "PASS", "losses": lost, "memory": heavy}

    out = {k: verdict(k, "stock") for k in ("j1", "j")}
    passed = [k for k in ("j1", "j") if out[k]["verdict"] == "PASS"]
    # The second lane brings the pairing of blocks and the larger assembly: it is taken only for a resolved gain
    if len(passed) == 2 and not faster(rows[X4, "j", "j1"]):
        passed = ["j1"]
    out["taken"] = passed[-1] if passed else None
    out["model"] = "carries" if rows[X4, "j", "stock"]["pooled"][0] < HALF else "less than half arrived"
    return {
        "verdicts": out,
        "api_ms": {f"{s} {k}-{x}": 1000 * median(r["api_s"] for r in cells[s, f"{k}-{x}"])
                   for s in stems for k in KINDS for x in "DJ"},
        "ratios": {f"{s} {a}/{b}": c for (s, a, b), c in rows.items()},
    }


def readback(path, pin):
    plan = json.loads(PLAN.read_bytes())
    digest = coop.registration_digest(plan)
    identity, report, kept = (json.loads((path / f"{n}.json").read_bytes())
                              for n in ("identity", "completeness", "plan"))
    if (kept != plan or report["completeness"] != "final" or report["registration"] != digest
            or identity["registration"] != digest or identity["pin"] != pin):
        raise ValueError("not the final evidence of this registration at this pin")
    return score(plan, coop.verify(path, plan, identity))


if __name__ == "__main__":
    print(json.dumps(readback(Path(sys.argv[1]), sys.argv[2]), indent=1))
