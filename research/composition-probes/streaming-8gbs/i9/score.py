"""Frozen decision and proportionate trade-off scorer for bench-streaming-8gbs-i9.

`score.py EVIDENCE_DIR PIN` reads one final cooperative attempt on the ordinary public streaming
reader (`BzReader::parallel` via `std::io::Read`, `ab` arm `mibz2`) at unrestricted 10 threads.

A partial grid, a wrong output hash, a missing wall/last_byte_s/rss_kb, a missing machine record,
or a mismatched pin is refused, not scored.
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

PLAN = ROOT / "bench/cooperative/bench-streaming-8gbs-i9.json"
PRIMARY = "wikidata"
PRIMARY_BYTES = 209_700_196
TARGET_GBS = 8.0
# ab's FNV-1a hash of each registered file's decoded bytes
OUTPUT = {
    "wikidata": "a8830caee5c511a6",
    "wikidata-x4": "0bb184f44d120804",
    "wikidata-h06": "8016454411cca984",
    "text": "fc777964fd9417b8",
    "runs": "2327458fba6bc7db",
    "pattern": "ef99ff17b498f7af",
    "records": "077c6c54f38afda7",
    "random": "bb2c86aa2b3fdab2",
    "onebyte": "1aa4610b00f53f56",
}
WIKIDATA_GUARDS = ("wikidata-x4", "wikidata-h06")
OTHER_GUARDS = ("text", "runs", "pattern", "records", "random", "onebyte")
KINDS = ("stock", "cand")
CYCLE = 8  # rounds in which each of the four arms takes every position once forward and once reversed
CYCLES = 16
T95 = 2.131450  # Student's t, 97.5%, 15 degrees of freedom: sixteen balanced cycles

# Proportionate trade-off thresholds (not rigid small-regression vetoes):
# - Minor secondary variance (<= 3.0% pooled wall ratio) is annotated as proportionate when the
#   primary Wikidata objective delivers a substantial win (>= 15% wall reduction).
# - Material secondary regression (> 5.0% beyond 95% CI) or material RSS growth (> 1.10x) triggers
#   REVIEW/LOSS for owner judgment.
SECONDARY_PROPORTIONATE = 1.030
SECONDARY_MATERIAL = 1.050
RSS_PROPORTIONATE = 1.05
RSS_MATERIAL = 1.10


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
        wall = s.get("wall")
        if type(wall) not in (int, float) or not math.isfinite(wall) or wall <= 0:
            raise ValueError(f"missing or impossible wall: {s}")
        cpu = s.get("cpu")
        if type(cpu) not in (int, float) or not math.isfinite(cpu) or cpu <= 0:
            raise ValueError(f"missing or impossible cpu: {s}")
        last_byte = s.get("last_byte_s")
        if last_byte is not None and (
            type(last_byte) not in (int, float)
            or not math.isfinite(last_byte)
            or not (0 < last_byte <= wall + 1e-6)
        ):
            raise ValueError(f"impossible last_byte_s: {s}")
        if type(s["rss_kb"]) is not int or s["rss_kb"] <= 0:
            raise ValueError(f"missing RSS: {s}")
        cells.setdefault((stem, s["arm"].split("@")[0]), []).append(s)
    return cells


def compare(cells, stem, new="cand", old="stock"):
    logs = {}
    for layout in "DJ":
        a, b = cells[stem, f"{old}-{layout}"], cells[stem, f"{new}-{layout}"]
        if [s["round"] for s in a] != [s["round"] for s in b]:
            raise ValueError("unpaired rounds")
        logs[layout] = [math.log(y["wall"] / x["wall"]) for x, y in zip(a, b)]

    def rss(kind):
        return max(s["rss_kb"] for x in "DJ" for s in cells[stem, f"{kind}-{x}"])

    def cpu_med(kind):
        return median(s["cpu"] for x in "DJ" for s in cells[stem, f"{kind}-{x}"])

    return {
        **{x: interval(v) for x, v in logs.items()},
        "pooled": interval([fmean(v) for v in zip(*logs.values())]),
        "peak_rss": rss(new) / rss(old),
        "cpu_ratio": round(cpu_med(new) / cpu_med(old), 4),
    }


def faster(c):
    return c["D"][0] < 1 and c["J"][0] < 1 and c["pooled"][2] < 1


def score(plan, batches):
    cells = table(plan, batches)
    stems = [Path(f).stem for f in plan["measure"]["files"]]
    if sorted(stems) != sorted((PRIMARY, *WIKIDATA_GUARDS, *OTHER_GUARDS)):
        raise ValueError("a registered input is not scored")
    rows = {s: compare(cells, s, "cand", "stock") for s in stems}

    primary_row = rows[PRIMARY]
    primary_gain = 1.0 - primary_row["pooled"][0]

    wikidata_losses = [s for s in WIKIDATA_GUARDS if rows[s]["pooled"][1] > 1.0]
    material_secondary = []
    proportionate_notes = []
    for s in OTHER_GUARDS:
        ratio, low, _ = rows[s]["pooled"]
        if low > 1.0 and ratio > SECONDARY_MATERIAL:
            material_secondary.append(s)
        elif low > 1.0 and ratio > SECONDARY_PROPORTIONATE:
            if primary_gain >= 0.15:
                proportionate_notes.append(f"{s} wall {ratio:.4f} (trade-off vs {primary_gain*100:.1f}% Wikidata gain)")
            else:
                material_secondary.append(s)

    material_rss = [s for s in stems if rows[s]["peak_rss"] > RSS_MATERIAL]
    minor_rss = [
        f"{s} rss {rows[s]['peak_rss']:.4f}"
        for s in stems
        if RSS_PROPORTIONATE < rows[s]["peak_rss"] <= RSS_MATERIAL
    ]
    if minor_rss and primary_gain < 0.15:
        material_rss.extend(s for s in stems if RSS_PROPORTIONATE < rows[s]["peak_rss"] <= RSS_MATERIAL)
    else:
        proportionate_notes.extend(minor_rss)

    if not faster(primary_row):
        verdict = "STOP"
    elif wikidata_losses or material_secondary or material_rss:
        verdict = "LOSS"
    else:
        verdict = "PASS"

    wall_ms = {
        f"{s} {k}-{x}": round(1000.0 * median(r["wall"] for r in cells[s, f"{k}-{x}"]), 3)
        for s in stems
        for k in KINDS
        for x in "DJ"
    }
    cpu_ms = {
        f"{s} {k}-{x}": round(1000.0 * median(r["cpu"] for r in cells[s, f"{k}-{x}"]), 3)
        for s in stems
        for k in KINDS
        for x in "DJ"
    }
    cpu_occupancy = {
        f"{s} {k}-{x}": round(median(r["cpu"] / r["wall"] for r in cells[s, f"{k}-{x}"]), 3)
        for s in stems
        for k in KINDS
        for x in "DJ"
    }
    drop_ms = {
        f"{s} {k}-{x}": round(
            1000.0 * median(r["wall"] - (r.get("last_byte_s") or r["wall"]) for r in cells[s, f"{k}-{x}"]),
            3,
        )
        for s in stems
        for k in KINDS
        for x in "DJ"
    }
    primary_gbs = {
        f"{k}-{x}": round(PRIMARY_BYTES / 1e9 / median(r["wall"] for r in cells[PRIMARY, f"{k}-{x}"]), 3)
        for k in KINDS
        for x in "DJ"
    }
    return {
        "verdict": verdict,
        "reached_8gbs": primary_gbs["cand-D"] >= TARGET_GBS and primary_gbs["cand-J"] >= TARGET_GBS,
        "primary_wikidata_gbs": primary_gbs,
        "wikidata_losses": wikidata_losses,
        "material_secondary_losses": material_secondary,
        "material_memory_losses": material_rss,
        "proportionate_notes": proportionate_notes,
        "wall_ms": wall_ms,
        "drop_ms": drop_ms,
        "cpu_ms": cpu_ms,
        "cpu_occupancy": cpu_occupancy,
        "ratios": {f"{s} cand/stock": c for s, c in rows.items()},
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
