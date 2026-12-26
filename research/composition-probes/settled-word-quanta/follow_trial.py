"""F35. Build only the two follower consumers chosen at b7c94b612."""

from __future__ import annotations

import argparse

import batch
import direct
import handoff
import page_trial
import tail_trial
from check import streams
from codegen import DRIVER
from follow_patch import MODES, patch
from lab import CARGO_FILES, FLAGS, HERE, HOME, run, unpack
from mutants import compare
from stage import compile_arm

ROOT = HERE / "results/f35"


def tree(arm, purpose, portable=False):
    return HOME / f"v11-{purpose}-{'portable-' if portable else ''}{arm}"


def label(arm, pair, l):
    return f"follow-{arm}-{pair}-{l}"


def prepare(arm, purpose, portable=False):
    src = tree(arm, purpose, portable)
    unpack(src, batch.BASE, *CARGO_FILES)
    patch(src, arm)
    (src / "src/bin").mkdir(exist_ok=True)
    main = DRIVER
    if purpose == "verify":
        from follow_observe import observe

        observe(src, arm)
        main = "#![forbid(unsafe_code)]\nfn main(){mibz2::placed::contiguous::sq_verify()}\n"
    (src / "src/bin/sq_driver.rs").write_text(main)
    return src


def check(exe, arm, pair, l):
    name = label(arm, pair, l)
    streams(
        exe,
        name,
        extra=(
            direct.C06,
            direct.C05,
            direct.C04,
            batch.c03(),
            handoff.c02(),
            page_trial.c01(),
            tail_trial.c00(),
        ),
    )
    path = HOME / name / "cases.tsv"
    result, key = compare(exe, path)
    assert path.read_bytes() == (ROOT.parent / "f4/cases.tsv").read_bytes()
    print(name, result, key, flush=True)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("purpose", choices=("code", "verify"))
    p.add_argument("--arm", nargs="+", choices=MODES, default=MODES)
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    p.add_argument("--prepare", action="store_true")
    p.add_argument("--edges", action="store_true")
    p.add_argument("--portable", action="store_true")
    p.add_argument("--existing", action="store_true")
    p.add_argument("--compile-only", action="store_true")
    a = p.parse_args()
    ROOT.mkdir(exist_ok=True)
    pair = "portable" if a.portable else "aot"
    for arm in a.arm:
        src = (tree if a.existing else prepare)(arm, a.purpose, a.portable)
        if a.prepare:
            continue
        for l in a.layout:
            if a.existing:
                exe = src / f"target-{pair}-{l}/release/sq_driver"
            else:
                exe = compile_arm(src, l, not a.portable, a.purpose == "verify")
            if a.purpose == "verify" and not a.compile_only:
                if a.edges:
                    run(exe, "edges")
                else:
                    check(exe, arm, pair, l)
