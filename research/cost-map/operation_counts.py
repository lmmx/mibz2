#!/usr/bin/env python3
"""Untimed counts on a *disposable instrumented archive*, never the PMU binary."""
import collections
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "demand"))
from prepare import BENCH, BIN, WORK, extract, measure
from release_account import Account, COMMIT, ROOT, ROUTES

# Neither expose the internal records to the driver nor reimplement the gates.
# At these exits the first m edges are initialised. Count the actual tag in
# the dictionary, including entries added by interval_rle before output.
BUILT = """
        let hits = self.edges[..stats.retained].iter().enumerate().filter(|&(i, e)| {
            let code = if self.extra.is_empty() { *e >> bits } else { self.extra[i] };
            self.lens[code as usize] == LONG
        }).count();
        eprintln!("COUNT built {} {} {} {} {} {}", stats.n, stats.retained,
            stats.thick, stats.bands, hits, usize::from(self.predecessor.is_some()));
"""
EDIT = """
        let longs = |o: &Kernel| o.edges[..m].iter()
            .filter(|&&e| o.lens[(e >> bits) as usize] == super::LONG).count();
        let before = longs(o);
"""
FIELDS = {"built": "rows retained thick bands sealed_long xor_blocks",
          "cells": "rows", "segmented": "rows large_rows", "direct": "rows",
          "edited": "retained before_long after_long out"}


def insert(path, point, hook):
    source = path.read_text()
    if source.count(point) != 1:
        raise ValueError(f"ambiguous hook: {point}")
    path.write_text(source.replace(point, hook + point))


def build(tree):
    extract(COMMIT, tree, ["src", "Cargo.toml", "Cargo.lock", ".cargo", "rust-toolchain.toml",
                           "README.md", "tests", "benches", "examples"])
    src = tree / "src/open.rs"
    insert(src, "        Some((stats, r.mark, bits))", BUILT)
    insert(src, "        (stats, mark, bits)\n    }", BUILT)
    direct = "                return RanksPlan::Direct(crc);"
    if src.read_text().count(direct) != 2:
        raise ValueError("unexpected direct path")
    src.write_text(src.read_text().replace(direct, '                eprintln!("COUNT direct {}", end);\n' + direct))
    insert(tree / "src/cells.rs", "                counts.admitted += 1;",
           '                eprintln!("COUNT cells {}", n);\n')
    bwt = tree / "src/bwt.rs"
    for name in ("walk_back_room", "walk_back_room_with_kernels", "walk_segments_room"):
        text = bwt.read_text()
        key = "fn " + name + "("
        if text.count(key) != 1:
            raise ValueError(key)
        pos = text.index("{", text.index(key)) + 1
        log = '\n    eprintln!("COUNT segmented {} {}", tt.len(), if tt.len() >= MIN_SEGMENTED { tt.len() } else { 0 });'
        bwt.write_text(text[:pos] + log + text[pos:])
    src = tree / "src/open/out_tail_tour/program.rs"
    insert(src, "        let (codes, spelled) =", EDIT)
    insert(src, "        Some(end)\n    }\n\n    fn tape(",
           '        eprintln!("COUNT edited {} {} {} {}", m, before, longs(o), end);\n')
    # Same ten-core dispatch override as the release ledger. No call to the
    # clock and no throughput output, even for the non-reader APIs.
    driver = (measure.HERE / "driver.rs").read_text().replace("= now();", "= 0;")
    (tree / "examples/recal_driver.rs").write_text(driver)
    env = {k: v for k, v in os.environ.items() if k not in ("CARGO_ENCODED_RUSTFLAGS", "CARGO_TARGET_DIR")}
    env.update(RUSTUP_TOOLCHAIN=measure.TOOLCHAIN, RUSTFLAGS="--cfg recal_machine")
    subprocess.run(["cargo", "build", "--locked", "--release", "--example", "recal_driver"],
                   cwd=tree, env=env, check=True)
    return measure.exe(tree)


def census(exe, path, mode, f):
    args = [exe, path, mode, str(measure.PLAN["modes"][mode]["threads"]),
            "0" if mode in ("stream", "memory") else "1", str(f["out"])]
    proc = subprocess.run(args + (["10"] if mode != "one" else []), capture_output=True, text=True)
    if proc.returncode or json.loads(proc.stdout)["hash"] != f["hash"]:
        raise ValueError(f"bad output: {proc.stderr[-500:]}")
    totals = {k: collections.Counter() for k in FIELDS}
    for line in proc.stderr.splitlines():
        marker, label, *values = line.split()
        if marker != "COUNT":
            raise ValueError(line)
        totals[label]["blocks"] += 1
        totals[label].update(dict(zip(FIELDS[label].split(), map(int, values), strict=True)))
    if not totals["built"]:
        raise ValueError("no observed construction")
    return totals


def run(tree):
    account = Account()
    exe = build(tree)
    specs = account.plan["files"]
    cuts = [specs[name]["chunk"] for name in ("c02", "c05")]
    extract(BENCH, tree, cuts)
    subprocess.run([BIN / "windows", tree, *(tree / c for c in cuts)], check=True, stdout=sys.stderr)
    result = {}
    for name, spec in specs.items():
        path = WORK / (name + ".bz2") if name.startswith("x") else tree / (name + ".blocks.bz2")
        if measure.sha256(path) != spec["sha256"]:
            raise ValueError("input changed")
        modes = [m for m in ROUTES if name.startswith("c") or account.plan["modes"][m]["calibrate"] == name]
        result[name] = {mode: census(exe, path, mode, spec) for mode in modes}
    return dict(source=COMMIT, build="instrumented release/default --cfg recal_machine",
                dispatch="10-core override on parallel calls only, no timings",
                hook_sha256=measure.sha256(Path(__file__)), files=result)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(dir=ROOT / "target") as temp:
        print(json.dumps(run(Path(temp)), indent=2))
