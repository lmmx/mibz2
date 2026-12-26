#!/usr/bin/env python3
"""Build only isolated, untimed, sequential readers of published Buffer contents."""

import argparse
from pathlib import Path
import shutil
import subprocess as sp
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import inputs
import local
import stage

STOCK = "tape paged next segments slots widths long used pre runs cap header_cap dict_cap"
FILES = inputs.PRIMARY + inputs.GUARDS


def install(tree, arm):
    stage.stage(tree, arm, "audit", stage.BASE)
    src = tree / "src"
    tour = src / "open/out_tail_tour"
    p = tour / "program.rs"
    anchor = "        self.len = end;"
    s = stage.once(p.read_text(), anchor, anchor + "\n        stock::capture(m, pages);")
    p.write_text(s + "\nmod stock;\n")
    dst = tour / "program"
    dst.mkdir(exist_ok=True)
    shutil.copyfile(HERE / "stock.rs", dst / "stock.rs")
    p = src / "placed/contiguous.rs"
    s = stage.once(
        p.read_text(),
        '    println!("block bit end level',
        '    volume::headers();\n    println!("block bit end level',
    )
    s = stage.once(s, 'recovered keys probes");', f'recovered keys probes {STOCK}");')
    anchor = "        dst.resize(p.len, 0);"
    s = stage.once(s, anchor, "        let observed = volume::see(&buf, p);\n" + anchor)
    s = stage.once(
        s,
        '{route} {} {} {} {} {} {} {} {} {} {}",',
        '{route} {} {} {} {} {} {} {} {} {} {} {observed}",',
    )
    p.write_text(s + "\nmod volume;\n")
    shutil.copyfile(HERE / "buffer.rs", src / "placed/contiguous/volume.rs")


def build(tree, scratch, arm, layout):
    version = sp.check_output(["rustc", "-V"], cwd=tree, env=local.rust(layout), text=True)
    assert version.startswith("rustc 1.99.1 (58cf8f9c3 2026-10-13)")
    local.build(tree, layout, "stock", scratch / "out" / f"stock-build-{layout}-{arm}")


def run(scratch, arm, layout, names):
    binary = local.driver(scratch, "stock", arm, layout)
    folder = scratch / "out" / f"stock-{layout}"
    folder.mkdir(exist_ok=True)
    for name in names:
        print("checking", layout, arm, name, flush=True)
        prepared = scratch / "inputs"
        raw = prepared / f"{name}.raw"
        src = inputs.compressed(stage.ROOT / "corpora", scratch / "guards", prepared, name)
        assert src.is_file() and raw.is_file()
        with (folder / f"{name}-{arm}").open("x") as output:
            sp.run([binary, src, raw], stdout=output, check=True)


if __name__ == "__main__":
    assert __debug__
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("scratch", type=Path)
    cli.add_argument("phase", choices=["stage", "build", "run"])
    cli.add_argument("--arms", nargs="+", choices=local.ARMS, default=local.ARMS)
    cli.add_argument("--layouts", nargs="+", choices=local.LAYOUTS, default=local.LAYOUTS)
    cli.add_argument("--names", nargs="+", choices=FILES, default=FILES)
    args = cli.parse_args()
    scratch = args.scratch.resolve()
    for arm in args.arms:
        tree = scratch / "build" / ("stock-" + arm)
        if args.phase == "stage":
            install(tree, arm)
        else:
            for layout in args.layouts:
                print(args.phase, layout, arm, flush=True)
                if args.phase == "build":
                    build(tree, scratch, arm, layout)
                else:
                    run(scratch, arm, layout, args.names)
