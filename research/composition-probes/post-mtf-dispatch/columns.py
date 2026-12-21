"""Supplementary column screen. Reuse the original paid clock and its code checks."""
from __future__ import annotations

import argparse
import concurrent.futures
import csv
import hashlib
import json
from pathlib import Path
import shutil

import codegen
import screen

HERE = screen.HERE
ORIGINAL = screen.stage
OLD = ["base", "RBS", "plain"]
NEW = ["bitmap", "flagged", "forward_room", "reverse_plain", "no_prefetch"]
ARMS = OLD + NEW
FILES = ("records", "random")
WRAPPER = """
// Only called at or above MIN_SEGMENTED, with build_lf's checked table.
pub(crate) fn probe_reverse_without_prefetch(
    tt: &mut TVector, p: u32, out: &mut Vec<u8>, s: &mut SegScratch,
) {
    room_segments::<FLAGGED_LANES, PF_OFF, true>(tt, p, s, FLAGGED_SEGMENTS);
    s.assemble_reversed(out);
}
"""


def supplement(dest, arm):
    ORIGINAL(dest, arm)
    if arm not in NEW:
        return
    src = dest / "src"
    parent = src / "pooled/par_fused.rs"
    parent.write_text(parent.read_text() + '\n#[path = "column.rs"]\nmod column;\n')
    shutil.copyfile(HERE / "column.rs", src / "pooled/column.rs")
    bwt = src / "bwt.rs"
    bwt.write_text(bwt.read_text() + WRAPPER)


def sources():
    return {k: screen.sha(HERE / k) for k in ("columns.py", "column.rs", "codegen.py")}


def configure():
    screen.FILES = {f: screen.FILES[f] for f in FILES}
    screen.BLOCKS = {f: screen.BLOCKS[f] for f in FILES}
    screen.ARMS = ARMS
    screen.ROUNDS = 8
    screen.OTHER.update({arm: f"column::OtherColumns<{i}>" for i, arm in enumerate(NEW)})
    screen.stage = supplement


def check(work, layout, arm):
    home = work / layout / arm
    out = codegen.audit(home, layout, arm)
    if arm in NEW:
        dis = codegen.asm_check.disasm(home / "block_screen")
        found, body = codegen.asm_check.extract_fn(dis, screen.OTHER[arm] + " as mibz2::bwt::InverseBwt>::invert_in_place")
        assert found and body, (layout, arm)
        out["column"] = arm
        out["column_invert_sha256"] = hashlib.sha256(body.encode()).hexdigest()
        if arm == "no_prefetch":
            assert codegen.asm_check.extract_fn(dis, "room_segments::<32, 0, true>")[0]
    return out


def prepare(work, reuse):
    jobs = [(work, layout, arm) for layout in screen.BUILDS for arm in ["census", *ARMS]]
    if reuse:
        recorded = json.loads((HERE / "screen/builds.json").read_text())
        for _, layout, arm in jobs:
            if arm in NEW:
                continue
            old = reuse / layout / arm
            ident = json.loads((old / "build.json").read_text())
            assert ident == recorded[layout + "/" + arm]
            assert ident["exe"] == screen.sha(old / "block_screen")
            dest = work / layout / arm
            dest.mkdir(parents=True, exist_ok=True)
            for name in ("build.json", "block_screen"):
                shutil.copy2(old / name, dest / name)
    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        runs = [pool.submit(screen.build, *parts) for parts in jobs]
        for f in runs:
            f.result()
    audit = {l + "/" + a: check(work, l, a) for _, l, a in jobs}
    (work / "codegen.json").write_text(json.dumps(audit, indent=2) + "\n")
    (work / "sources.json").write_text(json.dumps(sources(), indent=2) + "\n")
    print(len(audit), "verified executables")


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("action", choices=["build", "measure"])
    ap.add_argument("work", type=Path)
    ap.add_argument("--reuse", type=Path, help="original controls, checked against the recorded hashes")
    ap.add_argument("--result", type=Path, default=HERE / "column-grid")
    ap.add_argument("--cpu", type=int, default=1)
    args = ap.parse_args()
    configure()
    key = hashlib.sha256(json.dumps(sources(), sort_keys=True).encode()).hexdigest()[:16]
    work = args.work.resolve() / key
    if args.action == "build":
        prepare(work, args.reuse)
    else:
        assert json.loads((work / "sources.json").read_text()) == sources()
        audit = json.loads((work / "codegen.json").read_text())
        for item, check in audit.items():
            assert check["exe"] == screen.sha(work / item / "block_screen")
        assert len(audit) == 2 * (len(ARMS) + 1)
        screen.measure(work, list(screen.BUILDS), ARMS, args.cpu, args.result)
        for filename in ("codegen.json", "sources.json"):
            shutil.copy2(work / filename, args.result / filename)
        for layout in screen.BUILDS:
            with (args.result / (layout + ".tsv")).open() as f:
                assert all(row["route"] == "column" for row in csv.DictReader(f, delimiter="\t"))


if __name__ == "__main__":
    main()
