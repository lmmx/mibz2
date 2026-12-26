"""F17. Only replace the inner short group of the F13 survivor in scratch."""

from __future__ import annotations

import argparse

import direct
from check import streams
from codegen import DRIVER
from lab import CARGO_FILES, FLAGS, HERE, HOME, append, digest, edit, unpack
from mutants import compare
from stage import compile_arm

REF = "FIUW8"
MODES = {"Offset": 0, "Vector": 1, "Repeat": 2}
BASE = direct.NOW
ROOT = HERE / "results/f17"


def tree(arm, purpose, portable=False):
    return HOME / f"v5-{purpose}-{'portable-' if portable else ''}{arm}"


def label(arm, pair, layout):
    return f"batch-{arm}-{pair}-{layout}"


def kernel(src):
    return src / "src/open/out_tail_tour/program/settled/group.rs"


def patch(src, arm):
    direct.patch(src, REF)
    f = kernel(src)
    assert f.read_bytes() == kernel(direct.tree(REF, "code")).read_bytes()
    template = (HERE / "batch_group.rs").read_text().replace("SQ_PROBE", str(MODES[arm]))
    extra, body = template.split("// SQ_GROUP_START\n")
    v = f.read_text()
    left = v.index("        let ex = 'run: loop {")
    right = v.index("        d = base + off;", left)
    f.write_text(v[:left] + body + v[right:] + "\n" + extra)
    assert "#![forbid(unsafe_code)]" in f.read_text() and "unsafe {" not in f.read_text()
    assert digest(src / "Cargo.lock") == digest(HERE / "i9/Cargo.lock")


def observe(src, arm):
    direct.observe(src, REF)
    append(kernel(src), (HERE / "batch_edges.rs").read_text())
    f = src / "src/open/out_tail_tour/program/settled.rs"
    edit(f, "pub(crate) fn sq_edges() {", "pub(crate) fn sq_edges() {\n    group::batch_edges();")


def prepare(arm, purpose, portable=False):
    src = tree(arm, purpose, portable)
    unpack(src, BASE, *CARGO_FILES)
    patch(src, arm)
    (src / "src/bin").mkdir(exist_ok=True)
    code = DRIVER
    if purpose == "verify":
        observe(src, arm)
        code = "#![forbid(unsafe_code)]\nfn main(){mibz2::placed::contiguous::sq_verify()}\n"
    (src / "src/bin/sq_driver.rs").write_text(code)
    return src


def c03():
    lines = (ROOT / "fixture-c03.txt").read_text().splitlines()[-2:]
    result = []
    for key, line in zip(("c03.bz2", "c03.raw"), lines, strict=True):
        name, n, h = line.split()
        assert key == name and (HOME / key).stat().st_size == int(n) and len(h) == 64
        result.append(h)
    return ("c03", "c03", 1, *result)


def check(exe, arm, pair, layout):
    name = label(arm, pair, layout)
    streams(exe, name, extra=(direct.C06, direct.C05, direct.C04, c03()))
    path = HOME / name / "cases.tsv"
    record, key = compare(exe, path)
    assert path.read_bytes() == (HERE / "results/f4/cases.tsv").read_bytes()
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
                check(exe, arm, pair, layout)


if __name__ == "__main__":
    main()
