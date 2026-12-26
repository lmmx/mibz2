"""F20. Compare only the three registered closing policies at the F19 choice pin."""

import argparse
import json

import batch
import direct
from check import streams
from codegen import DRIVER
from lab import CARGO_FILES, FLAGS, HERE, HOME, append, digest, edit, unpack
from mutants import compare
from stage import compile_arm

MODES = {"Range": 0, "Compact": 1, "Carry": 2}
NUMBERS = {"Range": "41", "Compact": "47", "Carry": "48"}
ROOT = HERE / "results/f20"
REF = "Offset"


def tree(arm, purpose, portable=False):
    return HOME / f"v6-{purpose}-{'portable-' if portable else ''}{arm}"


def label(arm, pair, layout):
    return f"handoff-{arm}-{pair}-{layout}"


def patch(src, arm):
    choices = json.loads((ROOT.parent / "f19/choice.json").read_bytes())
    selected = dict(zip(("ordinary", "compact", "carry"), NUMBERS.values(), strict=True))
    assert choices == selected
    batch.patch(src, REF)
    p = src / "src/open/out_tail_tour/program"
    base = p / "settled.rs"
    fold = p / "settled/fold.rs"
    vec = p / "settled/fold/vector_fold.rs"
    file = p / "settled/fold/framed.rs"
    prior = batch.tree(REF, "code")
    for path in [base, fold, vec, batch.kernel(src)]:
        assert digest(path) == digest(prior / path.relative_to(src))
    # One more record for the final start. The true maximum number of
    # actions still follows from the threshold and 256 entries per page.
    edit(base, "(TILE - 1) / (HEAD + 1) + PAGE_CODES;", "(TILE - 1) / (HEAD + 1) + PAGE_CODES + 1;")
    edit(base, "    let mut sum = !0;", "    let mut sum = fold::framed::State::new(!0);")
    old = "sum = fold::tile::<HEAD>(sum, dst.get(at..d)?, &marks[..used], &p.slots, k);"
    new = "sum.tile(dst, at, d, &mut marks, used, &p.slots, k)?;"
    s = base.read_text()
    assert s.count(old) == 2
    base.write_text(s.replace(old, new))
    edit(base, "    (d == p.len).then_some(!sum)", "    (d == p.len).then_some(!sum.current())")
    for item in ("static SEAM:", "const REVERSE:", "fn step(", "fn vector(", "fn regular("):
        edit(vec, "\n" + item, "\npub(super) " + item)
    for item in ("fn advance(", "fn group(", "fn regular("):
        edit(fold, "\n" + item, "\npub(super) " + item)
    append(fold, "pub(super) mod framed;")
    file.write_text((HERE / "framed.rs").read_text().replace("SQ_POLICY", str(MODES[arm])))
    for path in [base, fold, vec, file]:
        body = path.read_text()
        assert "#![forbid(unsafe_code)]" in body and "unsafe {" not in body
    assert digest(src / "Cargo.lock") == digest(HERE / "i9/Cargo.lock")


def prepare(arm, purpose, portable=False):
    src = tree(arm, purpose, portable)
    unpack(src, batch.BASE, *CARGO_FILES)
    patch(src, arm)
    (src / "src/bin").mkdir(exist_ok=True)
    code = DRIVER
    if purpose == "verify":
        batch.observe(src, REF)
        root = src / "src/open/out_tail_tour/program"
        append(root / "settled/fold/framed.rs", (HERE / "frame_edges.rs").read_text())
        edit(
            root / "settled.rs",
            "    group::batch_edges();",
            "    group::batch_edges();\n    fold::framed::check();",
        )
        code = "#![forbid(unsafe_code)]\nfn main(){mibz2::placed::contiguous::sq_verify()}\n"
    (src / "src/bin/sq_driver.rs").write_text(code)
    return src


def c02():
    items = (ROOT / "fixture-c02.txt").read_text().splitlines()[-2:]
    result = []
    for key, line in zip(("c02.bz2", "c02.raw"), items, strict=True):
        name, n, h = line.split()
        assert name == key and len(h) == 64 and int(n) == (HOME / key).stat().st_size
        result.append(h)
    return ("c02", "c02", 1, *result)


def check(exe, arm, pair, layout):
    name = label(arm, pair, layout)
    streams(exe, name, extra=(direct.C06, direct.C05, direct.C04, batch.c03(), c02()))
    file = HOME / name / "cases.tsv"
    record, key = compare(exe, file)
    assert file.read_bytes() == (HERE / "results/f4/cases.tsv").read_bytes()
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
