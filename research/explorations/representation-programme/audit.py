"""Read the two measured price books without inventing missing constructor prices."""

import csv
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
DATA = HERE.parents[1] / "cost-map" / "results"


sys.path.insert(0, str(HERE.parents[1] / "composition-probes" / "decoder-algebra"))
from calibrate import census as algebra_census, plan  # noqa: E402
from score import LAW  # noqa: E402


def audit():
    """Reconcile prices and counts, leaving unmeasured constructor terms absent."""
    with (DATA / "block-costs.tsv").open() as f:
        blocks = list(csv.DictReader(f, delimiter="\t"))
    prices = json.loads((DATA / "i9-prices.json").read_text())
    book = json.loads((DATA / "primitive-catalogue.json").read_text())
    primitives = {e["arm"]: e for e in book["entries"]}
    if len(primitives) != 47 or len(blocks) != 431:
        raise ValueError("catalogue or corpus drift")
    counts = prices["counts_x1"]
    opened = [b for b in blocks if int(b["is_open"])]
    keys = ("n", "out_bytes", "mtf_runs", "m", "steps", "strips")
    census = {k: sum(int(b[k]) for b in opened) for k in keys}
    if len(opened) != 233 or any(census[k] != counts[k] for k in keys):
        raise ValueError("Open inventory drift")
    other = sum(int(b["out_bytes"]) for b in blocks if not int(b["is_open"]))
    if census["out_bytes"] + other != counts["out_bytes_all"]:
        raise ValueError("decoded byte mismatch")
    checked = algebra_census(plan.CostPlanner())
    if any(checked[k] != census[k] for k in ("n", "m", "out_bytes", "steps", "strips")):
        raise ValueError("independent decoder algebra census disagrees")
    report = {"open": census, "other_decoded": other, "catalogue_sha256": book["evidence_sha256"]}
    for build in ("default", "jcc32"):
        stages = prices["stage_counters_i9"][build]["1t"]["roles"]["main"]["stages_ms_med"]
        report[build] = {
            "legacy_only_P_I_W_ms_x4": round(
                sum(stages[k] for k in ("pass1", "induction", "wiring")), 6
            ),
            "scatter_only_ms_233": primitives["run_lanes_sse2"][f"ms_233_{build}"],
            "query_only_ms_233x4096": primitives["wavelet_step"][f"ms_233_{build}"],
        }
    report["constructor_laws"] = {
        name: {
            "input": "compact_symbols" if arm == "D" else "cap127",
            "input_count": int(counts["huff_syms"]) if arm == "D" else checked["cap127"],
            "control": "front_parent" if arm == "D" else "parent",
            "product_bytes": {"A": 8, "Q": 8, "M": 12, "W": 40, "D": 4}[arm]
            * checked["n" if arm == "D" else "cap127"]
            + (233 * (1024 + 8 * 8) if arm == "W" else 0),
            "measured_component": "run_lanes_sse2" if arm == "D" else None,
            "complete_ms": None,
            "state": "unpriced",
        }
        for arm, name in LAW.items()
    }
    return report


if __name__ == "__main__":
    print(json.dumps(audit(), indent=2))
