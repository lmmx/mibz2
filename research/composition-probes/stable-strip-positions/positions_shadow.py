"""Test-only construction, arena and state oracles for the strip projection."""
from e7 import OSF,replace
from positions import OPEN,RANKS
import rank_shadow


def install(src,change,append,test=False):
    rank_shadow.inject(src,change,"q3",test=True)
    old=(src/OPEN).read_text()
    start=old.index("    fn construct_ranks(")
    end=old.index("\n    }",start)+len("\n    }")
    code=old[start:end]
    assert "unsafe" not in code
    ordinary=replace(code,"fn construct_ranks(","fn ordinary_ranks(")
    ordinary=replace(ordinary,"        self.tiles.clear();",
                     "        self.edges[..3 * ns].copy_from_slice(&r.strips);\n        self.tiles.clear();")
    ordinary=replace(ordinary,"self.induced_position_edges(\n            &r.strips,",
                     "self.induced_rank_edges(\n            ns,")
    cfg='    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]'
    change(src,OPEN,code,code+"\n"+cfg+"\n"+ordinary)
    append(src,OPEN,"positions_shadow.rs")
    change(src,OPEN,"""        bits: u32,
    ) -> (Option<usize>, usize, usize, u32) {""","""        bits: u32,
        original: &Self,
    ) -> (Option<usize>, usize, usize, u32) {""")
    change(src,OPEN,"        let mut reference = self.prefix_copy(m);",
                     "        let mut reference = original.prefix_copy(m);")
    change(src,OPEN,"""        assert_eq!(
            reference.rle_meta.before_sort,
            candidate.rle_meta.before_sort
        );
        assert_eq!(reference.rle_meta.hits, candidate.rle_meta.hits);""","""        // Prefix, suffix and interior occurrences now interleave.
        reference.rle_meta.before_sort.sort_unstable();
        candidate.rle_meta.before_sort.sort_unstable();
        assert_eq!(reference.rle_meta.before_sort, candidate.rle_meta.before_sort);
        if m >= 96 && n >= 5 && reference.rle_meta.valid {
            if reference.rle_meta.hits.len() >= 4096 {
                assert!(old.is_none() && candidate.rle_meta.hits.len() >= 4096);
            } else {
                assert_eq!(reference.rle_meta.hits, candidate.rle_meta.hits);
            }
        }""")
    change(src,OSF,"                // ORIGINAL_NODES","""                let mut control=vec![u32::MAX;4*(3*ns+3)];
                let mut pairs=vec![u32::MAX;2*ns];
                let mut before=[u32::MAX;257];
                let prior=retained::rank_nodes_from_edges(
                    ns,n,m,thin,thick,strips,&mut pairs,&mut control,e.tape.limit,
                    Some(retained::Starts::new(&rle_meta.first,&mut before)),
                );""")
    change(src,OSF,"                // CHECK_NODES","""                assert_eq!(result,prior);
                assert_eq!(rle_meta.ret_start,before);
                let live=4*result.0 as usize;
                assert_eq!(&e.a[..live],&control[..live]);""")
    if test:
        append(src,OPEN,"rank_tests.rs")
        point="        let result = kernel.construct_ranks(&r, work, crate::Kernels::detect().avx2);"
        change(src,OPEN,point,"""        let expected=kernel.original(&r,work,crate::Kernels::detect().avx2);
"""+point+"""
        let verified=kernel.check_positions(&r,work,expected,result,false);""")
        change(src,OPEN,"        let (counts, root, bits) = result?;","        let (counts, root, _bits) = result?;")
        change(src,OPEN,"        Some(kernel.audit_prefix(&r, work, bits))","        verified")
    else:
        point="        let built = self.open.construct_ranks(ranks, work, k.avx2);"
        change(src,OPEN,point,"""        let prior = self.open.original(ranks,work,k.avx2);
"""+point+"""
        self.open.check_positions(ranks,work,prior,built,true);""")
        change(src,RANKS,"    // COUNTERS","""    eprintln!("projection {} {} {} {} {}",
        usize::from(meta.positioned),projection.queries,projection.rows,projection.hits.len(),
        active.iter().map(|z| (z>>16)-(z&65535)).max().unwrap());""")


def properties(src,change,append,arm):
    from positions import ROOT
    install(src,change,append,test=True)
    f=src/OPEN
    old=f.read_text().rstrip()
    assert old.endswith("}")
    f.write_text(old[:-1]+(ROOT/"positions_columns.rs").read_text()+"}\n")
    r=(ROOT/"positions_checks.rs").read_text()
    if arm=="f01":
        img="""let images = Images { records: &[[0, 0]], n, m, raw: &[[x, 0, w << 8]], base: &[0; 256] };"""
    else:
        img="""let images = Images { records: &[[0, 0, x, w]], n, m };"""
    with (src/RANKS).open("a") as f:
        f.write("\n"+replace(r,"// ONE_IMAGE",img))
