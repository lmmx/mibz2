"""F13. Direct short assignment plus raw or final weighted CRC seeds."""
import argparse
import shutil
from check import streams
from codegen import DRIVER
from grouped import C06
from lab import FLAGS, HERE, HOME, CARGO_FILES, append, edit, unpack
from latest import NOW
from mutants import compare
from stage import compile_arm, dependency
from wire import patch as apply_wire, C05, AOT

ARMS=("FIUW8","FWUW8","OIUW8")


def seal(root):
    s=root/"endpoint/out_scratch_flat.rs"
    edit(s,"""        if collect_meta {
            rle_meta.layout.begin(inline16, lens);
        }
        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);""","""
        let direct=collect_meta && rle_meta.layout.begin(
            live_nodes_words / L::STRIDE, inline16, lens);
        if !direct {
            begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
        }""")
    edit(s,"""                let code = if wlen == 0 {
                    a as u32""","""                let code = if wlen == 0 {
                    a as u32 + if direct { 512 } else { 0 }""")
    edit(s,"""                    arr[wlen] = a as u8;
                    let code = lens.len() as u32;
                    if collect_meta {""","""                    arr[wlen] = a as u8;
                    let code = if direct {
                        rle_meta.layout.insert(arr, (wlen+1) as u8, inline16, lens)
                    } else {
                        let code=lens.len() as u32;
                        inline16.push(arr);
                        lens.push((wlen+1) as u8);
                        code
                    };
                    if collect_meta {""")
    edit(s,"""                    inline16.push(arr);
                    lens.push((wlen + 1) as u8);
                    code
                } else {
                    let start = spelling.len();
                    spelling.extend_from_slice(tape.bytes(p, wlen));""","""                    code
                } else {
                    let start = spelling.len();
                    spelling.extend_from_slice(tape.bytes(p, wlen));""")
    # Miss in the tiny LONG table and no table at all use the same
    # two outputs. A hit inherits the first slot and its packed flags.
    edit(s,"""                            let flags = if collect_meta {
                                super::super::interval_rle::scan_long_word_flags(bytes)
                            } else {
                                0
                            };
                            let code = lens.len() as u32;
                            inline16
                                .push(super::super::long_slot(start as u32, spelling.len() as u32));""",
         """                            let mut slot=super::super::long_slot(start as u32,spelling.len() as u32);
                            let flags = if collect_meta {
                                super::super::sq_moment::at_seal(direct,bytes,&mut slot)
                            } else { 0 };
                            let code=lens.len() as u32;
                            inline16.push(slot);""")
    edit(s,"""                        let flags = if collect_meta {
                            let bytes = &spelling[start..];
                            super::super::interval_rle::scan_long_word_flags(bytes)
                        } else {
                            0
                        };
                        let code = lens.len() as u32;
                        inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));""",
         """                        let mut slot=super::super::long_slot(start as u32,spelling.len() as u32);
                        let flags = if collect_meta {
                            super::super::sq_moment::at_seal(direct,&spelling[start..],&mut slot)
                        } else { 0 };
                        let code=lens.len() as u32;
                        inline16.push(slot);""")
    edit(s,"rle_meta.layout.assign(stop,","rle_meta.layout.finish(stop,")


def finish(root):
    p=root/"out_tail_tour/program"
    f=p.with_suffix(".rs")
    edit(f,"    sq_first: usize,", """    sq_first: usize,
    sq_raw_end: usize,
    sq_high: usize,""")
    edit(f,"        self.sq_first = if o.rle_meta.layout.certified {","""        self.sq_raw_end=o.rle_meta.layout.raw_end;
        self.sq_first = if o.rle_meta.layout.certified {""")
    s=p/"settled.rs"
    edit(s,"    for (slot, &width) in p.slots[p.sq_first..]","""    let mut maximum=HEAD;
    for (no,(slot, &width)) in p.slots[p.sq_first..]""")
    edit(s,"        .zip(&p.widths[p.sq_first..])","        .zip(&p.widths[p.sq_first..]).enumerate()")
    edit(s,"""        if n > HEAD {
            let z = fold::seed(bytes, k);
            slot[8..].copy_from_slice(&z.to_le_bytes());
        }
    }
    count("ready", 1);""","""        maximum=maximum.max(n);
        if n > HEAD {
            if !crate::open::sq_moment::JOIN || p.sq_first+no >= p.sq_raw_end {
                let (z,_) = crate::open::sq_moment::compute::<false>(bytes);
                slot[8..].copy_from_slice(&z.to_le_bytes());
            } else {
                count("retained_seed",1);
            }
            count("final_words",1);
            count("final_bytes",n);
        }
    }
    p.sq_high=(maximum+63)&!63;
    count("high",p.sq_high);
    count("ready", 1);""")
    g=p/"settled/group.rs"
    a=g.read_text()
    a=a[:a.index("    if let Some(tail) = dst.get_mut(HEAD..end) {")]+"""    let tail=dst.get_mut(HEAD..end)?;
    let src=p.long.get(at+HEAD..at+end)?;
    for (to,from) in tail.chunks_exact_mut(64).zip(src.chunks_exact(64)) {
        to[32..].copy_from_slice(&from[32..]);
        to[..32].copy_from_slice(&from[..32]);
    }
    count("stores_long",end-HEAD);
    count("continuation64",(end-HEAD)/64);
"""+a[a.index("    Some(())"):]
    g.write_text(a.replace("dst.len() - d >= 4096 + HEAD","dst.len() - d >= 4096 + p.sq_high"))
    fold=p/"settled/fold.rs"
    a=fold.read_text()
    a=a[:a.index("#[inline]\npub(super) fn seed(")]+a[a.index("#[inline(always)]\nfn action_seed("):]
    a=a[:a.index("static BACK:")]+a[a.index("const fn ramp()"):]
    for name in ("const fn ramp()", "static MASK:", "fn times("):
        a=a.replace(name, f"#[cfg(not({AOT}))]\n"+name)
    fold.write_text(a)


C04=("c04","c04",1,
     "c63509f1c0ec504a555de0e9e4b8771a42cccd634407690f1cb608460183df7d",
     "9c0208011b09648e604410f35db8d8eb5c728e1d164eac91348637907fad953c")


def patch(src,arm):
    if arm=="control":
        dependency(src)
        return
    assert arm in ARMS
    apply_wire(src,"F4h" if arm[0]=="F" else "O4")
    root=src/"src/open"
    append(root.with_suffix(".rs"),"mod sq_moment;")
    m=root/"sq_moment.rs"
    m.write_text((HERE/"moment.rs").read_text().replace("SQ_AOT",AOT)
                 .replace("SQ_JOIN",str(arm[1]=="I").lower()))
    shutil.copyfile(HERE/"direct_layout.rs",root/"sq_layout.rs")
    seal(root)
    finish(root)
    for path in (m,root/"sq_layout.rs",root/"out_tail_tour/program/settled/group.rs"):
        assert "#![forbid(unsafe_code)]" in path.read_text() and "unsafe {" not in path.read_text()


def observe(src,arm):
    root=src/"src"
    append(root/"lib.rs","pub(crate) mod sq;")
    stats=(HERE/"stats.rs").read_text()
    (root/"sq.rs").write_text(stats[:stats.index("pub fn fold(")] + stats[stats.index("pub fn end()"):])
    c=root/"placed/contiguous.rs"
    append(c,(HERE/"verify.rs").read_text())
    if arm=="control":
        append(root/"open.rs","pub(crate) fn sq_edges() {}")
        return
    p=root/"open/out_tail_tour/program"
    append(p/"settled.rs",(HERE/"ordinal_edges.rs").read_text())
    append(p.with_suffix(".rs"),"pub(crate) fn sq_edges() { settled::sq_edges(); }")
    append(root/"open/sq_layout.rs",(HERE/"direct_limits.rs").read_text())
    append(root/"open/sq_moment.rs",(HERE/"moment_oracle.rs").read_text())
    append(root/"open.rs","""pub(crate) fn sq_edges() {
    sq_moment::check(false);
    sq_layout::check();
    out_tail_tour::program::sq_edges();
}
pub(crate) fn sq_deep(){sq_moment::check(true);}""")
    edit(c,'        "edges" => crate::open::sq_edges(),',
         '        "edges" => crate::open::sq_edges(),\n        "deep" => crate::open::sq_deep(),')


def tree(arm,purpose,portable=False):
    return HOME/f"v4-{purpose}-{'portable-' if portable else ''}{arm}"


def prepare(arm,purpose,portable=False):
    src=tree(arm,purpose,portable)
    unpack(src,NOW,*CARGO_FILES)
    patch(src,arm)
    (src/"src/bin").mkdir(exist_ok=True)
    code=DRIVER
    if purpose=="verify":
        observe(src,arm)
        code="#![forbid(unsafe_code)]\nfn main(){mibz2::placed::contiguous::sq_verify()}\n"
    (src/"src/bin/sq_driver.rs").write_text(code)
    return src


def check_name(arm,pair,layout):
    return f"direct-{arm}-{pair}-{layout}"


def validate(exe,arm,pair,layout):
    name=check_name(arm,pair,layout)
    streams(exe,name,extra=(C06,C05,C04))
    dest=HOME/name/"cases.tsv"
    result,key=compare(exe,dest)
    print(name,result,key,flush=True)
    assert dest.read_bytes()==(HERE/"results/f4/cases.tsv").read_bytes()


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("purpose",choices=["code","verify"])
    p.add_argument("--arm",nargs="+",choices=(*ARMS,"control"),default=list(ARMS))
    p.add_argument("--layout",nargs="+",choices=FLAGS,default=list(FLAGS))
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
                    validate(exe,arm,pair,layout)


if __name__=="__main__":
    main()
