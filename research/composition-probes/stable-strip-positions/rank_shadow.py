"""Add independent unedited queue and edit-state checks to test images."""
from pathlib import Path
from rank_query import EDIT,OPEN

HERE=Path(__file__).resolve().parent


def inject(src,change,arm,test=False):
    q=arm=="q3"
    change(src,EDIT,"pub(crate) struct RleMeta {",
           "#[derive(Clone)]\npub(crate) struct RleMeta {\n    pub(crate) before_sort: Vec<Hit>,")
    change(src,EDIT,"            enabled: false,",
           "            enabled: false,\n            before_sort: Vec::new(),")
    change(src,EDIT,"            hits.sort_unstable();",
           "            o.rle_meta.before_sort.clone_from(hits);\n            hits.sort_unstable();")
    template=(HERE/"rank_shadow.rs").read_text()
    extra=""
    if q:
        extra="""if lo < hi {
                let mut observed = Vec::new();
                queues.visit(a, lo, hi, |bytes, high| {
                    observed.extend(bytes.chunks_exact(2).map(|p| {
                        high | u32::from(u16::from_le_bytes([p[0], p[1]]))
                    }));
                    Some(false)
                }).unwrap();
                let selected: Vec<_> = rows.iter().copied().filter(|y| {
                    (lo >> 16) <= (*y >> 16) && (*y >> 16) <= ((hi - 1) >> 16)
                }).collect();
                assert_eq!(observed, selected);
                support += observed.len();
            }"""
    else:
        template=template.replace("let mut support = 0;","let support = 0;")
        lo=template.index("        let queues = outq::PrefixQueues {")
        hi=template.index("        let meta = ",lo)
        template=template[:lo]+template[hi:]
        template=template.replace("queues.out, queues.spill, queues.heads, a",
                                  "&work[..heads.free_offset(STRIDE)], &r.queues.spill, heads, a")
    template=template.replace("// CHECK_SEGMENTS",extra)
    template=template.replace("// CHECK_FRONT","assert_eq!(self.rle_meta.ret_start[a], lo);"
        if q else "assert_eq!(self.rle_meta.aa_band_starts[a], j as u32);")
    template=template.replace("// CHECK_STOP","assert_eq!(self.rle_meta.ret_start[256], r.m);"
        if q else "assert_eq!(self.rle_meta.aa_band_starts[256], j as u32);")
    template=template.replace(" /*REF*/",", None" if q else "")
    template=template.replace(" /*TEST*/",", Some(queues)" if q else "")
    with (src/OPEN).open("a") as f:
        f.write("\n"+template)
    if test:
        return
    if arm=="b4":
        check_arena(src,change)
    path=src/OPEN
    before,after=path.read_text().split("    pub(crate) fn try_program_ranks(")
    old="let (stats, root, bits) = built?;"
    assert after.count(old)==1
    after=after.replace(old,old+"""
        let (end,hits,seen,flags)=self.open.audit_prefix(ranks, work, bits);
        eprintln!("query {} {} {} {} {} {}", stats.retained, bits, end.unwrap_or(0), hits, seen, flags);""")
    path.write_text(before+"    pub(crate) fn try_program_ranks("+after)


def check_arena(src,change):
    from build import OSF
    old="""                return retained::rank_nodes_from_edges::<false>(
                    ns, n, m, thin, thick, strips_raw, image, e.a, e.tape.limit,
                    #[cfg(feature = "program-ranks")]
                    None,
                );"""
    change(src,OSF,old,"""                let mut earlier_nodes=e.a.to_vec();
                let mut earlier_image=image.to_vec();
                let cuts: [u32;256]=std::array::from_fn(|i| n * i as u32 / 256);
                let mut mapped=[u32::MAX;257];
                let earlier=retained::rank_nodes_from_edges::<true>(
                    ns, n, m, thin, thick, strips_raw, &mut earlier_image,
                    &mut earlier_nodes, e.tape.limit,
                    Some(retained::Starts::new(&cuts, &mut mapped)),
                );
                assert_eq!(mapped[256],m);
                assert!(mapped.windows(2).all(|pair| pair[0]<=pair[1]));
                let direct=retained::rank_nodes_from_edges::<false>(
                    ns, n, m, thin, thick, strips_raw, image, e.a, e.tape.limit, None,
                );
                assert_eq!(earlier, direct);
                assert_eq!(earlier_image, image);
                assert_eq!(earlier_nodes, e.a);
                return direct;""")
