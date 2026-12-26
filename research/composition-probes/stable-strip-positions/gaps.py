"""Insert a raw-gap producer and a complete cold F03 recovery on a disposable export."""
from e7 import OSF,replace
import positions
from positions import ROOT,RANKS

def builder(text,arm,mode):
    pos=text.index("pub(super) fn position_nodes(")
    first=text.rindex("#[inline(",0,pos)
    old=text[pos:]
    assert old.rstrip().endswith("(last + 1, widest)\n}")
    sig=old[:old.index("    let most")]
    head=old[len(sig):old.index("    // Write both neighbours")]
    emit=old[old.index("    // Write both neighbours"):old.index("    // Every crossing")]
    window=old[old.index("    // Every crossing"):old.index("    let raw = ")]
    l=old[old.index("    let raw = "):old.index("    let domain_end = ")]
    close=old[old.index("    // The retained primary guarantees"):old.index("    let images = Images")]
    after=old[old.index("    let images = Images"):]
    original=replace(old,"pub(super) fn position_nodes(","fn recover_positions(")
    original=replace(original,"    // COUNTERS","    // RECOVERY_COUNTERS")
    attr="#[inline(never)]" if mode=="sim" else "#[inline(always)]"
    wrapper=attr+"\n#[allow(clippy::too_many_arguments)]\n"+sig.replace("-> (u32, u32)", "-> (u32, u32, u32)")+"""
    if let Some(triple) = project_gaps(ns,n,m,thin,thick,strips_raw,hdr,a,tape_limit,meta) {
        return triple;
    }
    // All tentative work is confined to the scratch and retained starts.
    // Recompute F03, including the original width, on every failed guard.
    let (slots, width) = recover_positions(ns,n,m,thin,thick,strips_raw,hdr,a,tape_limit,meta);
    (slots,width,0)
}
"""
    start="#[inline(always)]\n#[allow(clippy::too_many_arguments)]\n"+sig.replace(
        "pub(super) fn position_nodes(","fn project_gaps(").replace("-> (u32, u32)", "-> Option<(u32, u32, u32)>")
    head+="""    if ns == 0 { return None; }
    let mut removed = 0u32;
"""
    after=replace(after,"    (last + 1, widest)","    Some((last + 1, widest, removed))")
    body=(ROOT/(arm+".rs")).read_text()
    if arm=="x72":
        head=replace(head,"let (mut last, mut prev, mut tail) = (0u32, 0u32, 0u32);","let mut last = 0u32;")
        emit=emit[emit.index("    // The provisional"):]
        l=replace(l,"            emit!(from - x, 0, 0);\n            bottom!(last);",
                  "            descriptor!(from);")
        l=replace(l,"        emit!(n - x, 0, 0);\n        bottom!(last);","        descriptor!(n);")
    else:
        assert arm=="c71"
        boundary=body.index("    let mut count")
        head+=body[:boundary]
        body=body[boundary:]
        l=replace(l,"            bottom!(last);","            bottom!(last);\n            witness!(from,from-x);")
        l=replace(l,"        emit!(n - x, 0, 0);\n        bottom!(last);","""        emit!(n - x, 0, 0);
        bottom!(last);
        witness!(n,n-x);""")
        body=replace(body,"    // CLOSE",close.rstrip())
    body=replace(body,"    // L_ORDER",l.rstrip())
    candidate=start+head+emit+window+body+after
    suffix=wrapper+"\n"+candidate+"\n#[cold]\n#[inline(never)]\n#[allow(clippy::too_many_arguments)]\n"+original
    assert "unsafe" not in suffix
    return text[:first]+suffix


def install(src,change,append,mode,arm):
    positions.install(src,change,append,mode,"f03")
    f=src/RANKS
    f.write_text(builder(f.read_text(),arm,mode))
    p=src/OSF
    t=p.read_text()
    ix=t.index('        let direct = rank.map(|(m, thick, borrowed)| {')
    begin=t.rindex('        #[cfg(feature = "retained-ranks")]',0,ix)
    end=t.index("        let (mut remaining, mut steps) = (n, 0);",ix)+len("        let (mut remaining, mut steps) = (n, 0);")
    unit=t[begin:end]
    assert "unsafe" not in unit
    unit=replace(unit,"                let result = retained::position_nodes(","                let (count, width, skip) = retained::position_nodes(")
    unit=replace(unit,"                // CHECK_NODES","""                let result = (count, width);
                removed_mass = skip;
                // CHECK_NODES""")
    unit=replace(unit,"let (mut remaining, mut steps) = (n, 0);",
                 "let (mut remaining, mut steps) = (n - removed_mass, 0);")
    p.write_text(t[:begin]+"        let mut removed_mass = 0u32;\n"+unit+t[end:])
