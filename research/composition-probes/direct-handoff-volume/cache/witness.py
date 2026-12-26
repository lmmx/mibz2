#!/usr/bin/env python3
"""Reconstruct the active masks per block on an unmodified AVX2 writer."""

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


def prepare(tree):
    """Use the exact S patch and existing link oracle before installing the observer."""
    stage.stage(tree, "s", "audit", stage.BASE)
    lib = tree / "src/open.rs"
    with lib.open("a") as f:
        f.write("\nmod mask_witness;\n")
    root = lib.with_suffix("")
    assert not (root / "mask_witness.rs").exists()
    (root / "mask_witness").mkdir()
    shutil.copyfile(HERE / "mask_witness.rs", root / "mask_witness.rs")
    shutil.copyfile(HERE / "choice.rs", root / "mask_witness/choice.rs")
    p = root / "links_audit.rs"
    mark = "    assert!(seen.iter().all(|x| *x));"
    p.write_text(
        stage.once(
            p.read_text(),
            mark,
            mark
            + """
    if recovered {
        super::mask_witness::witness(k, out, heads, spill, cursors, bits, m);
    }""",
        )
    )


def run(root, layout):
    """Verify the original block certificates and every output, preserving lane counters."""
    out = root / "out" / f"mask-{layout}"
    out.mkdir()
    for name in local.COUNTED:
        data = inputs.compressed(stage.ROOT / "corpora", root / "guards", root / "inputs", name)
        raw = root / "inputs" / (name + ".raw")
        with (out / name).open("xb") as log, (out / (name + ".lanes")).open("xb") as events:
            sp.run(
                [local.driver(root, "mask", "s", layout), data, raw],
                stdout=log,
                stderr=events,
                check=True,
            )
        sp.run(["cmp", root / "out" / f"blocks-{layout}" / f"{name}-s", out / name], check=True)
        print("checked", layout, name, flush=True)


if __name__ == "__main__":
    assert __debug__
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("scratch", type=Path)
    p.add_argument("phase", choices=["stage", "build", "run"])
    p.add_argument("--layouts", nargs="+", choices=local.LAYOUTS, default=local.LAYOUTS)
    a = p.parse_args()
    root = a.scratch.resolve()
    tree = root / "build/mask-s"
    if a.phase == "stage":
        prepare(tree)
    else:
        for layout in a.layouts:
            if a.phase == "build":
                print("building", layout, flush=True)
                local.build(tree, layout, "mask", root / f"out/mask-build-{layout}")
            else:
                run(root, layout)
