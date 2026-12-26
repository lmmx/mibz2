"""Use the two known parts of each long word before materialising it."""
from textwrap import indent
from build import OSF
import w1

OPEN="src/open.rs"


def apply(src,change,append):
    w1.apply(src,change)
    # Separate the direct and older paths even when both collect metadata.
    change(src,OPEN,"        let cursors = self.induced_rank_edges(",
           "        let cursors = self.induced_rank_edges::<true>(")
    change(src,OPEN,"            self.induced_rank_edges(","            self.induced_rank_edges::<false>(")
    rank=src/(OSF[:-3]+"/retained.rs")
    text=rank.read_text()
    assert text.count(".induced_rank_edges(")==2
    rank.write_text(text.replace(".induced_rank_edges(",".induced_rank_edges::<false>("))
    change(src,OSF,"    pub(in crate::open) fn induced_rank_edges(",
           "    pub(in crate::open) fn induced_rank_edges<const PARTS: bool>(")
    change(src,OSF,"            Some((m, thick)),","            Some((m, thick, PARTS)),")
    change(src,OSF,"rank: Option<(u32, &[u32; 256])>,",
           "rank: Option<(u32, &[u32; 256], bool)>,")
    change(src,OSF,"let direct = rank.map(|(m, thick)| {","let direct = rank.map(|(m, thick, _)| {")
    change(src,OSF,"        let collect_meta = rle_meta.enabled;","""        let collect_meta = rle_meta.enabled;
        #[cfg(feature = "retained-ranks")]
        let parts = collect_meta && rank.is_some_and(|(_, _, enabled)| enabled);
        #[cfg(not(feature = "retained-ranks"))]
        let parts = false;""")
    change(src,OSF,'#[cfg(feature = "atlas-fused-seal-wire")]\n#[inline(always)]\nfn long_hash_tape_plus_byte(',
           '#[inline(always)]\nfn long_hash_tape_plus_byte(')
    path=src/OSF
    text=path.read_text()
    start=text.index("                    let start = spelling.len();",
                     text.index("let collect_meta = rle_meta.enabled;"))
    end=text.index("                    if collect_meta {\n                        let suff = long_flags & 7;",start)
    old=text[start:end]
    assert old.count("let (code, long_flags) = ")==1 and old.endswith("};\n")
    fallback=indent(old.replace("let (code, long_flags) = ","")[:-2],"    ")
    path.write_text(text[:start]+"""                    let (code, long_flags) = if parts {
                        seal_long_parts(
                            tape.bytes(p, wlen), a as u8, long_table, inline16, lens, spelling,
                        )
                    } else {
"""+fallback+"""
                    };
"""+text[end:])
    append(src,OSF,"s10.rs")
