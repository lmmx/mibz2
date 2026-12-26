"""F10. The original extent (O4) and the fixed front slab (F4h)."""
import argparse
import shutil

from check import streams
from codegen import DRIVER
from grouped import C06, patch as group_patch
from lab import BASE, CARGO_FILES, FLAGS, HERE, HOME, append, edit, unpack
from mutants import compare
from stage import compile_arm

ARMS = ("O4","F4h")
C05 = ("c05","c05",1,"16f02fd30dab36a24f4fb21ea0c11b025c6dee96d9547b8f06de181d62453c4b",
       "ecc24f4266f9daca01b07d45a36c450f79f16fa5a7bc2cbfc4ec01f428f3cf09")
AOT = 'all(target_arch = "x86_64", target_feature = "pclmulqdq", target_feature = "ssse3")'


def patch(src,arm):
    assert arm in ARMS
    group_patch(src,"AC8J")
    root=src/"src/open"
    module=root/"sq_layout.rs"
    shutil.copyfile(HERE/"ordinal_layout.rs",module)
    append(module,(HERE/"routing.rs").read_text())
    rle=root/"interval_rle.rs"
    text=rle.read_text()
    assert text.count("if code < 256 {")==3
    rle.write_text(text.replace("if code < 256 {","if lens[code as usize] == 1 {"))
    path=root/"out_tail_tour/program"
    f=path.with_suffix(".rs")
    edit(f,"    sq_packed: Vec<u8>,","""    sq_packed: Vec<u8>,
    sq_heads: Vec<settled::group::Front>,""")
    edit(f,"        self.sq_first = o.rle_meta.layout.first;","""        self.sq_first = if o.rle_meta.layout.certified {
            o.rle_meta.layout.first
        } else { 0 };""")
    s=path/"settled.rs"
    a=s.read_text()
    a=a[:a.index("pub(super) fn prepare(")]+(HERE/"ordinal_ready.rs").read_text()+"\n"+a[a.index("#[inline(never)]\nfn exact("):]
    s.write_text(a)
    edit(s,"mod group;","pub(super) mod group;")
    edit(s,"d += page(p, raw, dst.get_mut(d..)?, d - at, &mut marks, &mut used)?;",
         "d = page(p, raw, dst, d, at, &mut marks, &mut used)?;")
    g=path/"settled/group.rs"
    g.write_text((HERE/"ordinal_page.rs").read_text().replace("SQ_FIXED",str(arm=="F4h").lower()))
    folder=path/"settled/fold"
    folder.mkdir(exist_ok=True)
    fold=folder.with_suffix(".rs")
    orig=fold.read_text()
    # Dynamic-dispatch scalar witness uses the F4 expression. In
    # static builds substitute only the vector stepping function.
    beg=orig.index("#[inline(always)]\nfn vector(")
    seed=orig.index("#[inline(always)]\nfn action_seed(")
    reg=orig.index("#[inline(always)]\nfn regular(")
    end=orig.index("#[inline(always)]\nfn weighted_span(")
    tile=orig.index("#[inline]\npub(super) fn tile")
    tail=orig[tile:orig.index("    if HEAD == 128 {")]
    conditional=f"""
#[cfg({AOT})]
mod vector_fold;
#[cfg({AOT})]
use vector_fold::four;
#[cfg(not({AOT}))]
use scalar::four;
#[cfg(not({AOT}))]
mod scalar {{
    use super::*;
"""
    body=orig[beg:seed]+orig[reg:end].replace("fn four(","pub(super) fn four(")
    fold.write_text(orig[:beg]+orig[seed:reg]+conditional+body+"}\n"+tail+
                    "    four(s, dst, marks, slots)\n}\n")
    fast=folder/"vector_fold.rs"
    shutil.copyfile(HERE/"vector_fold.rs",fast)
    for added in (module,s,g,fold,fast):
        assert "#![forbid(unsafe_code)]" in added.read_text() and "unsafe {" not in added.read_text()


def observe(src):
    root=src/"src"
    append(root/"lib.rs","pub(crate) mod sq;")
    stats=(HERE/"stats.rs").read_text()
    (root/"sq.rs").write_text(stats[:stats.index("pub fn fold(")] + stats[stats.index("pub fn end()"):])
    append(root/"placed/contiguous.rs",(HERE/"verify.rs").read_text())
    p=root/"open/out_tail_tour/program"
    append(p/"settled.rs",(HERE/"ordinal_edges.rs").read_text())
    append(p.with_suffix(".rs"),"pub(crate) fn sq_edges() { settled::sq_edges(); }")
    append(root/"open/sq_layout.rs",(HERE/"ordinal_limits.rs").read_text())
    append(root/"open.rs","pub(crate) fn sq_edges() { sq_layout::check(); out_tail_tour::program::sq_edges(); }")


def tree(arm,purpose,portable=False):
    return HOME/f"v3-{purpose}-{'portable-' if portable else ''}{arm}"


def prepare(arm,purpose,portable=False):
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
    return f"wire-{arm}-{pair}-{layout}"


def validate(exe,arm,pair,layout):
    name=check_name(arm,pair,layout)
    streams(exe,name,extra=(C06,C05))
    dest=HOME/name/"cases.tsv"
    result,key=compare(exe,dest)
    print(name,result,key,flush=True)
    assert dest.read_bytes()==(HERE/"results/f4/cases.tsv").read_bytes()


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("purpose",choices=["code","verify"])
    p.add_argument("--arm",nargs="+",choices=ARMS,default=list(ARMS))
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
