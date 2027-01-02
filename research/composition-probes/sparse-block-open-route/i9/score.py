"""Frozen verdict of bench-sparse-open-stream-i9: wall time, text's last byte and peak RSS.

`score.py EVIDENCE_DIR PIN` reads one final cooperative attempt of six paired arms at 10 and 2
threads (`stock-D`, `cand-D`, `stock-J`, `cand-J`, `cand-lent-D`, `stock-inmem-D`) over nine files.
The verdict judges `BzReader::parallel` read through `std::io::Read`, `cand` against `stock`, in 5
balanced 12-round cycles (60 paired rounds, df = 4). `cand-lent-D` and `stock-inmem-D` are
diagnostics and never stand in for it.

The rules and limits are those #4233 was judged by (bench-stream-critpath-i9), unchanged. Wall time:
- faster: wikidata@10T below 1 in both layouts and its pooled 95% interval below 1; else, with no
  loss below, STOP;
- wikidata-x4@10T slower beyond noise is a LOSS;
- text@10T `last_byte_s`, and any file but Wikidata at 2T, more than 3% slower beyond noise are a LOSS;
- a Wikidata file slower beyond noise at 2T is a STOP naming it in `owner_reserved`, never a PASS;
- any other file at 10T, `pattern-gen` included: more than 5% slower beyond noise is a LOSS; 3 to 5%
  is a note if wikidata@10T gains at least 15%, and otherwise a LOSS.

Peak RSS (PERFORMANCE-POLICY.md section 2 rule 4, with bench/release_preflight.py's constants), at
every file and both thread counts. Growth is the larger of the ratios of the two arms' medians and
of their maxima, over both layouts. Up to 10% is accepted. More is accepted, and noted, only if
- wikidata@10T is at least 5% faster, beyond noise;
- the growth is at most 64 MiB; and
- on Wikidata it does not follow the input's length: the growth in MiB on x4 exceeds that on x1 by at
  most 32 MiB at the same thread count. Three more copies are 33.9 MiB of input and 600 MiB of
  output, so a reader that kept its input, or a twentieth of its output, fails this.
Anything else is a LOSS: a run that is faster but pays for it in memory outside this does not PASS.
That each allocation is bounded is shown from the code (README.md, "Memory bounds"); the third clause
is its measured check.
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

PLAN = ROOT / "bench/cooperative/bench-sparse-open-stream-i9.json"
PRIMARY = "wikidata"
PRIMARY_BYTES = 209_700_196
TARGET_GBS = 8.0
OUTPUT = {
    "wikidata": "a8830caee5c511a6",
    "wikidata-x4": "0bb184f44d120804",
    "text": "fc777964fd9417b8",
    "runs": "2327458fba6bc7db",
    "pattern": "ef99ff17b498f7af",
    "pattern-gen": "7a63ce698ad422c9",
    "records": "077c6c54f38afda7",
    "random": "bb2c86aa2b3fdab2",
    "onebyte": "1aa4610b00f53f56",
}
WIKIDATA_GUARDS = ("wikidata-x4",)
OTHER_GUARDS = ("text", "runs", "pattern", "pattern-gen", "records", "random", "onebyte")
KINDS = ("stock", "cand")
ARMS = ("stock-D", "cand-D", "stock-J", "cand-J", "cand-lent-D", "stock-inmem-D")
THREADS = (2, 10)
CYCLE = 12  # rounds in which each of the six arms takes every position forward and reversed
CYCLES = 5  # 60 rounds total (2 batches x 30 rounds)
T95 = 2.776445  # Student's t, 97.5%, 4 degrees of freedom: five balanced cycles

SECONDARY_PROPORTIONATE = 1.030
SECONDARY_MATERIAL = 1.050
RSS_LENGTH_MAX_MB = 32.0  # below the 33.9 MiB of input that three more copies of Wikidata add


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
            or not (0 < last_byte <= wall + 1e-4)
        ):
            raise ValueError(f"impossible last_byte_s: {s}")
        if stem == "text" and s["threads"] == 10 and s["arm"].split("@")[0] in (
            "stock-D",
            "cand-D",
            "stock-J",
            "cand-J",
        ):
            if last_byte is None:
                raise ValueError(f"missing required text@10T last_byte_s: {s}")
        if type(s["rss_kb"]) is not int or s["rss_kb"] <= 0:
            raise ValueError(f"missing RSS: {s}")
        cells.setdefault((stem, s["threads"], s["arm"].split("@")[0]), []).append(s)
    return cells


def compare(cells, stem, threads, new="cand", old="stock", field="wall"):
    logs = {}
    for layout in "DJ":
        a, b = cells[stem, threads, f"{old}-{layout}"], cells[stem, threads, f"{new}-{layout}"]
        if [s["round"] for s in a] != [s["round"] for s in b]:
            raise ValueError("unpaired rounds")
        vals = []
        for x, y in zip(a, b):
            xv, yv = x.get(field), y.get(field)
            if xv is None or yv is None:
                raise ValueError(f"missing required field {field!r} on {stem}@{threads}T {layout}")
            vals.append(math.log(yv / xv))
        logs[layout] = vals

    def cpu_med(kind):
        return median(s["cpu"] for x in "DJ" for s in cells[stem, threads, f"{kind}-{x}"])

    return {
        **{x: interval(v) for x, v in logs.items()},
        "pooled": interval([fmean(v) for v in zip(*logs.values())]),
        "cpu_ratio": round(cpu_med(new) / cpu_med(old), 4),
    }


def compare_pair(cells, stem, threads, num_arm, den_arm, field="wall"):
    a, b = cells[stem, threads, den_arm], cells[stem, threads, num_arm]
    if [s["round"] for s in a] != [s["round"] for s in b]:
        raise ValueError("unpaired rounds")
    logs = [
        math.log((y.get(field) or y["wall"]) / (x.get(field) or x["wall"]))
        for x, y in zip(a, b)
    ]
    return interval(logs)


def memory(cells, stem, threads):
    """Peak RSS growth of a cell in both layouts: the worse of the medians' and the maxima's."""

    def rss(kind, f):
        return f(s["rss_kb"] for x in "DJ" for s in cells[stem, threads, f"{kind}-{x}"])

    pairs = [(rss("stock", f), rss("cand", f)) for f in (median, max)]
    return {
        "ratio": max(c / s for s, c in pairs),
        "growth_mib": max((c - s) / 1024.0 for s, c in pairs),
        "stock_mib": [s / 1024.0 for s, _ in pairs],
        "cand_mib": [c / 1024.0 for _, c in pairs],
    }


def judge_memory(mem, primary):
    """(losses, notes) of every cell's peak RSS; `primary` is wikidata@10T's [ratio, low, high]."""
    losses, notes = [], []
    substantial = primary[2] < 1.0 and 1.0 - primary[0] >= RSS_TRADEOFF_MIN_WALL_GAIN
    for (stem, t), m in mem.items():
        if m["ratio"] <= RSS_FREE_MAX:
            continue
        what = f"{stem}@{t}T peak RSS {m['ratio']:.3f}x ({m['growth_mib']:+.1f} MiB)"
        if not substantial:
            losses.append(f"{what}: wikidata@10T is not 5% faster beyond noise")
        elif m["growth_mib"] > RSS_TRADEOFF_MAX_MB:
            losses.append(f"{what}: above {RSS_TRADEOFF_MAX_MB:.0f} MiB")
        else:
            notes.append(f"{what}: accepted by section 2 rule 4")
    for t in THREADS:
        more = mem["wikidata-x4", t]["growth_mib"] - max(mem[PRIMARY, t]["growth_mib"], 0.0)
        if more > RSS_LENGTH_MAX_MB:
            losses.append(f"wikidata-x4@{t}T peak RSS grows {more:+.1f} MiB more than x1's")
    return losses, notes


def faster(c):
    return c["D"][0] < 1 and c["J"][0] < 1 and c["pooled"][2] < 1


def score(plan, batches):
    cells = table(plan, batches)
    stems = [Path(f).stem for f in plan["measure"]["files"]]
    if sorted(stems) != sorted((PRIMARY, *WIKIDATA_GUARDS, *OTHER_GUARDS)):
        raise ValueError("a registered input is not scored")

    rows_10t = {s: compare(cells, s, 10, "cand", "stock", "wall") for s in stems}
    rows_2t = {s: compare(cells, s, 2, "cand", "stock", "wall") for s in stems}
    text_last_byte_10t = compare(cells, "text", 10, "cand", "stock", "last_byte_s")

    primary_row = rows_10t[PRIMARY]
    primary_gain = 1.0 - primary_row["pooled"][0]

    wikidata_losses = [s for s in WIKIDATA_GUARDS if rows_10t[s]["pooled"][1] > 1.0]
    material_secondary = []
    proportionate_notes = []
    for s in OTHER_GUARDS:
        ratio, low, _ = rows_10t[s]["pooled"]
        if low > 1.0 and ratio > SECONDARY_MATERIAL:
            material_secondary.append(f"{s}@10T")
        elif low > 1.0 and ratio > SECONDARY_PROPORTIONATE:
            if primary_gain >= 0.15:
                proportionate_notes.append(
                    f"{s}@10T wall {ratio:.4f} (trade-off vs {primary_gain*100:.1f}% Wikidata gain)"
                )
            else:
                material_secondary.append(f"{s}@10T")

    # Explicit text last-byte latency guard at 10T (must not hide behind faster drop).
    tl_ratio, tl_low, _ = text_last_byte_10t["pooled"]
    text_last_byte_loss = tl_low > 1.0 and tl_ratio > SECONDARY_PROPORTIONATE
    if text_last_byte_loss:
        material_secondary.append("text@10T-last_byte")

    # Every other file at 2T (pattern is where attempt 1 regressed +24% on CI).
    for s in OTHER_GUARDS:
        ratio, low, _ = rows_2t[s]["pooled"]
        if low > 1.0 and ratio > SECONDARY_PROPORTIONATE:
            material_secondary.append(f"{s}@2T")

    # Policy section 2 rule 2 keeps any Wikidata loss beyond noise for the owner: never a PASS.
    owner_reserved = [
        f"{s}@2T wall {rows_2t[s]['pooled'][0]:.4f}"
        for s in (PRIMARY, *WIKIDATA_GUARDS)
        if rows_2t[s]["pooled"][1] > 1.0
    ]

    mem = {(s, t): memory(cells, s, t) for s in stems for t in THREADS}
    material_rss, rss_notes = judge_memory(mem, primary_row["pooled"])
    proportionate_notes.extend(rss_notes)

    if wikidata_losses or material_secondary or material_rss:
        verdict = "LOSS"
    elif owner_reserved or not faster(primary_row):
        verdict = "STOP"
    else:
        verdict = "PASS"

    wall_ms_10t = {
        f"{s} {arm}": round(1000.0 * median(r["wall"] for r in cells[s, 10, arm]), 3)
        for s in stems
        for arm in ARMS
    }
    last_byte_ms_10t = {
        f"{s} {arm}": round(
            1000.0 * median((r.get("last_byte_s") or r["wall"]) for r in cells[s, 10, arm]),
            3,
        )
        for s in stems
        for arm in ARMS
    }
    drop_ms_10t = {
        f"{s} {arm}": round(
            1000.0 * median(r["wall"] - (r.get("last_byte_s") or r["wall"]) for r in cells[s, 10, arm]),
            3,
        )
        for s in stems
        for arm in ARMS
    }
    cpu_ms_10t = {
        f"{s} {arm}": round(1000.0 * median(r["cpu"] for r in cells[s, 10, arm]), 3)
        for s in stems
        for arm in ARMS
    }
    cpu_occupancy_10t = {
        f"{s} {arm}": round(median(r["cpu"] / r["wall"] for r in cells[s, 10, arm]), 3)
        for s in stems
        for arm in ARMS
    }
    rss_mib_10t = {
        f"{s} {arm}": round(median(r["rss_kb"] for r in cells[s, 10, arm]) / 1024.0, 2)
        for s in stems
        for arm in ARMS
    }
    primary_gbs = {
        arm: round(PRIMARY_BYTES / 1e9 / median(r["wall"] for r in cells[PRIMARY, 10, arm]), 3)
        for arm in ARMS
    }
    delivery_10t = {
        f"{s} cand-lent/cand-read": compare_pair(cells, s, 10, "cand-lent-D", "cand-D", "wall")
        for s in (PRIMARY, *WIKIDATA_GUARDS, "text", "pattern")
    }
    vs_inmem_10t = {
        f"{s} cand-read/inmem-read": compare_pair(cells, s, 10, "cand-D", "stock-inmem-D", "wall")
        for s in (PRIMARY, *WIKIDATA_GUARDS, "text", "pattern")
    }
    return {
        "verdict": verdict,
        "reached_8gbs": primary_gbs["cand-D"] >= TARGET_GBS and primary_gbs["cand-J"] >= TARGET_GBS,
        "primary_wikidata_gbs": primary_gbs,
        "wikidata_losses": wikidata_losses,
        "owner_reserved": owner_reserved,
        "material_secondary_losses": material_secondary,
        "material_memory_losses": material_rss,
        "proportionate_notes": proportionate_notes,
        "peak_rss": {f"{s}@{t}T": m for (s, t), m in mem.items()},
        "text_last_byte_10t": text_last_byte_10t,
        "pattern_2t": rows_2t["pattern"],
        "wall_ms_10t": wall_ms_10t,
        "last_byte_ms_10t": last_byte_ms_10t,
        "drop_ms_10t": drop_ms_10t,
        "cpu_ms_10t": cpu_ms_10t,
        "cpu_occupancy_10t": cpu_occupancy_10t,
        "rss_mib_10t": rss_mib_10t,
        "delivery_10t": delivery_10t,
        "vs_inmem_10t": vs_inmem_10t,
        "ratios_10t": {f"{s} cand/stock": c for s, c in rows_10t.items()},
        "ratios_2t": {f"{s} cand/stock": c for s, c in rows_2t.items()},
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
