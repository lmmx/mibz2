"""The frozen readings of README.md: `score.py gap|lifecycle EVIDENCE_DIR PIN` reads one final
attempt. A partial grid, a wrong output, a missing span or another pin is refused, not scored.
"""
from itertools import permutations, product
import json
import math
from pathlib import Path
from statistics import fmean, median, stdev
import sys

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "bench"))
import coop_measure as measure
import cooperative as coop

PLANS = {
    "gap": ROOT / "bench/cooperative/bench-inmem-lent-gap-i9.json",
    "lifecycle": ROOT / "bench/cooperative/bench-inmem-lifecycle-i9.json",
}
X4 = "wikidata-x4"
# ab's hash of each file's decoded bytes
OUTPUT = {
    X4: "0bb184f44d120804",
    "wikidata": "a8830caee5c511a6",
    "text": "fc777964fd9417b8",
    "runs": "2327458fba6bc7db",
    "pattern": "ef99ff17b498f7af",
    "records": "077c6c54f38afda7",
    "random": "bb2c86aa2b3fdab2",
    "onebyte": "1aa4610b00f53f56",
}
CYCLE = 6  # rounds in which each of the lifecycle run's six arms takes each position once
T95 = {7: 2.364624, 45: 2.014103}  # Student's t, 97.5%
# ... and at 1 - 0.025/8: eight Wikidata cells are tested for a loss, so each takes an eighth
T_WIKIDATA = 3.855226
RSS_MOST, RSS_KIB = 1.05, 4096  # a loss is above both
SECONDARY_MOST = 1.015  # docs/team/PERFORMANCE-POLICY.md, section 2

# The History cell and #3789's differ in four things on one source: (name, #3789's, History's)
FACTORS = (("api", "internal", "public"), ("consumer", "ends", "hash"),
           ("state", "warm", "fresh"), ("cpus", "all", "core"))
LOW, HIGH = (tuple(f[i] for f in FACTORS) for i in (1, 2))
HISTORICAL = {"history_ms": 108.072, "rank_ms": 94.494, "gap_ms": 13.578}


def table(plan, batches):
    """{(file stem, threads, arm): its samples in round order}, every one of them checked."""
    batches = list(batches)
    # (`verify_grid` compares these between batches; absent from all of them, they would agree)
    if not all((b.get("machine") or {}).get(k) for b in batches for k in measure.ALWAYS_EQUAL):
        raise ValueError("a batch without its machine record")
    cells = {}
    for s in measure.verify_grid(plan, batches):
        stem, arm = Path(s["file"]).stem, s["arm"].split("@")[0]
        if s["hash"] != OUTPUT[stem] or s["termination"] != "success" or s["err"]:
            raise ValueError(f"wrong output or termination: {s}")
        if arm.startswith("history"):
            # ab marks when the input was read and when the last byte came
            s = {**s, "api_s": s["last_byte_s"] - s["read_s"]}
        if not (type(s.get("api_s")) in (int, float) and 0 < s["api_s"] <= s["wall"]):
            raise ValueError(f"missing or impossible span: {s}")
        if type(s["rss_kb"]) is not int or s["rss_kb"] <= 0:
            raise ValueError(f"missing RSS: {s}")
        cells.setdefault((stem, s["threads"], arm), []).append(s)
    return cells


def interval(xs, t=None):
    mid, half = fmean(xs), (t or T95[len(xs) - 1]) * stdev(xs) / math.sqrt(len(xs))
    return [mid, mid - half, mid + half]


def gap(plan, batches):
    """Where History's 108.07 ms and #3789's 94.49 ms part, measured side by side, in ms."""
    cells = table(plan, batches)
    ms = {arm: [1000 * s["api_s"] for s in v] for (_, _, arm), v in cells.items()}
    rounds = range(len(ms["history"]))

    def cell(source, levels):
        return ms[".".join((f"{source}-D", *levels))]

    def diff(a, b):
        return [a[r] - b[r] for r in rounds]

    def share(k):
        """Factor k's Shapley share of High - Low on 0.5.38: its step averaged over every order
        in which the four can be changed. The four shares add up exactly."""
        out = [0.0] * len(rounds)
        orders = list(permutations(range(len(FACTORS))))
        for order in orders:
            at = list(LOW)
            for j in order:
                before = tuple(at)
                at[j] = HIGH[j]
                if j == k:
                    step = diff(cell("v38", tuple(at)), cell("v38", before))
                    out = [o + s / len(orders) for o, s in zip(out, step)]
        return out

    parts = {"decoder source, at #3789's cell": diff(cell("v38", LOW), cell("rank", LOW))}
    parts |= {name: share(k) for k, (name, *_) in enumerate(FACTORS)}
    parts["harness at History's end"] = diff(ms["history"], cell("v38", HIGH))
    parts["harness at #3789's end"] = diff(cell("rank", LOW), ms["clock"])
    parts["starting from idle CPUs, at History's end"] = diff(ms["history-idle"], ms["history"])
    whole = diff(ms["history-idle"], ms["clock"])
    assert all(abs(sum(p[r] for p in parts.values()) - whole[r]) < 1e-6 for r in rounds)
    measured = interval(whole)
    lent = {}
    for sink, state, cpus in product(*((f[1], f[2]) for f in FACTORS[1:])):
        lent[f"{sink} {state} {cpus}"] = interval(
            diff(cell("v38", ("public", sink, state, cpus)), cell("v38", ("internal", sink, state, cpus))))
    return {
        "historical": HISTORICAL,
        "measured_gap_ms": measured,
        # (what the two old runs differed by beyond this is between their sessions: not explained)
        "not_reproduced_ms": HISTORICAL["gap_ms"] - measured[0],
        "reproduced": measured[1] - 2 <= HISTORICAL["gap_ms"] <= measured[2] + 2,
        "parts_ms": {k: {"ms": interval(v), "resolved": interval(v)[1] > 0 or interval(v)[2] < 0}
                     for k, v in parts.items()},
        "public_minus_internal_ms": lent,
        "decoder_source_at_historys_cell_ms": interval(diff(cell("v38", HIGH), cell("rank", HIGH))),
        "master_minus_0538_ms": {"decoder-only (#3789's cell)": interval(diff(cell("stock", LOW), cell("v38", LOW))),
                                 "full hash (History's cell)": interval(diff(cell("stock", HIGH), cell("v38", HIGH)))},
        "median_ms": {a: median(v) for a, v in ms.items()},
    }


def lifecycle(plan, batches):
    cells = table(plan, batches)
    rows = {}
    for stem, threads, sink in product(OUTPUT, plan["measure"]["threads"], ("ends", "hash")):
        logs, rss = {}, []
        for layout in "DJ" if sink == "ends" else "D":
            old, new = (cells[stem, threads, f"{k}-{layout}.public.{sink}.fresh.own"] for k in ("stock", "cand"))
            each = [math.log(b["api_s"] / a["api_s"]) for a, b in zip(old, new)]
            logs[layout] = [fmean(each[i:i + CYCLE]) for i in range(0, len(each), CYCLE)]
            rss.append([median(s["rss_kb"] for s in v) for v in (old, new)])
        both = [fmean(v) for v in zip(*logs.values())]
        rows[stem, threads, sink] = {
            **{x: [math.exp(v) for v in interval(vs)] for x, vs in logs.items()},
            "pooled": [math.exp(v) for v in interval(both)],
            "wikidata_low": math.exp(interval(both, T_WIKIDATA)[1]),
            "rss_kib": rss,
            "rss_lost": any(b > RSS_MOST * a and b - a > RSS_KIB for a, b in rss),
        }

    def faster(c):
        return c["D"][0] < 1 and c["J"][0] < 1 and c["pooled"][2] < 1

    lost, unresolved = [], []
    for (stem, threads, sink), c in rows.items():
        ratio, low, high = c["pooled"]
        slower = c["wikidata_low"] > 1 if stem.startswith("wikidata") else low > 1 and ratio > SECONDARY_MOST
        name = f"{stem} {threads}T {sink}"
        if slower or c["rss_lost"]:
            lost.append(name)
        # neither shown to lose nor shown to stay within 1.5%, or lost in one layout alone
        elif high > SECONDARY_MOST or any(c[x][1] > 1 for x in "DJ" if x in c):
            unresolved.append(name)
    won = [s for s in (X4, "wikidata") if faster(rows[s, 10, "ends"])]
    return {
        "verdict": "STOP" if not won else "LOSS" if lost else "PASS",
        "faster": won,
        "losses": lost,
        "unresolved": unresolved,
        "ratios": {f"{s} {t}T {k}": c for (s, t, k), c in rows.items()},
        "api_ms": {f"{s} {t}T {a}": 1000 * median(r["api_s"] for r in v) for (s, t, a), v in cells.items()},
    }


SCORES = {"gap": gap, "lifecycle": lifecycle}


def readback(which, path, pin):
    plan = json.loads(PLANS[which].read_bytes())
    digest = coop.registration_digest(plan)
    identity, report, kept = (json.loads((path / f"{n}.json").read_bytes())
                              for n in ("identity", "completeness", "plan"))
    if (kept != plan or report["completeness"] != "final" or report["registration"] != digest
            or identity["registration"] != digest or identity["pin"] != pin):
        raise ValueError("not the final evidence of this registration at this pin")
    return SCORES[which](plan, coop.verify(path, plan, identity))


if __name__ == "__main__":
    print(json.dumps(readback(sys.argv[1], Path(sys.argv[2]), sys.argv[3]), indent=1))
