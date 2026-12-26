"""Install a borrowed triple slice for the direct route alone."""
from pathlib import Path
import e7

HERE = Path(__file__).resolve().parent
FILE = e7.OSF
RANKS = FILE[:-3]+"/retained.rs"
replace = e7.replace


def apply(src,change,mode):
    path = "src/open.rs"
    change(src,path,"        self.edges[..3 * ns].copy_from_slice(&r.strips);\n","")
    change(src,path,"        let cursors = self.induced_rank_edges(\n            ns,",
           "        let cursors = self.induced_borrowed(\n            &r.strips,")
    builder = (HERE/"z3.rs").read_text()
    if mode=="sim":
        builder = replace(builder,"#[inline(always)]","#[inline(never)]")
    if mode=="census":
        builder = replace(builder,"    (last + 1, widest)",
                          '    eprintln!("Z3 {ns} {n} {m}");\n    (last + 1, widest)')
    with (src/RANKS).open("a") as f:
        f.write("\n"+builder)
    target = src/FILE
    text = target.read_text()
    first = text.index('    #[cfg(feature = "retained-ranks")]\n    pub(in crate::open) fn induced_rank_edges(')
    end = text.index("\n    }",first)+len("\n    }")
    entry = text[first:end]
    borrowed = replace(entry,"fn induced_rank_edges(","fn induced_borrowed(")
    borrowed = replace(borrowed,"        ns: usize,", "        strips: &[u32],")
    borrowed = replace(borrowed,"        if self.wide(ns) {",
                       "        let ns = strips.len() / 3;\n        if self.wide(ns) {")
    borrowed = replace(borrowed,"Some((m, thick)),","Some((m, thick, Some(strips))),")
    assert "unsafe" not in borrowed
    text = replace(text,entry,replace(entry,"Some((m, thick)),","Some((m, thick, None)),")
                   +"\n\n"+borrowed)
    text = replace(text,"rank: Option<(u32, &[u32; 256])>,",
                   "rank: Option<(u32, &[u32; 256], Option<&[u32]>)>,")
    text = replace(text,"let direct = rank.map(|(m, thick)| {",
                   "let direct = rank.map(|(m, thick, borrowed)| {")
    point = text.index("            retained::rank_nodes_from_edges(",first)
    end = text.index("\n        });",point)
    call = text[point:end]
    body = replace(call,"rank_nodes_from_edges(","provisional_nodes(")
    text = replace(text,call,"""            if let Some(strips_raw) = borrowed {
"""+"\n".join("    "+s for s in body.splitlines())+"""
            } else {
"""+"\n".join("    "+s for s in call.splitlines())+"""
            }""")
    target.write_text(text)
