"""Test the original construction and live seal fields, including unused flags."""
from build import OSF
from rank_query import OPEN,EDIT
import rank_shadow


def inject(src,change,append,test=False):
    rank_shadow.inject(src,change,"s10",test=test)
    for name in ("SuffixBand","InteriorBand"):
        old=f"#[derive(Clone, Copy, Debug)]\npub(crate) struct {name} "
        change(src,EDIT,old,old.replace("Debug","Debug, PartialEq, Eq"))
    change(src,OPEN,"    fn construct_ranks(","    fn seal_trial<const PARTS: bool>(")
    change(src,OPEN,"self.induced_rank_edges::<true>(","self.induced_rank_edges::<PARTS>(")
    append(src,OPEN,"seal_shadow.rs")
    for anchor,code in [
        ("    let mut slot = None;","super::super::seal_visit(0, 1);"),
        ("                return (prior as u32, (packed >> 16) as u8);",
         "super::super::seal_visit(1, 1); super::super::seal_visit(2, base.len()+1);"),
        ("    let flags = seal_flags(&spelling[start..]);","super::super::seal_visit(3, 1);"),
    ]:
        change(src,OSF,anchor,code+"\n"+anchor)
    if not test:
        old='        eprintln!("query {} {} {} {} {} {}", stats.retained, bits, end.unwrap_or(0), hits, seen, flags);'
        change(src,OPEN,old,old+"""
        let [requests, duplicates, avoided, scans] = SEAL_VISITS.get();
        eprintln!("seal {requests} {duplicates} {avoided} {scans}");""")
