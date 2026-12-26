"""Check the actual ab builds against the priced paths. No measured invocations."""

from __future__ import annotations

import argparse
import json
from pathlib import Path

from assemble import FLAGS, HERE, direct
from parity import audit, decode, require, signature
from roles import LABELS, check_role

RESULTS = HERE.parent / "results/f13"


def prior(layout, design):
    routes = json.loads((RESULTS / "routes.json").read_bytes())[layout][design]
    producer = json.loads((RESULTS / "producer.json").read_bytes())[layout][design]
    require(routes["binary"] == producer["binary"], "mixed driver")
    p = routes["paths"]
    if design == "control":
        spell = dict(short=p["short"], head=p["to127"], small=p["to64"], more1=p["to191"])
    else:
        spell = {k: v for k, v in p.items() if k != "clip"}
        spell["head"] = spell.pop("small")
    return signature(
        dict(
            spelling=spell,
            crc=routes["crc"],
            seed=routes.get("seeds", []),
            producer=producer["paths"],
        )
    )


def inspect(root, design, labels):
    frozen = dict(design=design, arms={})
    records = {}
    changed = {}
    for name in labels:
        role, layout = LABELS[name]
        path = root / ("f14-" + name)
        meta = audit(path)
        record = decode(meta)
        cycles = signature(record)
        config = json.loads((path / "config.json").read_bytes())
        tag = design if role == "trial" else "stock"
        require(config["design"] == tag, "wrong design")
        frozen["arms"][name] = dict(config=config, cycles=cycles)
        records[name] = meta
        check_role(name, meta, frozen)
        if role != "plain":
            old = prior(layout, design if role == "trial" else "control")
            if old != cycles:
                changed[name] = dict(before=old, after=cycles)
    require(len({r["executable"] for r in records.values()}) == len(records), "duplicate binary")
    for role in ("plain", "matched", "trial"):
        keys = [role + "-" + l for l in FLAGS if role + "-" + l in labels]
        for field in ("source", "lock", "design", "harness"):
            require(len({records[k][field] for k in keys}) <= 1, "layout changed " + field)
    return frozen, records, changed


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("scratch", type=Path)
    p.add_argument("design", choices=direct.ARMS)
    p.add_argument("--labels", nargs="+", choices=LABELS, default=list(LABELS))
    args = p.parse_args()
    root = args.scratch.resolve()
    frozen, records, changed = inspect(root, args.design, args.labels)
    for name, val in (("frozen", frozen), ("proof", records), ("changes", changed)):
        (root / ("f14-" + name + ".json")).write_text(
            json.dumps(val, indent=1, sort_keys=True) + "\n"
        )
    for k, v in frozen["arms"].items():
        c = v["cycles"]
        print(
            k,
            c["spelling"]["short"],
            c["crc"],
            c["seed"],
            "context" if k.startswith("plain") else "changed" if k in changed else "same paths",
        )


if __name__ == "__main__":
    main()
