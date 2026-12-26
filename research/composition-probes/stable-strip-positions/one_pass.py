"""Install one builder at a time on the provisional Q3 path."""
from pathlib import Path
import rank_query
from e7 import OSF,replace

HERE=Path(__file__).resolve().parent
RANKS=OSF[:-3]+"/retained.rs"


def apply(src,change,append,mode,arm):
    rank_query.apply(src,change,append,"q3")
    path="src/open.rs"
    change(src,path,"        self.edges[..3 * ns].copy_from_slice(&r.strips);\n","")
    change(src,path,"        let cursors = self.induced_rank_edges(\n            ns,",
           "        let cursors = self.induced_borrowed(\n            &r.strips,")
    builder=(HERE/(arm+".rs")).read_text()
    if mode=="sim":
        tag="#[inline(always)]\n#[allow(clippy::too_many_arguments)]\npub(super) fn local_nodes"
        builder=replace(builder,tag,tag.replace("always","never"))
    assert "unsafe" not in builder
    with (src/RANKS).open("a") as f:
        f.write("\n"+builder)
    file=src/OSF
    text=file.read_text()
    begin=text.index('    #[cfg(feature = "retained-ranks")]\n    pub(in crate::open) fn induced_rank_edges(')
    end=text.index("\n    }",begin)+len("\n    }")
    entry=text[begin:end]
    borrowed=replace(entry,"fn induced_rank_edges(","fn induced_borrowed(")
    borrowed=replace(borrowed,"        ns: usize,", "        strips: &[u32],")
    borrowed=replace(borrowed,"        if self.wide(ns) {",
                     "        let ns = strips.len() / 3;\n        if self.wide(ns) {")
    borrowed=replace(borrowed,"Some((m, thick)),","Some((m, thick, Some(strips))),")
    assert "unsafe" not in borrowed
    text=replace(text,entry,replace(entry,"Some((m, thick)),","Some((m, thick, None)),")
                 +"\n\n"+borrowed)
    text=replace(text,"rank: Option<(u32, &[u32; 256])>,",
                 "rank: Option<(u32, &[u32; 256], Option<&[u32]>)>,")
    start=text.index('        #[cfg(feature = "retained-ranks")]\n        let direct = rank.map(|(m, thick)| {',begin)
    end=text.index("            stats.open_nodes = nodes as usize - 1;",start)
    hook="""        #[cfg(feature = "retained-ranks")]
        let direct = rank.map(|(m, thick, borrowed)| {
            assert_eq!(L::STRIDE, 4);
            #[cfg(feature = "program-ranks")]
            let starts = collect_meta.then(|| retained::Starts::new(
                &rle_meta.first, &mut rle_meta.ret_start,
            ));
            if let Some(strips) = borrowed {
                if 5 * ns >= 1024 {
                    // PROVE_ARENA
                    let result = retained::local_nodes(
                        ns, n, m, thin, thick, strips, e.a, e.tape.limit,
                        #[cfg(feature = "program-ranks")]
                        starts,
                    );
                    // CHECK_ARENA
                    return result;
                }
            }
            let (old, image) = hdr.split_at_mut(3 * ns);
            let (count, widest) = retained::rank_nodes_from_edges(
                ns, n, m, thin, thick, borrowed.unwrap_or(old), image, e.a, e.tape.limit,
                #[cfg(feature = "program-ranks")]
                starts,
            );
            (count, widest, count)
        });
        #[cfg(not(feature = "retained-ranks"))]
        let direct: Option<(u32, u32, u32)> = None;
        let widest = if let Some((nodes, w, span)) = direct {
            e.nodes = span;
"""
    assert "unsafe" not in text[start:end] and "unsafe" not in hook
    file.write_text(text[:start]+hook+text[end:])


def audit(src,change,append):
    # The same rank checks as Q3 plus a two-list bijection on the
    # original header and tape limits in the independent census.
    import rank_shadow
    rank_shadow.inject(src,change,"q3")
    append(src,OSF,"local_check.rs")
    change(src,OSF,"                    // PROVE_ARENA","""                    assert!(collect_meta);
                    let mut control=vec![u32::MAX;4*(3*ns+3)];
                    let mut image=vec![u32::MAX;2*ns];
                    let mut prior=[u32::MAX;257];
                    let (active, width)=retained::rank_nodes_from_edges(
                        ns,n,m,thin,thick,strips,&mut image,&mut control,e.tape.limit,
                        Some(retained::Starts::new(&rle_meta.first,&mut prior)),
                    );""")
    change(src,OSF,"                    // CHECK_ARENA","""                    assert_eq!(rle_meta.ret_start,prior);
                    let (count,peak,span)=result;
                    assert_eq!((active,width),(count,peak));
                    local_check(&control,active,e.a,span,e.tape.limit);""")


def tests(src,change,append):
    import rank_shadow
    rank_shadow.inject(src,change,"q3",test=True)
    append(src,"src/open.rs","rank_tests.rs")
    append(src,OSF,"local_check.rs")
    t=(HERE/"e7_tests.rs").read_text()
    t=replace(t,"mod dual_arrival_tests", "mod rank_prefix_tests")
    t=replace(t,"test.induced_arrivals(", "test.induced_borrowed(")
    t=replace(t,"            let ns = self.strips.len() / 3;",
              "            self.compare_nodes();\n            let ns = self.strips.len() / 3;")
    t=replace(t,"                        ex.pad();",
              "                        ex.compare_nodes();\n                        ex.pad();")
    t=replace(t,"""            if too_wide {
                assert!(got.is_none() && before.spirals && cursor.is_some());
                return false;
            }""","""            if too_wide {
                assert!(got.is_some() && before.spirals && after.spirals);
            }""")
    t=replace(t,"                width <= 32768\n","                true\n")
    t=t[:t.index("        let events = slots::EVENTS")]+"""
        eprintln!("sealed {small} small, mixed {accepted} accepted ({longs} long), {declined} declined, six width checks");
    }
"""+(HERE/"local_tests.rs").read_text()+"\n}\n"
    with (src/OSF).open("a") as f:
        f.write("\n"+t)
