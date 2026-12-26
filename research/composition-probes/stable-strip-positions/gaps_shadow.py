"""Fresh original construction, raw equality and refined band oracle, test-only exports."""
from e7 import OSF,replace
from positions import OPEN,RANKS,ROOT
import positions_shadow


def install(src,change,append,arm,test=False):
    if test:
        positions_shadow.properties(src,change,append,"f01" if arm in ("v91","v92") else "f03")
    else:
        positions_shadow.install(src,change,append)
        change(src,RANKS,"    // RECOVERY_COUNTERS","""    eprintln!("projection {} {} {} {} {}",
        usize::from(meta.positioned),projection.queries,projection.rows,projection.hits.len(),
        active.iter().map(|z| (z>>16)-(z&65535)).max().unwrap());""")
    append(src,RANKS,"gaps_checks.rs")
    change(src,OSF,"""                assert_eq!(result,prior);
                assert_eq!(rle_meta.ret_start,before);
                let live=4*result.0 as usize;
                assert_eq!(&e.a[..live],&control[..live]);""","""                assert_eq!(width,prior.1);
                assert_eq!(rle_meta.ret_start,before);
                let (reachable,common,longest)=retained::verify_projection(
                    &e.a[..4*count as usize],&control[..4*prior.0 as usize],n,m,skip);
                assert!(longest<=CERTIFIED_WIDTH);
                assert!(count<=prior.0);
                assert!(reachable<count as usize);
                assert!(common<=reachable);"""+("" if test else """
                eprintln!("gaps {} {} {} {} {} {}",prior.0-1,count-1,reachable,common,skip,longest);"""))
    # The AA reference must traverse the original Band partition.
    f=src/OPEN
    text=f.read_text()
    start=text.index("    fn audit_prefix(")
    stop=text.index("    fn original(",start)
    section=text[start:stop]
    assert section.count("self.bands")==2
    text=replace(text,section,section.replace("self.bands","original.bands"))
    text=replace(text,"""        assert_eq!(format!("{built:?}"), format!("{got:?}"));""","""        assert_eq!(work.len(),orig.len());
        assert_eq!(work.iter().zip(&orig).position(|(a,b)| a!=b),None,"queue and flat tape");
        assert_eq!(built.is_some(),got.is_some());
        if let (Some((mut left,x,y)), Some((right,u,v)))=(built,got) {
            assert_eq!((x,y),(u,v));
            assert!(left.open_nodes>=right.open_nodes);
            assert!(left.steps>=right.steps);
            assert!(left.bands>=right.bands);
            left.open_nodes=right.open_nodes;
            left.steps=right.steps;
            left.bands=right.bands;
            assert_eq!(format!("{left:?}"),format!("{right:?}"));
        }""")
    text=replace(text,"""        assert!(self
            .bands
            .iter()
            .map(|v| v.0)
            .eq(k.bands.iter().map(|v| v.0)));""","""        let mut iter=k.bands.iter();
        let mut pos=0;
        for &b in &self.bands {
            let start=pos;
            assert!(start < b.end());
            while pos < b.end() {
                let &c=iter.next().unwrap();
                assert_eq!(b.code(),c.code());
                assert_eq!(b.dst()+(pos-start),c.dst());
                assert!(pos < c.end() && c.end()<=b.end());
                if c.end()!=b.end() || pos!=start {assert!(b.code()<256);}
                pos=c.end();
            }
        }
        assert_eq!(pos,r.m);
        assert!(iter.next().is_none());""")
    f.write_text(text)
    if test:
        append(src,RANKS,"gaps_tests.rs")
