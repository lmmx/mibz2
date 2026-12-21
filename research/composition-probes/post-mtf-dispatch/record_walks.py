"""Post-registration diagnostic for two other record consumers at this boundary."""
from __future__ import annotations

import argparse
from concurrent.futures import ProcessPoolExecutor
import hashlib
import json
from pathlib import Path
import re
import shutil

import codegen
import screen

HERE = screen.HERE
NEW = ["AS", "nt_cells"]
ARMS = ["base", "RBS", *NEW]
COMMON = screen.COMMON[:]


def configure(arm=None):
    screen.COMMON = COMMON + (["memory-lever"] if arm == "nt_cells" else [])
    screen.OTHER["nt_cells"] = "crate::bwt::StagedCells"
    screen.FLAGS["A"] = "a6b-endpoint-redesign"
    if "AS" not in screen.OPEN:
        screen.OPEN.append("AS")
    screen.ARMS = ARMS
    screen.FILES = {"wikidata": screen.FILES["wikidata"]}
    screen.BLOCKS = {"wikidata": 431}
    screen.ROUNDS = 8


def sources():
    return {p: screen.sha(HERE / p) for p in (
        "probe.rs", "screen.py", "oracle.py", "codegen.py", "record_walks.py", "RECORDS.md")}


def binary(job):
    work, layout, arm, reuse = job
    configure(arm)
    home = work / layout / arm
    if reuse and arm not in NEW:
        old = reuse / layout / arm
        original = json.loads((HERE / "screen/builds.json").read_bytes())
        item = json.loads((old / "build.json").read_bytes())
        assert item == original[layout + "/" + arm]
        assert item["exe"] == screen.sha(old / "block_screen")
        home.mkdir(parents=True, exist_ok=True)
        for name in ("build.json", "block_screen"):
            shutil.copy2(old / name, home / name)
    screen.build(work, layout, arm)
    print("built", layout, arm, flush=True)


def audit(job):
    work, layout, arm, _ = job
    home = work / layout / arm
    configure(arm)
    checked = codegen.audit(home, layout, arm)
    if arm in NEW:
        text = codegen.asm_check.disasm(home / "block_screen")
        names = (["construct_capped::<true, true>", "redesign::join_u128_long",
                  "redesign::dict_code_rule_long"] if arm == "AS"
                 else ["induce_cells_staged", "cells::send_rules"])
        bodies = {}
        for name in names:
            ok, body = codegen.asm_check.extract_fn(text, name)
            assert ok and body, (arm, name)
            bodies[name] = body
        # The narrow A6b body was inlined into construct_capped. The
        # non-temporal writes are in the separately called send_rules.
        calls = bodies[names[0]]
        assert re.search(r"\bcall\s+.*" + re.escape(names[1]), calls)
        if arm == "nt_cells":
            assert "sfence" in calls and "movntdq" in bodies[names[1]]
        else:
            assert re.search(r"\bcall\s+.*" + re.escape(names[2]), text)
        checked["extra"] = {name: hashlib.sha256(body.encode()).hexdigest()
                            for name, body in bodies.items()}
    print("checked", layout, arm, flush=True)
    return checked


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("action", choices=["build", "audit", "measure"])
    ap.add_argument("work", type=Path)
    ap.add_argument("--reuse", type=Path)
    ap.add_argument("--result", type=Path)
    ap.add_argument("--cpu", type=int, default=1)
    args = ap.parse_args()
    configure()
    work = args.work.resolve()
    jobs = [(work, layout, arm, args.reuse) for layout in screen.BUILDS
            for arm in [*NEW, "base", "RBS", "census"]]
    if args.action == "build":
        with ProcessPoolExecutor(2) as pool:
            list(pool.map(binary, jobs))
    elif args.action == "audit":
        with ProcessPoolExecutor(2) as pool:
            checked = dict(zip([f"{l}/{a}" for _, l, a, _ in jobs], pool.map(audit, jobs)))
        (work / "codegen.json").write_text(json.dumps(checked, indent=2) + "\n")
        (work / "sources.json").write_text(json.dumps(sources(), indent=2) + "\n")
    else:
        assert args.result and not args.result.exists()
        assert sources() == json.loads((work / "sources.json").read_bytes())
        checked = json.loads((work / "codegen.json").read_bytes())
        for _, layout, arm, _ in jobs:
            exe = work / layout / arm / "block_screen"
            assert screen.sha(exe) == checked[layout + "/" + arm]["exe"]
        screen.measure(work, list(screen.BUILDS), ARMS, args.cpu, args.result)
        for name in ("codegen.json", "sources.json"):
            shutil.copy2(work / name, args.result / name)


if __name__ == "__main__":
    main()
