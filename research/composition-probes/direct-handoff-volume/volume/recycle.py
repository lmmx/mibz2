#!/usr/bin/env python3
"""Instrument the order of reusable tape storage on a temporary source tree."""

import argparse
from itertools import product
from pathlib import Path
import shutil
import subprocess as sp

from build import HERE, inputs, local, stage

GRID = [
    *product(["wikidata", "wikidata-x4", "held-256"], [1, 8, 10, 20]),
    ("wikidata-distinct", 10),
]


def install(tree, arm):
    """Keep carrier, job, queue rule and writable storage unchanged."""
    stage.stage(tree, arm, "bare", stage.BASE)
    shutil.copyfile(HERE / "verify.rs", tree / "examples/handoff.rs")
    tour = tree / "src/open/out_tail_tour"
    (tour / "program").mkdir(exist_ok=True)
    shutil.copyfile(HERE / "capture.rs", tour / "program/capture.rs")
    p = tour / "program.rs"
    s = p.read_text()
    for mark, addition in [
        ("        if m < N ||", "        capture::begin(scratch, m);"),
        ("        self.len = end;", "        capture::end(scratch, pages);"),
    ]:
        s = stage.once(s, mark, addition + "\n" + mark)
    p.write_text(s + "\nmod capture;\n")
    pool = tree / "src/placed/contiguous"
    shutil.copyfile(HERE / "order.rs", pool / "order.rs")
    p = pool.with_suffix(".rs")
    s = p.read_text()
    for mark, replacement in [
        ("    free: Vec<Buffer>,", "    free: Vec<Buffer>,\n    trace: order::Trace,"),
        (
            "            free: Vec::new(),",
            "            free: Vec::new(),\n            trace: order::Trace::new(count),",
        ),
        (
            "            free: self.free,",
            "            free: self.free,\n            trace: self.trace,",
        ),
        ("fn take(&self) -> Option<Work<'a>>", "fn take(&self, slot: usize) -> Option<Work<'a>>"),
        (
            "return Some(Work::Finish(buf, dst, plan.crc));",
            "st.trace.claim(slot, i, &buf);\n                return Some(Work::Finish(buf, dst, plan.crc));",
        ),
        (
            "return Some(Work::Plan(n, st.free.pop().unwrap_or_default()));",
            "let buf = st.free.pop().unwrap_or_default();\n                st.trace.assign(slot, n, &buf);\n                return Some(Work::Plan(n, buf));",
        ),
        ("        decoder: &mut Decoder,", "        decoder: &mut Decoder,\n        slot: usize,"),
        ("while let Some(job) = self.take()", "while let Some(job) = self.take(slot)"),
        (
            "st.plans[i] = Some(plan);",
            "st.trace.publish(slot, i, &buf, plan);\n                    st.plans[i] = Some(plan);",
        ),
        (
            "self.state.lock().unwrap().free.push(buf);",
            "let mut st = self.state.lock().unwrap();\n                    st.trace.release(slot, &buf);\n                    st.free.push(buf);",
        ),
        ("fn epoch<'b>(&mut self, state:", "fn epoch<'b>(&mut self, mut state:"),
        (
            "        let pool = Pool {",
            "        state.trace.epoch(self.decoders.len());\n        let pool = Pool {",
        ),
        ("let run = |decoder: &mut Decoder|", "let run = |decoder: &mut Decoder, slot: usize|"),
        ("&self.levels, self.k, decoder)", "&self.levels, self.k, decoder, slot)"),
        ("for decoder in others {", "for (j, decoder) in others.iter_mut().enumerate() {"),
        (
            ".spawn_scoped(scope, || run(decoder))",
            ".spawn_scoped(scope, move || run(decoder, j+1))",
        ),
        ("            run(primary);", "            run(primary, 0);"),
    ]:
        s = stage.once(s, mark, replacement)
    p.write_text(s + "\nmod order;\n")
    p = pool / "budget.rs"
    p.write_text(
        stage.once(
            p.read_text(), "    drop(carry);", "    carry.trace.dump(&bits);\n    drop(carry);"
        )
    )


def observe(root, layout, arm):
    """Require complete reference equality in each subprocess."""
    driver = local.driver(root, "recycle", arm, layout)
    out = root / "out" / f"recycle-{layout}-{arm}"
    out.mkdir()
    for item in dict.fromkeys(x for x, _ in GRID):
        data = inputs.compressed(stage.ROOT / "corpora", root / "guards", root / "inputs", item)
        raw = root / "inputs" / f"{item}.raw"
        lines = (stage.HERE / "results-S/manifest.txt").read_text().splitlines()
        (r,) = [x.split() for x in lines if x.startswith(item + " ")]
        assert r[3:] == [inputs.digest(data), inputs.digest(raw)]
        for name, width in GRID:
            if item != name:
                continue
            path = out / f"{item}-{width}"
            with path.open("x") as f:
                sp.run([driver, data, raw, str(width)], stdout=f, check=True)
            lines = path.read_text().splitlines()
            assert lines[0].startswith("epoch 0 ") and lines[-1] == f"checked {width} {r[2]}"
            print("verified", layout, arm, item, width, flush=True)


if __name__ == "__main__":
    assert __debug__
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("root", type=Path)
    cli.add_argument("phase", choices=["stage", "build", "run"])
    cli.add_argument("--layouts", nargs="+", choices=local.LAYOUTS, default=local.LAYOUTS)
    cli.add_argument("--arms", nargs="+", choices=local.ARMS, default=local.ARMS)
    args = cli.parse_args()
    root = args.root.resolve()
    for arm in args.arms:
        tree = root / "build" / f"recycle-{arm}"
        if args.phase == "stage":
            install(tree, arm)
        else:
            for layout in args.layouts:
                print(args.phase, arm, layout, flush=True)
                if args.phase == "build":
                    local.build(
                        tree, layout, "recycle", root / "out" / f"recycle-build-{layout}-{arm}"
                    )
                else:
                    observe(root, layout, arm)
