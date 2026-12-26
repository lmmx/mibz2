"""Prepare only safe position and seal changes on a private Q3 export."""
from pathlib import Path
from e7 import OSF,replace
from rank_query import OPEN,EDIT
import rank_query

ROOT=Path(__file__).resolve().parent
RANKS=OSF[:-3]+"/retained.rs"

def builder(control,arm,mode):
    assert arm in ("f01","f03")
    raw=arm=="f01"
    body=(ROOT/"positions_nodes.rs").read_text()
    if mode=="sim":
        body=replace(body,"#[inline(always)]","#[inline(never)]")
    a=control.index("    // Write both neighbours")
    b=control.index("    for sw in strips_raw.",a)
    links=control[a:b].rstrip()
    links=replace(links,"Every bottom link starts at zero.","Bottom words are fully patched at closure.")
    links=replace(links,"($w:expr, $word:expr)","($w:expr, $word:expr, $pending:expr)")
    links=replace(links,"&[top, 0, w, $word]","&[top, $pending, w, $word]")
    a=control.index("    if x < m {",b)
    b=control.index("    (last + 1, widest)",a)
    close=replace(control[a:b].rstrip(),"emit!(m - x, 0);","emit!(m - x, 0, 0);")
    body=replace(body,"    // LINKS",links)
    body=replace(body,"    // CLOSE",close)
    defs=(ROOT/"positions_map.rs").read_text()
    if raw:
        defs=replace(defs,"    // ORDINAL_FIELDS","""    raw: &'a [[u32; 3]],
    base: &'a [u32; 256],""")
        defs=replace(defs,"    // ACCESSORS","""    #[inline(always)]
    fn y(&self, i: usize) -> u32 { self.records[i][0] }
    #[inline(always)]
    fn source(&self, i: usize) -> (u32, u32) {
        let [x, _, wb] = self.raw[self.records[i][1] as usize];
        (x, wb >> 8)
    }
    #[inline(always)]
    fn rank(&self, i: usize) -> u32 {
        let [_, t, wb] = self.raw[self.records[i][1] as usize];
        self.base[(wb & 255) as usize] + t
    }""")
        body=replace(body,"        // BORROW","        raw, base: &base,")
        scatter="""        emit!(w, flat_atom(c as u8), ordinal as u32);
        image[k] = [base[c] + thin_before, last];"""
        install="""        // id is the new tail. Only its predecessor was just patched.
        let offset = id as usize * 4;
        *entry = [rank + mass, a[offset + 1]];
        mass += a[offset + 2];"""
    else:
        defs=replace(defs,"    // ORDINAL_FIELDS","")
        defs=replace(defs,"    // ACCESSORS","""    #[inline(always)]
    fn y(&self, i: usize) -> u32 { self.records[i][1] }
    #[inline(always)]
    fn source(&self, i: usize) -> (u32, u32) {
        let [_, _, x, w] = self.records[i];
        (x, w)
    }
    #[inline(always)]
    fn rank(&self, i: usize) -> u32 { self.records[i][0] }""")
        body=replace(body,"        // BORROW","")
        body=replace(body,"for (ordinal, &[from, thin_before, wb]) in raw.iter().enumerate()",
                     "for &[from, thin_before, wb] in raw")
        scatter="""        emit!(w, flat_atom(c as u8), 0);
        image[k] = [base[c] + thin_before, last, from, w];"""
        install="""        entry[1] = rank + mass;
        mass += entry[3];"""
    body=replace(body,"        // SCATTER",scatter)
    body=replace(body,"        // INSTALL",install)
    text=f"const WORDS: usize = {2 if raw else 4};\n"+defs+"\n"+body
    assert "unsafe" not in text
    return text


def supplier(src,change,arm,mode):
    change(src,OPEN,"        self.edges[..3 * ns].copy_from_slice(&r.strips);\n","")
    change(src,OPEN,"        let cursors = self.induced_rank_edges(\n            ns,",
           "        let cursors = self.induced_position_edges(\n            &r.strips,")
    control=(src/RANKS).read_text()
    with (src/RANKS).open("a") as f:
        f.write("\n"+builder(control,arm,mode))
    file=src/OSF
    text=file.read_text()
    begin=text.index('    #[cfg(feature = "retained-ranks")]\n    pub(in crate::open) fn induced_rank_edges(')
    end=text.index("\n    }",begin)+len("\n    }")
    entry=text[begin:end]
    new=replace(entry,"fn induced_rank_edges(","fn induced_position_edges(")
    new=replace(new,"        ns: usize,", "        strips: &[u32],")
    new=replace(new,"        if self.wide(ns) {",
                "        let ns = strips.len() / 3;\n        if self.wide(ns) {")
    new=replace(new,"Some((m, thick)),","Some((m, thick, Some(strips))),")
    assert "unsafe" not in new
    text=replace(text,entry,replace(entry,"Some((m, thick)),","Some((m, thick, None)),")
                 +"\n\n"+new)
    text=replace(text,"rank: Option<(u32, &[u32; 256])>,",
                 "rank: Option<(u32, &[u32; 256], Option<&[u32]>)>,")
    text=replace(text,"let direct = rank.map(|(m, thick)| {",
                 "let direct = rank.map(|(m, thick, borrowed)| {")
    pos=text.index("        let direct = rank.map(")
    new="""            if let Some(strips) = borrowed {
                assert!(collect_meta);
                // ORIGINAL_NODES
                let result = retained::position_nodes(
                    ns, n, m, thin, thick, strips, hdr, e.a, e.tape.limit, rle_meta,
                );
                // CHECK_NODES
                return result;
            }
"""
    idx=text.index("            let (strips_raw, image) = hdr.split_at_mut(3 * ns);",pos)
    text=text[:idx]+new+text[idx:]
    # The old LONG table index, mask, insertion eligibility and raw
    # mass are unchanged. Only predicate generation and use are gated.
    a=text.index("        begin_inline_reset(if n >= 65_536",pos)
    b=text.index("        assert_eq!(id, 0);",a)
    seal=text[a:b]
    assert "unsafe" not in seal
    for prior in ("if collect_meta {\n                        let ab = a as u8;",
                  "if collect_meta {\n                        let suff = long_flags & 7;"):
        seal=replace(seal,prior,prior.replace("collect_meta","collect_flags"))
    assert seal.count("let flags = if collect_meta {")==2
    seal=seal.replace("let flags = if collect_meta {","let flags = if collect_flags {")
    file.write_text(text[:a]+"        let collect_flags = collect_meta && !rle_meta.positioned;\n"+
                    seal+text[b:])


def edit(src,change,append):
    change(src,EDIT,"pub(crate) struct RleMeta {",
           "pub(crate) struct RleMeta {\n    pub(crate) positioned: bool,")
    change(src,EDIT,"            enabled: false,","            enabled: false,\n            positioned: false,")
    change(src,EDIT,"        self.valid = false;","""        if self.positioned {
            self.hits.clear();
            self.positioned = false;
        }
        self.valid = false;""")
    change(src,EDIT,"    o.rle_meta.hits.clear();","""    if !ORDERED || !o.rle_meta.positioned || o.rle_meta.raw_mass != n {
        o.rle_meta.hits.clear();
    }""")
    point="                prefix.find("
    change(src,EDIT,point,"""                if o.rle_meta.positioned {
                    prefix.positions(&o.bands, &o.rle_meta.ret_start, hits)?;
                }
"""+point)
    append(src,EDIT,"positions_edit.rs")


def install(src,change,append,mode,arm):
    rank_query.apply(src,change,append,"q3")
    supplier(src,change,arm,mode)
    edit(src,change,append)
