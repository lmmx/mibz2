"""F29. Two approaches to retaining a class overflow. Selected at 4bf55f00c."""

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
from lab import CARGO_FILES, FLAGS, HERE, HOME, append, digest, edit, unpack
from mutants import compare
from stage import compile_arm

ROOT = HERE / "results/f29"
REF = "Offset"
MODES = ("Heads1024", "OmitPair")


def tree(arm, purpose, portable=False):
    return HOME / f"v9-{purpose}-{'portable-' if portable else ''}{arm}"


def label(arm, pair, layout):
    return f"spill-{arm}-{pair}-{layout}"


def retain(layout):
    edit(
        layout,
        """    // Only after the editor has accepted. IDs above SLOTS of any
    // raw short must already have disabled certification. The revert
    // vector has one entry per new code and one per affected row.""",
        """    // Every failed placement already has a unique initialized slot.
    // Admit those exceptions under a cap on physical suffix entries.
    // Keep every prior success, even on a larger dictionary.""",
    )
    edit(
        layout,
        "        if !self.certified {",
        """        let allow = self.first == SLOTS && slots.len() <= SLOTS + 1024;
        self.certified |= allow;
        if !self.certified {""",
    )
    edit(
        layout,
        '                count("edit_overflow", 1);',
        """                count("edit_overflow", 1);
                if allow {
                    continue;
                }""",
    )


def omit(layout, editor):
    edit(
        layout,
        """            self.certified = false;
            count("seal_overflow", 1);""",
        """            // Remains in the physical suffix until emission.
            count("seal_overflow", 1);""",
    )
    code = layout.read_text()
    a = code.index("    // Only after the editor has accepted.")
    b = code.index("    fn exchange(", a)
    code = code[:a] + code[b:]
    a = code.index("    if ans.is_some() {")
    b = code.index("    ans\n}", a)
    layout.write_text(
        code[:a]
        + """    if ans.is_some() && o.rle_meta.layout.certified {
        count("certified", 1);
    }
"""
        + code[b:]
    )
    edit(
        editor,
        "    let nhits = o.rle_meta.hits.len();",
        """    let nhits = o.rle_meta.hits.len();
    // Keep charging each distinct edited row against the original stop.
    // Dense retry has no alias prefix. The saved edge is always logged.
    let mut remaining = stop.saturating_sub(saved_codes);
    let aliases = o.rle_meta.layout.first == super::sq_layout::SLOTS;""",
    )
    edit(editor, "        if o.lens.len() >= stop {", "        if remaining == 0 {")
    edit(
        editor,
        "        let x = o.rle_meta.hits[i].row as usize;",
        "        remaining -= 1;\n        let x = o.rle_meta.hits[i].row as usize;",
    )
    edit(editor, "        let new_code = o.lens.len();\n", "")
    edit(
        editor,
        """        o.lens.push(len_tag);
        o.inline16.push(slot);""",
        """        let new_code = if aliases && elen <= 1 {
            // Both the ordinary and packed dictionaries already contain
            // this spelling. In particular, 256 has zero committed bytes.
            if elen == 0 {
                #[cfg(feature = "sq-count")]
                crate::sq::inc("alias_zero", 1);
                256
            } else {
                #[cfg(feature = "sq-count")]
                crate::sq::inc("alias_byte", 1);
                512 + usize::from(slot[0])
            }
        } else {
            let code = o.lens.len();
            o.lens.push(len_tag);
            o.inline16.push(slot);
            code
        };""",
    )


def patch(src, arm):
    assert json.loads((ROOT.parent / "f28/choice.json").read_bytes())["picked"] == list(MODES)
    batch.patch(src, REF)
    group = batch.kernel(src)
    root = src / "src/open"
    common = root / "out_tail_tour/program/settled.rs"
    layout = root / "sq_layout.rs"
    editor = root / "interval_rle.rs"
    changed = [group, common, layout, editor]
    for path in [*changed, common.parent / "settled/fold.rs"]:
        assert path.read_bytes() == (batch.tree(REF, "code") / path.relative_to(src)).read_bytes()
    if arm == "Heads1024":
        retain(layout)
    elif arm == "OmitPair":
        omit(layout, editor)
    else:
        raise ValueError(arm)
    edit(
        common,
        """            // Every such suffix entry has already been redirected. The
            // original slot remains live for the scalar route.
            if group::FIXED {
                p.sq_heads.push(group::Front {
                    bytes: [0; HEAD],
                    n: 0,
                });
                count("unused_heads", 1);
            }""",
        """            // A short can legitimately retain its suffix address.
            // Keep initialized overstore bytes and its true committed
            // width. The exact suffix continues to use the ordinary slot.
            if width as usize > INLINE || !group::FIXED {
                return false;
            }
            let mut bytes = [0; HEAD];
            bytes[..INLINE].copy_from_slice(slot);
            p.sq_heads.push(group::Front {
                bytes,
                n: u16::from(width),
            });
            count("short_heads", 1);""",
    )
    edit(
        group,
        """        debug_assert!(n > INLINE);
        count("stores_long", HEAD);
        count("long_visits", 1);""",
        """        debug_assert!(n <= super::MAX_WORD);
        count("stores_long", HEAD);
        #[cfg(feature = "sq-count")]
        if n <= INLINE {
            count("promoted", 1);
            count("promoted_zero", usize::from(n == 0));
            count("short_visits", 1);
        } else {
            count("long_visits", 1);
        }""",
    )
    for path in changed:
        assert "#![forbid(unsafe_code)]" in path.read_text() and "unsafe {" not in path.read_text()
    assert digest(src / "Cargo.lock") == digest(HERE / "i9/Cargo.lock")


def page_checks():
    tests = (HERE / "page_edges.rs").read_text()
    tests = tests.replace(
        "        assert!(super::prepare(&mut p, k));",
        """        let mut spills = Vec::new();
        for width in 0..=INLINE {
            spills.push(p.slots.len() as u16);
            p.slots.push([37 + 9 * width as u8; INLINE]);
            p.widths.push(width as u8);
        }
        assert!(super::prepare(&mut p, k));
        for (n,&id) in spills.iter().enumerate() {
            let pos = id as usize - SLOTS;
            let f = &p.sq_heads[pos];
            assert_eq!(f.n as usize,n);
            assert_eq!(f.bytes[..INLINE],p.slots[id as usize]);
            assert!(f.bytes[INLINE..].iter().all(|&x|x==0));
        }""",
    ).replace(
        'assert_eq!(get("window_open") + get("window_reuse"), get("views"));',
        """if codes.len() < 32 && codes.iter().any(|&x| x >= spills[0]) {
                let fast = slack == VIEW;
                let zero = codes.contains(&spills[0]);
                assert_eq!(get("promoted"), usize::from(fast)*8);
                assert_eq!(get("promoted_zero"), usize::from(fast && zero)*8);
                assert_eq!(get("short_visits")+get("long_visits"),codes.len());
            }""",
    )
    tests = tests.replace(
        "        for a in 0..64 {",
        """        for (i,&spill) in spills.iter().enumerate(){
            for lane in 0..8 {
                let mut seq=vec![wide;lane];
                seq.extend([spill;8]);
                seq.extend([top,wide,zero,wide,single,zero,wide,single,wide]);
                check(&seq,prior,0,0,(i+lane)%64);
                check(&seq,prior,0,VIEW,(i*7+lane)%64);
            }
        }
        for a in 0..64 {""",
    )
    tests = tests.replace("window_open", "views").replace("window_negative_mark", "clamp")
    tests = tests.replace("negative-bias marks", "clamped views").replace("negative", "clamped")
    tests = tests.replace("repeated rebases", "multi-view cases")
    assert "window_" not in tests and "promoted_zero" in tests
    return tests


def observe(src, arm):
    batch.observe(src, REF)
    group = batch.kernel(src)
    common = src / "src/open/out_tail_tour/program/settled.rs"
    layout = src / "src/open/sq_layout.rs"
    omit_pair = arm == "OmitPair"
    s = layout.read_text()
    if omit_pair:
        s = s[: s.index("fn empty_edits() {")]
        s = s.replace("    empty_edits();\n", "")
        s = s.replace(
            "} else if prior == 0 || (prior == 169 && row == 10) {",
            "} else if !OMIT && (prior == 0 || (prior == 169 && row == 10)) {",
        )
    else:
        s = s.replace(
            "    assert!(l.first > 0);",
            """    assert!(l.first > 0);
    l.redirect(18, &mut [], slots, widths, &[]);""",
        )
    layout.write_text(s)
    edit(
        layout,
        "    assert_eq!(o.rle_meta.layout.certified, prior == 0);",
        "    assert!(o.rle_meta.layout.certified);",
    )
    edit(
        layout,
        "    exact_classes();",
        "    exact_classes();\n    spill_limits();\n    many_empty();",
    )
    limits = (HERE / "spill_limits.rs").read_text()
    assert limits.count("// SQ_REDIRECT_WITNESS") == 1
    if omit_pair:
        limits = limits.replace("// SQ_REDIRECT_WITNESS", "").replace(
            "let mut edges = vec!", "let edges = vec!"
        )
    else:
        limits = limits.replace(
            "// SQ_REDIRECT_WITNESS",
            "l.redirect(18, &mut edges, &mut slots, &mut tags, &[(0,17)]);",
        )
    append(layout, f"const OMIT: bool = {str(omit_pair).lower()};\n\n" + limits)
    edit(
        common,
        """            if n <= 16 {
                assert_eq!(id as usize >> 9, n);""",
        """            if n <= 16 && usize::from(id) < crate::open::sq_layout::SLOTS {
                assert_eq!(id as usize >> 9, n);""",
    )
    edit(
        common,
        """                assert!(id as usize >= crate::open::sq_layout::SLOTS);""",
        """                assert!(id as usize >= crate::open::sq_layout::SLOTS);
                assert_eq!(usize::from(p.sq_heads[id as usize - crate::open::sq_layout::SLOTS].n),n);""",
    )
    edit(
        common,
        "// Deliberate per-class overflow stays on the ordinary fallback.",
        "// Exercise both fallback and admitted per-class overflows.",
    )
    append(group, page_checks())
    edit(common, "    group::batch_edges();", "    group::batch_edges();\n    group::page_edges();")


def prepare(arm, purpose, portable=False):
    src = tree(arm, purpose, portable)
    unpack(src, batch.BASE, *CARGO_FILES)
    patch(src, arm)
    (src / "src/bin").mkdir(exist_ok=True)
    code = DRIVER
    if purpose == "verify":
        observe(src, arm)
        code = "#![forbid(unsafe_code)]\nfn main(){mibz2::placed::contiguous::sq_verify()}\n"
    (src / "src/bin/sq_driver.rs").write_text(code)
    return src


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
            tail_trial.c00(),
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
