#!/usr/bin/env python3
"""Build isolated failure-injection observers and their reference data."""

import argparse
import bz2
from pathlib import Path
import shutil
import subprocess as sp
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import inputs
import local
import stage

EDGE = "page-limit"
FILES = [EDGE, *inputs.PRIMARY, *inputs.GUARDS]
PAGES = """        crate::open::gate::page_check(
            o.rle_meta.enabled, self.len, n, pages * U16_PAGE_BYTES,
            m <= (1usize << bits)
                && pages < usize::from(NONE_PAGE)
                && o.lens.len() <= stop as usize,
        );
"""


def install(tree, arm):
    """Add observers to the pinned audit build without changing its writers."""
    stage.stage(tree, arm, "audit", stage.BASE)
    src = tree / "src"
    p = src / "open.rs"
    code = p.read_text()
    for name, entry in [
        (
            "try_program",
            "if gate::enter_runs(self.open.rle_meta.enabled, plan.len) { return None; }",
        ),
        ("try_program_ranks", "gate::enter_ranks(self.open.rle_meta.enabled, plan.len);"),
    ]:
        start = code.index(f"    pub(crate) fn {name}(")
        i = code.index("    ) -> Option<usize> {\n", start)
        j = code.index("\n    }", i)
        body = "\n        " + entry + code[code.index("\n", i) : j]
        if name == "try_program_ranks":
            anchor = "        let (stats, root, bits) = built?;"
            body = stage.once(
                body,
                anchor,
                anchor
                + "\n        if gate::wired(self.open.rle_meta.enabled, plan.len) { return None; }",
            )
        code = code[: code.index("\n", i)] + body + code[j:]
    p.write_text(code + "\npub(crate) mod gate;\n")
    shutil.copyfile(HERE / "gate.rs", src / "open/gate.rs")

    p = src / "open/out_tail_tour/program.rs"
    anchor = "        if m > (1usize << bits)"
    code = stage.once(p.read_text(), anchor, PAGES + anchor)
    anchor = "        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;"
    p.write_text(
        stage.once(
            code,
            anchor,
            anchor
            + "\n        if crate::open::gate::taped(o.rle_meta.enabled, self.len) { return None; }",
        )
    )
    p = src / "placed/contiguous.rs"
    p.write_text(
        stage.once(
            p.read_text(),
            (stage.HERE / "blocks.rs").read_text(),
            "mod recovery;\npub use recovery::audit_blocks;\n",
        )
    )
    shutil.copyfile(HERE / "recovery.rs", src / "placed/contiguous/recovery.rs")


def prepare(scratch):
    """Alternate short and long reference windows within one bzip2 stream."""
    d = scratch / "inputs"
    raw = d / "wikidata.raw"
    row = (stage.HERE / "results-S/manifest.txt").read_text().splitlines()[1].split()
    assert row[0] == "wikidata" and inputs.digest(raw) == row[-1]
    truth = d / f"{EDGE}.raw"
    compressed = d / f"{EDGE}.bz2"
    with raw.open("rb") as source, truth.open("xb") as reference, compressed.open("xb") as out:
        for i in range(128):
            for size, level in [(66_560 + (i % 4) * 1024, 1), (440_000, 5)]:
                source.seek(i * 1_500_000)
                block = source.read(size)
                assert len(block) == size
                encoded = bz2.compress(block, compresslevel=level)
                reference.write(bz2.decompress(encoded))
                out.write(encoded)
    print(
        EDGE,
        compressed.stat().st_size,
        truth.stat().st_size,
        inputs.digest(compressed),
        inputs.digest(truth),
    )


def run(scratch, arm, layout, names):
    """Check sequentially so that all attempts use one worker and one carrier."""
    binary = local.driver(scratch, "retry", arm, layout)
    folder = scratch / "out" / f"retry-{layout}"
    folder.mkdir(exist_ok=True)
    for name in names:
        print("checking", layout, arm, name, flush=True)
        prepared = scratch / "inputs"
        raw = prepared / f"{name}.raw"
        src = (
            prepared / f"{EDGE}.bz2"
            if name == EDGE
            else inputs.compressed(stage.ROOT / "corpora", scratch / "guards", prepared, name)
        )
        assert src.is_file() and raw.is_file()
        with (folder / f"{name}-{arm}").open("x") as output:
            sp.run([binary, src, raw], stdout=output, check=True)


if __name__ == "__main__":
    assert __debug__
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("scratch", type=Path)
    cli.add_argument("phase", choices=["prepare", "stage", "build", "run"])
    cli.add_argument("--arms", nargs="+", choices=local.ARMS, default=local.ARMS)
    cli.add_argument("--layouts", nargs="+", choices=local.LAYOUTS, default=local.LAYOUTS)
    cli.add_argument("--names", nargs="+", choices=FILES, default=FILES)
    args = cli.parse_args()
    scratch = args.scratch.resolve()
    if args.phase == "prepare":
        prepare(scratch)
        sys.exit(0)
    for arm in args.arms:
        tree = scratch / "build" / ("retry-" + arm)
        if args.phase == "stage":
            install(tree, arm)
            continue
        for layout in args.layouts:
            print(args.phase, layout, arm, flush=True)
            if args.phase == "build":
                version = sp.check_output(
                    ["rustc", "-V"], cwd=tree, env=local.rust(layout), text=True
                )
                assert version.strip() == "rustc 1.99.1 (58cf8f9c3 2026-10-13)"
                log = scratch / "out" / f"retry-build-{layout}-{arm}"
                local.build(tree, layout, "retry", log)
            else:
                run(scratch, arm, layout, args.names)
