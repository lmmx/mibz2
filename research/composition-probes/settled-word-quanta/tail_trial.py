"""F26. Three isolated siblings of F17 Offset, selected at 8e7c028a5."""

from __future__ import annotations

import argparse
import json

import batch
import direct
import handoff
import page_trial
from check import streams
from codegen import DRIVER
from lab import CARGO_FILES, FLAGS, HERE, HOME, append, digest, edit, unpack
from mutants import compare
from stage import compile_arm

ROOT = HERE / "results/f26"
REF = "Offset"
MODES = {"D32Q": (True, False), "S64": (False, True), "D32Q_S64": (True, True)}


def tree(arm, purpose, portable=False):
    return HOME / f"v8-{purpose}-{'portable-' if portable else ''}{arm}"


def label(arm, pair, layout):
    return f"tail-{arm}-{pair}-{layout}"


def prepare_extent(src):
    f = batch.kernel(src)
    edit(f, "pub(in crate::open) struct Front {", "#[repr(C)]\npub(in crate::open) struct Front {")
    edit(
        f,
        "    pub(super) n: u16,",
        """    pub(super) n: u16,
    pub(super) rounded: u16,
    pub(super) at: u32,""",
    )
    common = src / "src/open/out_tail_tour/program/settled.rs"
    edit(
        common,
        "                    n: 0,",
        """                    n: 0,
                    rounded: 0,
                    at: 0,""",
    )
    edit(
        common,
        '                count("unused_heads", 1);',
        """                count("unused_heads", 1);
                count("extent_written", 1);""",
    )
    edit(
        common,
        """                bytes: head,
                n: n as u16,""",
        """                bytes: head,
                n: n as u16,
                // The checked word is at most 16,384 bytes.
                // first came from this slot's zero-extended u32.
                rounded: ((n + 63) & !63) as u16,
                at: first as u32,""",
    )
    edit(
        common,
        '            count("made_heads", 1);',
        """            count("made_heads", 1);
            count("extent_written", 1);""",
    )


def patch(src, arm):
    choices = json.loads((ROOT.parent / "f25/choice.json").read_bytes())
    assert [choices[k] for k in ("field", "loop", "both")] == list(MODES)
    field, counted = MODES[arm]
    batch.patch(src, REF)
    file = batch.kernel(src)
    common = src / "src/open/out_tail_tour/program/settled.rs"
    for path in [file, common, common.parent / "settled/fold.rs"]:
        assert path.read_bytes() == (batch.tree(REF, "code") / path.relative_to(src)).read_bytes()
    if field:
        prepare_extent(src)
        load = """    let at = head.at as usize;
    let end = usize::from(head.rounded);
    let _ = code;
    #[cfg(feature = "sq-count")]
    {
        let (a, b) = extent(p.slots.get(code)?);
        assert_eq!((a, b - a, (b - a + 63) & !63), (at, n, end));
        count("extent_consumed", 1);
    }"""
        edit(file, "count, exact, extent, Action", "count, exact, Action")
        load = load.replace("= extent(", "= super::extent(")
    else:
        load = """    let at = extent(p.slots.get(code)?).0;
    let end = (n + 63) & !63;"""
    code = (HERE / "tail_kernel.rs").read_text()
    assert code.count("// SQ_LOAD") == 1
    code = code.replace("    // SQ_LOAD", load)
    s = file.read_text()
    a = s.index("#[inline(always)]\nfn first(")
    b = s.index("#[inline(never)]\npub(super) fn page", a)
    file.write_text(
        s[:a] + f"const COUNTED: bool = {str(counted).lower()};\n\n" + code + "\n" + s[b:]
    )
    edit(
        file,
        "        let (at, n) = first(p, code as usize, &mut view[pos..pos + HEAD])?;",
        """        let head = read_head(p, code as usize, &mut view[pos..pos + HEAD])?;
        let n = usize::from(head.n);""",
    )
    edit(
        file,
        "extend(p, code as usize, at, n, dst.get_mut(d..)?)?;",
        "continue_word(p, code as usize, head, dst.get_mut(d..)?)?;",
    )
    for path in [file, common]:
        assert "#![forbid(unsafe_code)]" in path.read_text() and "unsafe {" not in path.read_text()
    assert digest(src / "Cargo.lock") == digest(HERE / "i9/Cargo.lock")


def prepare(arm, purpose, portable=False):
    src = tree(arm, purpose, portable)
    unpack(src, batch.BASE, *CARGO_FILES)
    patch(src, arm)
    (src / "src/bin").mkdir(exist_ok=True)
    code = DRIVER
    if purpose == "verify":
        batch.observe(src, REF)
        edges = (HERE / "tail_edges.rs").read_text()
        details = (HERE / "extent_edges.rs").read_text() if MODES[arm][0] else ""
        assert edges.count("// SQ_FIELDS") == 1
        append(batch.kernel(src), edges.replace("// SQ_FIELDS", details))
        # Reuse the independently checked page construction and CRC
        # from F23. Here the control borrows a view per run.
        tests = (HERE / "page_edges.rs").read_text()
        tests = tests.replace("fn page_edges()", "fn tail_page_edges()").replace(
            "extent(", "super::extent("
        )
        tests = tests.replace(
            'assert_eq!(get("window_open") + get("window_reuse"), get("views"));',
            'assert_eq!(get("indexed_lines"), usize::from(COUNTED) * get("continuation64"));',
        )
        tests = tests.replace("window_open", "views").replace("window_negative_mark", "clamp")
        tests = tests.replace("negative-bias marks", "clamped views").replace("negative", "clamped")
        tests = tests.replace("repeated rebases", "multi-view cases")
        assert "window_" not in tests and "indexed_lines" in tests
        append(batch.kernel(src), tests)
        edit(
            src / "src/open/out_tail_tour/program/settled.rs",
            "    group::batch_edges();",
            "    group::batch_edges();\n    group::tail_edges();",
        )
        code = "#![forbid(unsafe_code)]\nfn main(){mibz2::placed::contiguous::sq_verify()}\n"
    (src / "src/bin/sq_driver.rs").write_text(code)
    return src


def c00():
    manifest = (ROOT / "fixture-c00.txt").read_text().splitlines()[-2:]
    hashes = []
    for key, line in zip(("c00.bz2", "c00.raw"), manifest, strict=True):
        got, n, h = line.split()
        assert key == got and int(n) == (HOME / key).stat().st_size and len(h) == 64
        hashes.append(h)
    return ("c00", "c00", 1, *hashes)


def check(exe, arm, pair, layout):
    name = label(arm, pair, layout)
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
            c00(),
        ),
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
