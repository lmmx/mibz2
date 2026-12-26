"""F23. Retain the same post-edit output proof across more than one grouped LONG."""

from __future__ import annotations

import argparse
import json
import textwrap

import batch
import direct
import handoff
from check import streams
from codegen import DRIVER
from lab import CARGO_FILES, FLAGS, HERE, HOME, append, digest, edit, unpack
from mutants import compare
from stage import compile_arm

ROOT = HERE / "results/f23"
REF = "Offset"
MODES = {"W64": 0, "LB64": 1, "TB64": 2}


def tree(arm, purpose, portable=False):
    return HOME / f"v7-{purpose}-{'portable-' if portable else ''}{arm}"


def label(arm, pair, layout):
    return f"page-{arm}-{pair}-{layout}"


def patch(src, arm):
    assert json.loads((ROOT.parent / "f22/choice.json").read_bytes()) == list(MODES)
    batch.patch(src, REF)
    f = batch.kernel(src)
    base = batch.kernel(batch.tree(REF, "code"))
    assert digest(f) == digest(base)
    s = f.read_text()
    left = s.index("    let last = dst.len().saturating_sub(VIEW);")
    end = s.index("    if !raw.is_empty() {", left)
    run = s[s.index("        macro_rules! one {", left) : s.index("        d = base + off;", left)]
    template = (HERE / "page_window.rs").read_text()
    assert template.count("SQ_GROUP_RUN") == template.count("SQ_MODE") == 1
    body = template.replace("SQ_MODE", str(MODES[arm])).replace(
        "            // SQ_GROUP_RUN\n", textwrap.indent(run, "    ")
    )
    f.write_text(s[:left] + body + s[end:])
    assert "#![forbid(unsafe_code)]" in f.read_text() and "unsafe {" not in f.read_text()
    assert digest(src / "Cargo.lock") == digest(HERE / "i9/Cargo.lock")


def prepare(arm, purpose, portable=False):
    src = tree(arm, purpose, portable)
    unpack(src, batch.BASE, *CARGO_FILES)
    patch(src, arm)
    (src / "src/bin").mkdir(exist_ok=True)
    code = DRIVER
    if purpose == "verify":
        batch.observe(src, REF)
        append(batch.kernel(src), (HERE / "page_edges.rs").read_text())
        edit(
            src / "src/open/out_tail_tour/program/settled.rs",
            "    group::batch_edges();",
            "    group::batch_edges();\n    group::page_edges();",
        )
        code = "#![forbid(unsafe_code)]\nfn main(){mibz2::placed::contiguous::sq_verify()}\n"
    (src / "src/bin/sq_driver.rs").write_text(code)
    return src


def c01():
    manifest = (ROOT / "fixture-c01.txt").read_text().splitlines()[-2:]
    hashes = []
    for key, line in zip(("c01.bz2", "c01.raw"), manifest, strict=True):
        got, n, h = line.split()
        assert key == got and int(n) == (HOME / key).stat().st_size and len(h) == 64
        hashes.append(h)
    return ("c01", "c01", 1, *hashes)


def check(exe, arm, pair, layout):
    name = label(arm, pair, layout)
    streams(
        exe, name, extra=(direct.C06, direct.C05, direct.C04, batch.c03(), handoff.c02(), c01())
    )
    path = HOME / name / "cases.tsv"
    record, key = compare(exe, path)
    assert path.read_bytes() == (ROOT.parent / "f4/cases.tsv").read_bytes()
    print(name, record, key, flush=True)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("purpose", choices=["code", "verify"])
    p.add_argument("--arm", nargs="+", choices=MODES, default=list(MODES))
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    p.add_argument("--portable", action="store_true")
    p.add_argument("--existing", action="store_true")
    p.add_argument("--compile-only", action="store_true")
    p.add_argument("--prepare", action="store_true")
    p.add_argument("--edges", action="store_true")
    a = p.parse_args()
    pair = "portable" if a.portable else "aot"
    for arm in a.arm:
        src = (tree if a.existing else prepare)(arm, a.purpose, a.portable)
        if a.prepare:
            continue
        for layout in a.layout:
            if a.existing:
                exe = src / f"target-{pair}-{layout}/release/sq_driver"
            else:
                exe = compile_arm(src, layout, not a.portable, a.purpose == "verify")
            if a.purpose == "verify" and not a.compile_only:
                if a.edges:
                    from lab import run

                    run(exe, "edges")
                else:
                    check(exe, arm, pair, layout)


if __name__ == "__main__":
    main()
