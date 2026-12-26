"""Build F7 in disposable trees. Verifier and release codegen are distinct."""
import argparse
import shutil

from codegen import DRIVER
from lab import BASE, CARGO_FILES, FLAGS, HERE, HOME, append, edit, run, unpack
from stage import compile_arm, patch as settled_patch
from check import streams
from mutants import compare

NAMES = ("AC8J", "DB8J")
C06 = ("c06", "c06", 1, "c5389ce48bf807c6183723cc1db9b785d7a967eb5e823b00b15d237148e98ef6",
       "2acc9cb7cee4d45121340ef6a8d93c592993a3b855d943a9ac6eaa19a060e89d")


def patch(src, arm):
    assert arm in NAMES
    settled_patch(src, "J129")
    root = src/"src/open"
    module = root/"sq_layout.rs"
    module.write_text((HERE/"layout.rs").read_text().replace("SQ_STRIPES",str(arm=="AC8J").lower()))
    append(root.with_suffix(".rs"), "mod sq_layout;")
    if arm=="AC8J":
        append(module,(HERE/"routing.rs").read_text())
        main=root.with_suffix(".rs")
        edit(main,"!lanes::fits(false, self.lens.len(), m, bits)",
             "!lanes::fits(false, sq_layout::construction_words(self, m, bits), m, bits)")
        edit(main,"""        let xor = !lanes::fits(wide, self.lens.len(), m, bits);
        if QUEUE && !wide""","""        let xor = !lanes::fits(wide, sq_layout::construction_words(self, m, bits), m, bits);
        if QUEUE && !wide""")
    rle = root/"interval_rle.rs"
    edit(rle, "pub(crate) struct RleMeta {",
         "pub(crate) struct RleMeta {\n    pub(super) layout: super::sq_layout::Layout,")
    edit(rle, "            valid: false,", "            valid: false,\n            layout: Default::default(),")
    edit(rle, "        self.valid = false;", "        self.valid = false;\n        self.layout.clear();")
    edit(rle, "            decline_reason = 4;", """            o.rle_meta.layout.exhausted = true;
            decline_reason = 4;""")
    seal = root/"endpoint/out_scratch_flat.rs"
    old = """        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
        let mut cursors = [0; 256];
        let mut id = L::next(live, 0, 0);"""
    edit(seal, old, """        if collect_meta {
            rle_meta.layout.begin(inline16, lens);
        }
""" + old)
    edit(seal, "            rle_meta.valid = true;", """            let bits = (u32::BITS - k.saturating_sub(1).leading_zeros()).max(1);
            let stop = (u32::MAX >> bits).min(u16::MAX as u32) as usize;
            rle_meta.layout.assign(stop, inline16, lens, bands, &mut rle_meta.interior_bands);
            rle_meta.valid = true;""")
    p = root/"out_tail_tour/program"
    f = p.with_suffix(".rs")
    edit(f, "use super::super::{interval_rle, Kernel};", "use super::super::{sq_layout, Kernel};")
    edit(f, "    sq_ready: bool,", """    sq_ready: bool,
    sq_first: usize,
    sq_packed: Vec<u8>,""")
    edit(f, "interval_rle::edited_length(o, n, m, root, bits)", "sq_layout::edit(o, n, m, root, bits)")
    edit(f, '        self.sq_ready = cfg!(feature = "spell-inline-long")',
         """        self.sq_first = o.rle_meta.layout.first;
        if sq_layout::STRIPES {
            std::mem::swap(&mut self.sq_packed, &mut o.rle_meta.layout.packed);
        }
        self.sq_ready = self.sq_first > 0 && cfg!(feature = "spell-inline-long")""")
    s = p/"settled.rs"
    edit(s, "mod fold;", "mod fold;\nmod group;\nuse group::page;")
    edit(s, "fn page(\n", "fn exact(\n")
    edit(s, '            count("short_visits", 1);', """            count("short_visits", 1);
            count("exact_short", 1);""")
    edit(s, '        count("long_visits", 1);', """        count("long_visits", 1);
        count("exact_long", 1);""")
    edit(s, "    for (slot, &width) in p.slots.iter_mut().zip(&p.widths) {",
         """    if p.sq_first == 0 || p.sq_first > p.slots.len() {
        return false;
    }
    for (slot, &width) in p.slots[p.sq_first..].iter_mut().zip(&p.widths[p.sq_first..]) {""")
    shutil.copyfile(HERE/"group.rs",p/"settled/group.rs")
    for added in (module, s, p/"settled/fold.rs", p/"settled/group.rs"):
        assert "#![forbid(unsafe_code)]" in added.read_text() and "unsafe {" not in added.read_text()


def tree(arm, purpose, portable=False):
    revision="v2r" if arm=="AC8J" else "v2"
    return HOME/f"{revision}-{purpose}-{'portable-' if portable else ''}{arm}"


def observe(src):
    root=src/"src"
    append(root/"lib.rs","pub(crate) mod sq;")
    stats=(HERE/"stats.rs").read_text()
    (root/"sq.rs").write_text(stats[:stats.index("pub fn fold(")] + stats[stats.index("pub fn end()"):])
    append(root/"placed/contiguous.rs",(HERE/"verify.rs").read_text())
    p=root/"open/out_tail_tour/program"
    append(p/"settled.rs",(HERE/"group_edges.rs").read_text())
    append(p.with_suffix(".rs"),"pub(crate) fn sq_edges() { settled::sq_edges(); }")
    append(root/"open/sq_layout.rs",(HERE/"layout_edges.rs").read_text())
    append(root/"open.rs","pub(crate) fn sq_edges() { sq_layout::check(); out_tail_tour::program::sq_edges(); }")


def prepare(arm, purpose, portable=False):
    src=tree(arm,purpose,portable)
    unpack(src,BASE,*CARGO_FILES)
    patch(src,arm)
    (src/"src/bin").mkdir(exist_ok=True)
    code=DRIVER
    if purpose=="verify":
        observe(src)
        code="#![forbid(unsafe_code)]\nfn main(){mibz2::placed::contiguous::sq_verify()}\n"
    (src/"src/bin/sq_driver.rs").write_text(code)
    return src


def check_name(arm,pair,layout):
    prefix="checked" if arm=="AC8J" else "check"
    return f"{prefix}-{arm}-{pair}-{layout}"


def validate(exe, arm, layout, pair):
    name=check_name(arm,pair,layout)
    streams(exe,name,extra=(C06,))
    dest=HOME/name/"cases.tsv"
    result, key=compare(exe,dest)
    print(name,result,key,flush=True)
    assert dest.read_bytes()==(HERE/"results/f4/cases.tsv").read_bytes()


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("purpose", choices=["code","verify"])
    p.add_argument("--arm",nargs="+",choices=NAMES, default=list(NAMES))
    p.add_argument("--layout",nargs="+",choices=FLAGS, default=list(FLAGS))
    p.add_argument("--portable",action="store_true")
    p.add_argument("--prepare",action="store_true")
    p.add_argument("--existing",action="store_true")
    p.add_argument("--compile-only",action="store_true")
    args=p.parse_args()
    pair="portable" if args.portable else "aot"
    for arm in args.arm:
        src=tree(arm,args.purpose,args.portable) if args.existing else prepare(arm,args.purpose,args.portable)
        if not args.prepare:
            for layout in args.layout:
                if not args.existing:
                    exe=compile_arm(src,layout,not args.portable,args.purpose=="verify")
                else:
                    exe=src/f"target-{pair}-{layout}/release/sq_driver"
                if args.purpose=="verify" and not args.compile_only:
                    validate(exe,arm,layout,pair)


if __name__=="__main__":
    main()
