"""B4. Remove the active byte-start map only on the program-rank route."""
from build import OSF


def builder(src,change):
    rank=OSF[:-3]+"/retained.rs"
    path="src/open.rs"
    change(src,path,"        self.rle_meta.first = starts(r.rows.0);\n","")
    change(src,path,"        let cursors = self.induced_rank_edges(",
           "        let cursors = self.induced_rank_edges::<false>(")
    change(src,path,"            self.induced_rank_edges(","            self.induced_rank_edges::<true>(")
    change(src,OSF,"    pub(in crate::open) fn induced_rank_edges(",
           "    pub(in crate::open) fn induced_rank_edges<const MAP: bool>(")
    change(src,OSF,"            Some((m, thick)),","            Some((m, thick, MAP)),")
    change(src,OSF,"rank: Option<(u32, &[u32; 256])>,",
           "rank: Option<(u32, &[u32; 256], bool)>,")
    change(src,OSF,"let direct = rank.map(|(m, thick)| {","let direct = rank.map(|(m, thick, map)| {")
    # Preserve the preexisting optional fused and regular fallback calls.
    p=src/OSF
    text=p.read_text()
    assert text.count("retained::rank_nodes_from_edges(")==2
    text=text.replace("retained::rank_nodes_from_edges(","retained::rank_nodes_from_edges::<true>(")
    p.write_text(text)
    old="""            let (strips_raw, image) = hdr.split_at_mut(3 * ns);
            retained::rank_nodes_from_edges::<true>("""
    change(src,OSF,old,"""            let (strips_raw, image) = hdr.split_at_mut(3 * ns);
            if !map {
                return retained::rank_nodes_from_edges::<false>(
                    ns, n, m, thin, thick, strips_raw, image, e.a, e.tape.limit,
                    #[cfg(feature = "program-ranks")]
                    None,
                );
            }
            retained::rank_nodes_from_edges::<true>(""")
    p=src/rank
    text=p.read_text()
    assert text.count(".induced_rank_edges(")==2
    text=text.replace(".induced_rank_edges(",".induced_rank_edges::<true>(")
    assert text.count("rank_nodes_from_edges(")==3
    text=text.replace("rank_nodes_from_edges(","rank_nodes_from_edges::<true>(")
    text=text.replace("pub(super) fn rank_nodes_from_edges::<true>(",
                      "pub(super) fn rank_nodes_from_edges<const MAP: bool>(")
    p.write_text(text)
    change(src,rank,"""    let mut kept = 0u32;
    a[..4].fill(0);""","""    let mut kept = 0u32;
    #[cfg(feature = "program-ranks")]
    if !MAP {
        starts = None;
    }
    a[..4].fill(0);""")
