"""The frozen rule of README.md: `score.py EVIDENCE_DIR PIN` reads one final attempt.

A partial grid, a wrong output, a missing span or a different pin is refused, not scored.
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

PLAN = ROOT / "bench/cooperative/bench-strip-constructor-lb64-i9.json"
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
KINDS = ("stock", "h81", "b2v9", "lb64")
PAIRS = (("h81", "stock"), ("b2v9", "stock"), ("lb64", "stock"), ("lb64", "b2v9"), ("b2v9", "h81"))
CYCLE = 8  # rounds in which each of the eight arms takes each position once
CYCLES = 16
T95 = 2.131450  # Student's t, 97.5%, 15 degrees of freedom: sixteen cycles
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

    out = {k: verdict(k, "stock") for k in ("h81", "b2v9")}
    out["lb64"] = verdict("lb64", "stock", "b2v9")
    passed = [k for k in ("b2v9", "h81") if out[k]["verdict"] == "PASS"]
    ratio, low, _ = rows[X4, "b2v9", "h81"]["pooled"]
    if len(passed) == 2:
        # LB64 is measured on b2v9 alone, so with LB64 in only a resolved lead moves to H81
        h81 = low > 1 if out["lb64"]["verdict"] == "PASS" else ratio > 1
        passed = ["h81"] if h81 else ["b2v9"]
    out["constructor"] = passed[0] if passed else None
    if out["lb64"]["verdict"] == "PASS" and out["constructor"] != "b2v9":
        # it passed on a constructor that does not ship: nothing goes forward from this run
        out["lb64"]["verdict"] = "WAITS"
    return {
        "verdicts": out,
        "h06_lb64_over_b2v9": rows["wikidata-h06", "lb64", "b2v9"],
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
