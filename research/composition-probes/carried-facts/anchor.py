"""Translate the 24 fixed prices onto the measured #3780 control, before W1 transfer."""

import argparse
import csv
import json
import subprocess

from price import PATH, BASE, Screen

# Only the control arm can supply an anchor. The sibling's treatment
# and its gain are not inputs to either translation.
READBACK = "b5ee45f169c076e61514d656bbf95cec0b28b712"
SIBLING = PATH.parents[1] / "rank-gap-streams/results/rust-1.99.1/i9.json"
REGISTRATION = "ee7f08c3118b77aa350759c17743c56263e28d7d577eb56b902ff19c5963ce5f"


def measured():
    """Use the same output contract, source, layout, thread count and paired clock."""
    if SIBLING.is_file():
        data = SIBLING.read_bytes()
    else:
        rel = SIBLING.relative_to(PATH.parents[3])
        data = subprocess.check_output(["git", "show", f"{READBACK}:{rel}"], cwd=PATH.parents[3])
    result = json.loads(data)
    assert result["registration"] == REGISTRATION
    assert result["pin"] == "2f939084a13dd0a2a54f767e7465065bff2cfdbf"
    return {b: vals["control"]["wall_ms"] for b, vals in result["builds"].items()}


def predict():
    """Keep all original debit and credit terms, and substitute only the measured anchor."""
    timings = measured()
    frozen = json.loads((PATH / "priced.json").read_text())
    with (PATH / "W1-kernel.tsv").open() as f:
        kernel = {
            r["build"]: float(r["median"])
            for r in csv.DictReader(f, delimiter="\t")
            if r["stage"] == "kernel" and r["group"] == "open"
        }
    rows = {}
    physical = {}
    for b, (stack, conditional) in BASE.items():
        model = Screen(b)
        anchor = timings[b]
        model.anchor = anchor
        for key, offer in frozen[b + "_base"]["rows"].items():
            wall = model.evaluate(offer["removed_ns"], offer["charged_ns"])
            assert abs((wall - anchor) - (offer["wall_ms"] - conditional)) < 1e-8
            rows.setdefault(key, {})[b] = wall
        # No additive stacking or local worker substitution. Replace only
        # assignment+seal+wiring, the scope of the W1 kernel clocks.
        pair = {s: model.cpu[s] for s in ("elim_seal", "wiring")}
        wall = model.evaluate(pair, {"combined": sum(pair.values()) * kernel[b]})
        physical[b] = {
            "stack_measured_ms": stack,
            "split_conditional_ms": conditional,
            "split_measured_ms": anchor,
            "paper_x4_ms": frozen[b + "_base"]["rows"]["W1"]["wall_ms"],
            "anchored_paper_x4_ms": rows["W1"][b],
            "covered_core_ms_x1": sum(pair.values()) / 1e6,
            "kernel_ratio": kernel[b],
            "planner_delta_wall_x4_ms": wall - anchor,
            "wall_x4_ms": wall,
            "wall_ratio": wall / anchor,
            "gb_s": 838.800784 / wall,
        }
    with (PATH / "ranking.tsv").open() as f:
        rank = [r["id"] for r in csv.DictReader(f, delimiter="\t")]
    assert rank == sorted(rows, key=lambda x: rows[x]["default"])
    table = ["rank\tid\tdefault_ms\tjcc32_ms"] + [
        f"{i}\t{k}\t{rows[k]['default']:.6f}\t{rows[k]['jcc32']:.6f}" for i, k in enumerate(rank, 1)
    ]
    return {
        "anchored.tsv": "\n".join(table) + "\n",
        "W1-forecast.json": json.dumps(physical, indent=2) + "\n",
    }


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--check", action="store_true")
    args = p.parse_args()
    for name, body in predict().items():
        if args.check:
            assert (PATH / name).read_text() == body
        else:
            (PATH / name).write_text(body)
