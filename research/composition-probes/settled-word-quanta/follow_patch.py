"""F35. Seal one optional middle row and verify the final ID before consuming."""

import json

import batch
from follow_mass import ROOT
from follow_options import rules
from lab import HERE, digest, edit

MODES = ("Many", "Look8")
REF = "Offset"


def middle(f, start, stop, replacement):
    text = f.read_text()
    x = text.index(start)
    y = text.index(stop, x)
    f.write_text(text[:x] + replacement + text[y:])


def patch(src, arm):
    assert (
        arm in MODES and list(MODES) == json.loads((ROOT / "choice.json").read_bytes())["selected"]
    )
    selected = next(f for f in rules() if f.key == arm)
    batch.patch(src, REF)
    base = src / "src/open"
    seal = base / "endpoint/out_scratch_flat.rs"
    moment = base / "sq_moment.rs"
    program = base / "out_tail_tour/program.rs"
    settle = program.with_suffix("") / "settled.rs"
    group = batch.kernel(src)
    unchanged = (
        base / "interval_rle.rs",
        base / "sq_layout.rs",
        settle.with_suffix("") / "fold.rs",
    )
    for f in (seal, moment, program, settle, group, *unchanged):
        assert f.read_bytes() == (batch.tree(REF, "code") / f.relative_to(src)).read_bytes()

    # Only the arguments to two safe calls after elimination change.
    original = seal.read_text()
    for spelling in ("bytes", "&spelling[start..]"):
        pre = f"sq_moment::at_seal(direct,{spelling},&mut slot"
        edit(seal, pre + ")", pre + ",dst,width)")
    assert seal.read_text().replace("&mut slot,dst,width)", "&mut slot)") == original
    edit(
        moment,
        "pub(super) fn at_seal(active: bool, a: &[u8], slot: &mut [u8; 16]) -> u8 {",
        """pub(super) fn at_seal(active: bool, a: &[u8], slot: &mut [u8; 16], dst: u32, span: u32) -> u8 {""",
    )
    edit(
        moment,
        "        super::interval_rle::scan_long_word_flags(a)\n    }\n}",
        """        // This arm owns no retained seed. Both coordinates
        // are bounded by the band partition of a <=900000-row block.
        if active {
            let middle = if span >= SQ_CUT { dst + span / 2 + 1 } else { 0 };
            slot[8..12].copy_from_slice(&middle.to_le_bytes());
        }
        super::interval_rle::scan_long_word_flags(a)
    }
}""".replace("SQ_CUT", str(selected.cut)),
    )
    edit(
        program,
        "settled::prepare(self, Kernels::detect())",
        "settled::prepare(self, Kernels::detect(), &o.edges[..m], bits)",
    )
    edit(
        settle,
        "//! The only input to preparation is the *edited* dictionary, after capture.",
        "//! Read the edited dictionary and sample the restored links before transfer.",
    )
    edit(
        settle,
        "pub(super) fn prepare(p: &mut Program, k: Kernels) -> bool {",
        (HERE / "follow_payload.rs").read_text()
        + """
pub(super) fn prepare(p: &mut Program, k: Kernels, links: &[u32], bits: u32) -> bool {""",
    )
    middle(
        settle,
        "    for (no,(slot, &width))",
        "        if width != LONG",
        """    for i in p.sq_first..p.slots.len() {
        let width = p.widths[i];
        let slot = &p.slots[i];
""",
    )
    edit(
        settle,
        "                    n: 0,",
        "                    key: 0,\n                    sizes: [0; 2],",
    )
    middle(
        settle,
        "            // The final initialized pad",
        '            count("made_heads", 1);',
        """            // The 111 initialized pad bytes cover even the last
            // 17-byte head. Only sizes[take] bytes can commit.
            let mut head: [u8; HEAD] = p.long[first..first + HEAD].try_into().unwrap();
            let mut key = 0;
            let mut sizes = [n as u8; 2];
            if n > HEAD {
                key = u16::MAX;
                sizes = (n as u16).to_le_bytes();
            } else if n < HEAD && i < p.sq_raw_end {
                count("tested", 1);
                if let Some((id,extra)) = propose(p, slot, tape, links, bits, &mut head[n..]) {
                    key = id;
                    sizes[1] = (n + extra) as u8;
                }
            }
            p.sq_heads.push(group::Front { bytes: head, key, sizes });
""",
    )
    edit(settle, "p.sq_first+no >= p.sq_raw_end", "i >= p.sq_raw_end")
    edit(
        settle,
        "                slot[8..].copy_from_slice(&z.to_le_bytes());",
        "                p.slots[i][8..].copy_from_slice(&z.to_le_bytes());",
    )
    middle(
        group,
        "pub(in crate::open) struct Front",
        "#[inline(always)]\nfn extend",
        (HERE / "follow_front.rs").read_text().replace("SQ_LOOK", str(arm == "Look8").lower())
        + "\n",
    )
    edit(
        group,
        "                    break $exit Some(code);",
        """                    let hint = if LOOK {
                        if $i < 7 { peek(&$line[2 * $i + 2..]) } else { peek(raw) }
                    } else {
                        0
                    };
                    break $exit Some((code, hint));""",
    )
    middle(
        group,
        "        let Some(code) = ex",
        "    }\n    if !raw.is_empty() {",
        (HERE / "follow_exit.rs").read_text(),
    )
    for f in unchanged:
        assert f.read_bytes() == (batch.tree(REF, "code") / f.relative_to(src)).read_bytes()
    for f in (moment, settle, group):
        assert "#![forbid(unsafe_code)]" in f.read_text() and "unsafe {" not in f.read_text()
    assert digest(src / "Cargo.lock") == digest(HERE / "i9/Cargo.lock")
