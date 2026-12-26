"""F32. Build only the command equality strategies chosen at 12099e106."""

from __future__ import annotations

import argparse
import json

import batch
import direct
import handoff
import page_trial
import tail_trial
from check import streams
from codegen import DRIVER
from lab import CARGO_FILES, FLAGS, HERE, HOME, digest, edit, run, unpack
from mutants import compare
from stage import compile_arm

MODES = ("NextZero", "OneElseFull", "PriorZero")
REF = "Offset"
ROOT = HERE / "results/f32"


def tree(arm, purpose, portable=False):
    return HOME / f"v10-{purpose}-{'portable-' if portable else ''}{arm}"


def label(arm, pair, l):
    return f"reuse-{arm}-{pair}-{l}"


def patch(src, arm):
    assert list(MODES) == json.loads((ROOT.parent / "f31/choice.json").read_bytes())["picked"]
    assert arm in MODES
    batch.patch(src, REF)
    base = src / "src/open"
    f = base / "interval_rle.rs"
    for path in (
        f,
        base / "sq_layout.rs",
        base / "sq_moment.rs",
        base / "out_tail_tour/program.rs",
        batch.kernel(src),
        base / "out_tail_tour/program/settled.rs",
    ):
        assert path.read_bytes() == (batch.tree(REF, "code") / path.relative_to(src)).read_bytes()
    before = ""
    states = ""
    if arm == "PriorZero":
        states = """
    // Every original ID in a validated hit fits the u16 dictionary.
    let mut last_code = u32::MAX;
    let mut last_position = 0;
    let mut last_letter = 0;
    let mut last_count = 0usize;"""
        before, after = (HERE / "reuse_prior.rs").read_text().split("// SQ_AFTER\n")
    else:
        after = (
            (HERE / "reuse_next.rs")
            .read_text()
            .replace("SQ_FULL", str(arm == "OneElseFull").lower())
        )
    edit(
        f,
        "    let nhits = o.rle_meta.hits.len();",
        """    let nhits = o.rle_meta.hits.len();
    // A merged entry still consumes one logical code per edited row.
    let mut remaining = stop.saturating_sub(saved_codes);"""
        + states,
    )
    edit(f, "        if o.lens.len() >= stop {", "        if remaining == 0 {")
    edit(
        f,
        "        let x = o.rle_meta.hits[i].row as usize;",
        """        remaining -= 1;
        let first = i;
        let x = o.rle_meta.hits[i].row as usize;""",
    )
    if before:
        edit(
            f,
            "        let orig_code = e >> bits;",
            "        let orig_code = e >> bits;\n" + before.rstrip(),
        )
    commit = "        o.edges[x] = ((new_code as u32) << bits) | (e & mask);"
    # The PriorZero fast path has an additional identical edge store.
    current = f.read_text()
    loc = current.rindex(commit) + len(commit)
    assert current[loc:].startswith("\n    }\n\n    if decline_reason")
    f.write_text(current[:loc] + "\n" + after.rstrip() + current[loc:])
    assert "#![forbid(unsafe_code)]" in f.read_text() and "unsafe {" not in f.read_text()
    assert digest(src / "Cargo.lock") == digest(HERE / "i9/Cargo.lock")


def prepare(arm, purpose, portable=False):
    src = tree(arm, purpose, portable)
    unpack(src, batch.BASE, *CARGO_FILES)
    patch(src, arm)
    (src / "src/bin").mkdir(exist_ok=True)
    main = DRIVER
    if purpose == "verify":
        from reuse_observe import observe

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
