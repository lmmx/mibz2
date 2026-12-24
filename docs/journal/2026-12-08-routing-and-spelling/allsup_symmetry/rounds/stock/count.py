#!/usr/bin/env python3
"""Count source events, never time the instrumented binary. Run at the repo root."""

import argparse
import csv
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
OPEN = HERE.parents[1] / "open"
sys.path.insert(0, str(OPEN))
import measure


def alter(path, pairs):
    code = path.read_text()
    for old, new in pairs:
        assert code.count(old) == 1, (path, old)
        code = code.replace(old, new)
    path.write_text(code)


names = (
    "runs thick open_nodes steps rules bands words iterations pops cuts inserts "
    "bottom_pairs bottom_one top_nodes dict_pairs dict_contents append_rules queue_next "
    "launches batch1 batch2 batch3 batch4 long_batches rejected_groups rejected_lanes "
    "final_any probes longest"
).split()


def instrument(src, work):
    # Keep the same wrapper, input, decoder path and cross-check as open/measure.py.
    snapshot = work / "copy"
    for f in ("src", "examples", "benches", "tests"):
        shutil.copytree(src / f, snapshot / f)
    for f in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "README.md"):
        shutil.copyfile(src / f, snapshot / f)
    with (snapshot / "src/open.rs").open("a") as f:
        f.write(
            """
use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
static EVENTS: [AtomicUsize; %d] = [const { AtomicUsize::new(0) }; %d];
fn add(i: usize,n: usize) { EVENTS[i].fetch_add(n,Relaxed); }
"""
            % (len(names), len(names))
        )

    def add(k, n="1"):
        return f"super::add({names.index(k)}, {n});"

    def before(needle, k):
        return needle, f"{add(k)} {needle}"

    def after(needle, k):
        return needle, f"{needle} {add(k)}"

    base = snapshot / "src/open"
    # Terminating tests on zero rows and arena growth do not process a tail pair.
    alter(
        base / "endpoint.rs",
        [
            before("let (x, y) = (L::prev(self.a, 0, 0), L::prev(self.a, 0, 1));", "iterations"),
            after("fn pop_tail(&mut self, id: u32, side: usize) {", "pops"),
            after("fn cut(&mut self, id: u32, side: usize) {", "cuts"),
            after("fn insert(&mut self, at: u32, id: u32, side: usize) {", "inserts"),
            before("let next = L::next(self.a, first, 1);", "bottom_pairs"),
            before(
                "self.set_bottom(first, lo);\n            lo += self.width(first);", "bottom_one"
            ),
            before("id = L::next(e.a, id, 0);", "top_nodes"),
            before("if !self.pairs.is_empty() && self.pairs[slot] == key {", "dict_pairs"),
            before("let old = self.contents[index] as usize;", "dict_contents"),
            before(
                "let r = self.rule(id);\n                let tag = self.a[r + 3];", "append_rules"
            ),
        ],
    )
    alter(base / "outq.rs", [before("id = spill.next[id as usize];", "queue_next")])
    # One observation per successful or rejected K-wide issue. An exhausted
    # budget takes the source's short-circuit .any instead of a grouped issue.
    alter(
        base / "lanes.rs",
        [
            (
                "let code = (edge >> self.bits) as usize;",
                """let code = (edge >> self.bits) as usize;
        %s %s"""
                % (add("launches"), add("long_batches", "usize::from(self.lens[code] == LONG)")),
            ),
            before("if self.edges[lane.j as usize] & TAG == 0 {", "probes"),
            (
                "hit = true;\n                break;",
                f"""{add("rejected_groups")} {add("rejected_lanes", "K")}
                hit = true; break;""",
            ),
            (
                "done += 1;",
                f"""done += 1;
            super::add({names.index("batch1")} + K - 1,1);
            if e.iter().any(|&z| lens[(z >> bits) as usize] == LONG) {{
                {add("long_batches")}
            }}
            for lane in lanes.iter() {{ super::LENGTHS[lane.seg as usize].fetch_add(1,super::Relaxed); }}""",
            ),
            (
                "any(|i| edges[j[i] as usize] & TAG != 0)",
                "any(|i| { " + add("final_any") + " edges[j[i] as usize] & TAG != 0 })",
            ),
        ],
    )
    # The original harness independently replays the restored table after the walk.
    with (snapshot / "src/open.rs").open("a") as f:
        f.write("static LENGTHS: [AtomicUsize;16] = [const { AtomicUsize::new(1) }; 16];\n")
        wrapper = (OPEN / "harness.rs").read_text()
        wrapper = wrapper.replace(
            "(s.retained, mark, bits)",
            "".join(f"add({names.index(k)},s.{k}); " for k in names[:7])
            + "(s.retained, mark, bits)",
        )
        wrapper = wrapper.replace(
            'println!("{counters:?}");',
            """
    assert_eq!(LENGTHS.iter().map(|c|c.load(Relaxed)).sum::<usize>(),m);
    add(%d,LENGTHS.iter().map(|c|c.load(Relaxed)).max().unwrap());
    println!("{counters:?}");
    println!("{:?}",EVENTS.iter().map(|c| c.load(Relaxed)).collect::<Vec<_>>());
"""
            % names.index("longest"),
        )
        f.write(wrapper)
    alter(snapshot / "src/lib.rs", [("\nmod open;", "\npub mod open;")])
    shutil.copyfile(OPEN / "driver.rs", snapshot / "examples/rounds_open.rs")
    for key in ("CARGO_TARGET_DIR", "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS"):
        os.environ.pop(key, None)
    assert subprocess.check_output(["rustc", "-V"], cwd=snapshot, text=True).startswith(
        "rustc 1.99.1 "
    )
    subprocess.run(
        ["cargo", "build", "--release", "--locked", "--example", "rounds_open"],
        cwd=snapshot,
        check=True,
    )
    return snapshot / "target/release/examples/rounds_open"


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("columns", type=Path)
    cli.add_argument("work", type=Path)
    cli.add_argument("--repo", type=Path, default=Path.cwd())
    args = cli.parse_args()
    work = args.work.resolve()
    work.mkdir()
    binary = instrument(args.repo.resolve(), work)
    manifest = json.loads((args.columns / "manifest.json").read_text())
    infos = {b["provenance"]["large_block_index"]: b for b in manifest["blocks"]}
    with (OPEN / "open.csv").open() as f:
        reference = {int(row["block"]): row for row in csv.DictReader(f)}
    for b in measure.blocks:
        info = infos[b]
        raw = (args.columns / info["file"]).read_bytes()
        n, p = len(raw), info["primary_index"]
        assert n == info["n"] and hashlib.sha256(raw).hexdigest() == info["sha256"]
        records, want = measure.prepare(raw, p)
        src, dst = work / "runs", work / "output"
        src.write_bytes(records)
        counters, observed = map(
            json.loads,
            subprocess.check_output([binary, src, str(n), str(p), dst], text=True).splitlines(),
        )
        assert (
            dst.read_bytes() == want
            and hashlib.sha256(want).hexdigest() == reference[b]["output_sha256"]
        )
        assert counters == [int(reference[b][k]) for k in measure.stats]
        assert len(observed) == len(names)
        v = dict(zip(names, observed))
        records, m, rejected, probes, long = counters[:5]
        assert v["launches"] == 16 and v["probes"] == probes
        assert v["rejected_lanes"] + v["final_any"] == rejected
        assert v["top_nodes"] == 2 * v["bottom_pairs"] + v["bottom_one"]
        assert m == 16 + sum(k * v[f"batch{k}"] for k in range(1, 5))
        batches = 16 + sum(v[f"batch{k}"] for k in range(1, 5))
        control = v["rejected_groups"] + v["final_any"] + probes
        row = dict(
            block=b,
            records=records,
            visits=m,
            long_words=long,
            **v,
            productive=batches,
            controls=control,
            edge_ticks=batches + control,
            spell_ticks=2 * batches + v["long_batches"],
            with_controls=2 * batches + v["long_batches"] + control,
            serial_spell=2 * m + long,
        )
        if b == measure.blocks[0]:
            writer = csv.DictWriter(sys.stdout, row.keys(), lineterminator="\n")
            writer.writeheader()
        writer.writerow(row)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Assertions required")
    main()
