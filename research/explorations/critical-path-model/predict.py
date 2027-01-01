#!/usr/bin/env python3
"""Per-block prices for `replay.py`, and the walls, accounts and interventions they predict (README.md).

    python3 predict.py fit       what the development files say of the two fitted terms
    python3 predict.py freeze    write frozen.json
    python3 predict.py check     frozen.json is what this code and the published receipts give

Every stage price is the published v0.5.42 calibration's. Two terms a contract are fitted, on files whose
walls were already known: `edge`, what a call costs before its first block and after its last, and
`refused`, what a block costs beyond its stages when it keeps more rows than the open kernel takes.
"""
import csv
import gzip
import hashlib
import json
import random
import statistics
import sys
from functools import lru_cache
from pathlib import Path

from replay import ENGINES, Block, topology

HERE = Path(__file__).resolve().parent
COST = HERE.parents[1] / "cost-map"
RELEASE = COST / "calibrations/v0.5.42"
CALIBRATION = json.loads((RELEASE / "calibration.json").read_text())
VALIDATION = json.loads((RELEASE / "validation.json").read_text())
CONTRACTS, THREADS, HELD = ("stream", "memory", "whole"), (1, 2, 4, 10, 20), ("c00", "c03", "c04")
# src/open.rs (`Cap::dense`): at most 27% of a block's rows, and never more than 256,000, which is 28.4% of a full
# block whatever the percentage. Below 65,536 rows a block never tries the route
LIMIT, MOST, FULL = 27, 256_000, 65_536
PLAN = {"joined_front", "mtf_rle2", "rank_front", "pass1", "induction", "wiring"}
ONCE = {"magic_scan", "driver", "unmapped"}
# One worker asked, unless pinned to one processor, runs `bwt::Cells` (src/parallel.rs, `StreamDecoder::new`:
# only 2 to 7 workers and the trimmed cells choose the open kernel). Its price is one wall: par-fused-lowt-i9 run
# 20261224T032225Z at 06f2cce2, stream_default at all_1t, default build, median of 12 on x1, with src/cells.rs
# the same since. It is spread over symbols, which is how it moved from file to file off the i9.
CELLS_X1_MS = 317.7
DRAWS = 160


@lru_cache
def rows(file: str) -> tuple:
    name, copies = ("x1", 4) if file == "x4" else (file, 1)
    with gzip.open(HERE / f"counts/{name}.tsv.gz", "rt") as f:
        return tuple({k: int(v) for k, v in r.items()} for r in csv.DictReader(f, delimiter="\t")) * copies


def is_refused(r: dict, limit: int = LIMIT) -> bool:
    return r["n"] >= FULL and r["m"] > min(MOST, r["n"] * limit // 100)


def _solo_ratio() -> dict[str, float]:
    """One thread's price over the streaming route's with seven threads running, where both have the stage."""
    one, many = CALIBRATION["modes"]["one"]["stages"], CALIBRATION["modes"]["stream"]["stages"]
    shared = ("huffman_scan", "rank_front", "induction", "wiring", "chase_or_walk", "spelling", "crc")
    got = {s: one[s]["user_ns_per_unit"] / many[s]["user_ns_per_unit"] for s in shared}
    return got | {"": sum(got[s] * many[s]["cpu_ms"] for s in shared) / sum(many[s]["cpu_ms"] for s in shared)}


SOLO = _solo_ratio()
# The threads the calibration runs had working at once: what its prices already hold
CALIBRATED_AT = {"stream": 7, "pool": 10, "direct": 10}
ROUTE = {"stream": "stream", "pool": "memory", "direct": "whole"}


def contention(stage: str, engine: str, active: int, slope: float) -> float:
    """A stage's price with `active` threads working, over its calibrated price. Straight between one thread
    and the calibration's: an assumption, which the copies of `decode` in the i9 run test."""
    gap = (1 - SOLO.get(stage, SOLO[""])) * slope
    return 1 - gap * (1 - (active - 1) / (CALIBRATED_AT[engine] - 1))


def blocks(contract: str, threads: int, file: str, p: dict) -> tuple[str, int, list[Block], float]:
    engine, workers = topology(contract, threads)
    table = CALIBRATION["modes"][ROUTE[engine]]["stages"]
    active = min(10, workers + (engine != "direct"))
    price = {s: (v["unit"], v["user_ns_per_unit"] * contention(s, engine, active, p["slope"]) * p["scale"] / 1e6,
                 v["kernel_ns_per_byte"] * p["scale"] / 1e6) for s, v in table.items()}

    def ms(r, names):
        return sum(price[s][1] * r[price[s][0]] + price[s][2] * r["out"] for s in names if s in price)

    rest = set(price) - PLAN - ONCE - {"huffman_scan"}
    extra, limit = p["refused"][ROUTE[engine]], p.get("limit", LIMIT)
    cells = None
    if engine == "stream" and workers == 1:
        cells = p["cells"] * (CELLS_X1_MS - p["edge"]["stream"]) / sum(r["syms"] for r in rows("x1"))
    made = []
    for r in rows(file):
        full = r["n"] >= FULL
        scan, plan, finish = ms(r, {"huffman_scan"}), ms(r, PLAN), ms(r, rest)
        if cells:
            plan, finish = cells * r["syms"], 0.0
        elif is_refused(r, limit):  # the slow walk is over before the block's length is known
            plan, finish = plan + finish + extra, 0.0
        scan += p.get("scan_us", 0) / 1e3 * full * (engine == "stream")
        plan += p.get("work_us", 0) / 1e3 * full
        consume = (ms(r, {"driver"}) if contract != "whole" else 0.0) + p.get("consume_us", 0) / 1e3 * full
        made.append(Block(scan, plan, finish, consume, r["out"]))
    search = 0.0
    if engine != "stream":
        search = ms({"bytes": sum(r["bits"] for r in rows(file)) / 8, "out": 0}, {"magic_scan"}) / (workers + (engine == "pool"))
    return engine, workers, made, search


def predict(contract: str, threads: int, file: str, p: dict) -> dict:
    engine, workers, made, search = blocks(contract, threads, file, p)
    run = ENGINES[engine](made, workers)
    edge = p["edge"][ROUTE[engine]]
    return {"wall_ms": run.wall + search + edge, "replayed_ms": run.wall, "search_ms": search, "edge_ms": edge,
            "engine": engine, "workers": workers, "os_threads": run.threads,
            "busy_ms": dict(run.busy), "idle_ms": {f"{a}: {b}": v for (a, b), v in run.idle.items() if v > 0.005}}


PLAIN = {"slope": 1.0, "scale": 1.0, "cells": 1.0, "edge": dict.fromkeys(("stream", "memory", "whole"), 0.0), "refused": dict.fromkeys(("stream", "memory", "whole"), 0.0)}


def known() -> dict[tuple[str, str], float]:
    got = {(m, v["file"]): v["wall_ms"] for m, v in CALIBRATION["modes"].items()}
    return got | {(c["mode"], c["file"]): c["measured_ms"] for c in VALIDATION["cells"]}


def fit() -> dict:
    """`edge` from the files with no refused block (x4, c05), then `refused` from c02's eleven."""
    walls, edge, refused, left = known(), {}, {}, {}
    for c in CONTRACTS:
        left[c] = {f: walls[c, f] - predict(c, 10, f, PLAIN)["wall_ms"] for f in ("x4", "c05")}
        edge[c] = statistics.mean(left[c].values())
        # every 0.05 ms, the cheapest of the nearest: a dearer block can change who runs what and end sooner,
        # so the wall does not rise steadily with the price
        miss = lambda e: abs(predict(c, 10, "c02", PLAIN | {"edge": edge, "refused": {c: e}})["wall_ms"] - walls[c, "c02"])  # noqa: B023, E731
        refused[c] = min((i / 20 for i in range(201)), key=lambda e: (round(miss(e), 3), e))
    return {"edge": edge, "refused": refused, "left": left}


def central(f: dict) -> dict:
    return PLAIN | {"edge": f["edge"], "refused": f["refused"]}


def drawn(f: dict, rng: random.Random) -> dict:
    """One draw of what is not known: wide, and the same draw for every cell."""
    spread = {c: max(1.0, abs(f["left"][c]["x4"] - f["left"][c]["c05"])) for c in CONTRACTS}
    return {"slope": rng.uniform(0.5, 1.5), "scale": rng.gauss(1, 0.015), "cells": rng.uniform(0.85, 1.2),
            "edge": {c: f["edge"][c] + rng.uniform(-1, 2) * spread[c] for c in CONTRACTS},
            "refused": {c: f["refused"][c] * rng.uniform(0.5, 1.5) for c in CONTRACTS}}


def old_rule(contract: str, file: str) -> float:
    """The published rule: the file's processor time over the calibration's parallelism."""
    m = CALIBRATION["modes"][contract]
    counts = {k: sum(r[k] for r in rows(file)) for k in rows(file)[0]} | {"bytes": sum(r["bits"] for r in rows(file)) / 8}
    cpu = sum(s["user_ns_per_unit"] * counts[s["unit"]] + s["kernel_ns_per_byte"] * counts["out"] for s in m["stages"].values())
    return cpu / 1e6 / m["parallelism"]


# What each changed build or driver does, where, and what it is for. Every figure is a difference from the same
# build or driver with the change at nothing.
INTERVENTIONS = [
    {"id": "refuse-29", "change": {"limit": 29}, "cells": [(c, 10, f) for c in CONTRACTS for f in ("c00", "c04")]},
    {"id": "scan+100us", "change": {"scan_us": 100}, "cells": [("stream", t, "c04") for t in (2, 4, 10)]},
    {"id": "work+200us", "change": {"work_us": 200}, "cells": [(c, t, "c04") for c in CONTRACTS for t in (2, 10)]},
    {"id": "consume+100us", "change": {"consume_us": 100}, "cells": [(c, 10, "c04") for c in ("stream", "memory")]},
]


def interval(values) -> list[float]:
    s = sorted(values)
    return [round(s[int(0.05 * (len(s) - 1))], 3), round(s[int(0.95 * (len(s) - 1))], 3)]


def rounded(x):
    if isinstance(x, dict):
        return {k: rounded(v) for k, v in x.items()}
    return [rounded(v) for v in x] if isinstance(x, list) else round(x, 4) if isinstance(x, float) else x


def frozen() -> dict:
    f = fit()
    p, rng = central(f), random.Random(20270101)
    draws = [drawn(f, rng) for _ in range(DRAWS)]
    cells = []
    for file in ("x4", *HELD):
        for c in CONTRACTS:
            for t in THREADS:
                got = predict(c, t, file, p)
                cell = {"file": file, "contract": c, "threads": t, "held_out": file in HELD} | got
                cell["interval_90"] = interval(predict(c, t, file, d)["wall_ms"] for d in draws)
                if t == 10:
                    cell["old_rule_ms"] = old_rule(c, file)
                cells.append(cell)
    changes = []
    for i in INTERVENTIONS:
        for c, t, file in i["cells"]:
            delta = lambda q: predict(c, t, file, q | i["change"])["wall_ms"] - predict(c, t, file, q)["wall_ms"]  # noqa: B023, E731
            n = sum(r["n"] >= FULL for r in rows(file))
            us = sum(v for k, v in i["change"].items() if k.endswith("_us"))
            changes.append({"id": i["id"], "contract": c, "threads": t, "file": file, "delta_ms": delta(p),
                            "interval_90": interval(delta(d) for d in draws), "added_ms": n * us / 1e3 or None})
    # copies of one-thread `decode` on cores of their own: user time a call against one copy's
    copies, one = [], CALIBRATION["modes"]["one"]["stages"]
    user = {k: s["cpu_ms"] - s["kernel_ms"] for k, s in one.items()}
    for n in (1, 2, 4, 10):
        up = lambda slope: sum(v * (1 + (1 / SOLO.get(k, SOLO[""]) - 1) * slope * (n - 1) / 6) for k, v in user.items()) / sum(user.values())  # noqa: B023, E731
        copies.append({"copies": n, "user_ratio": up(1.0), "interval_90": interval(up(d["slope"]) for d in draws)})
    return rounded({
        "schema": 1, "release": "v0.5.42", "commit": CALIBRATION["commit"],
        "sources": {str(x.relative_to(COST.parent.parent)): hashlib.sha256(x.read_bytes()).hexdigest() for x in (RELEASE / "calibration.json", RELEASE / "validation.json")},
        "code": {x: hashlib.sha256((HERE / x).read_bytes()).hexdigest() for x in ("replay.py", "predict.py")},
        "fitted": f, "solo_ratio": SOLO, "cells": cells, "interventions": changes, "copies": copies})


def main() -> None:
    what = sys.argv[1] if len(sys.argv) > 1 else ""
    if what == "fit":
        print(json.dumps(rounded(fit()), indent=1))
    elif what == "freeze":
        (HERE / "frozen.json").write_text(json.dumps(frozen(), indent=1) + "\n")
    elif what == "check":
        if json.loads((HERE / "frozen.json").read_text()) != json.loads(json.dumps(frozen())):
            raise SystemExit("frozen.json is not what this code gives")
        print("frozen.json: as this code and the published receipts give it")
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main()
