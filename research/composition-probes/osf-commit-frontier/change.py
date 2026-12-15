"""Rebase the page cursor onto the existing out-tail walk and ordinary pool."""
from pathlib import Path

HERE = Path(__file__).resolve().parent

def replace(s, a, b, count=1):
    assert s.count(a)==count, (s.count(a),a)
    return s.replace(a,b)

def patch(src,arm):
    assert arm in ("commit", "port", "fused")
    def edit(name,changes):
        p = src/name
        s = p.read_text()
        for x in changes:
            s = replace(s,*x)
        p.write_text(s)
    cursor = (HERE/"commit.rs").read_text()
    if arm=="fused":
        from fused import fuse
        cursor=fuse(src,cursor)
    if arm=="port":
        cursor = cursor.replace("if last { self.at } else { self.at & !16383 }", "self.at")
        assert "!16383" not in cursor
    (src/"open/commit.rs").write_text(cursor)
    edit("rle.rs", [("fn find_runs(rle:", "pub(crate) fn find_runs(rle:")])
    edit("pooled.rs", [("use crate::{bwt, decode_owned, Error,", "use crate::{bwt, Error,"),
                          ("    decode_owned(b, k, s, take)", "    crate::decode_owned(b, k, s, take)"),
                          ("let bytes = decode_owned(&mut b, k, &mut scratch, |n, s| {","let bytes = crate::decode_owned_pool(&mut b, k, &mut scratch, |n, s| {")])
    stem = """pub(crate) fn decode_owned<I: bwt::InverseBwt>(
    b: &mut block::CompactSymbols,
    k: Kernels,
    s: &mut Scratch<I>,
    take: impl FnOnce(usize, block::SymBuf) -> Vec<u8>,
) -> Result<Vec<u8>, ErrorKind> {"""
    new = stem + """
    decode_owned_by(b,k,s,take, |s,n,p,out,k| (s.inverse.invert_runs(&s.runs,n,p,out,k), None))
}

fn decode_owned_pool(
    b: &mut block::CompactSymbols,
    k: Kernels,
    s: &mut Scratch<bwt::OpenCells>,
    take: impl FnOnce(usize, block::SymBuf) -> Vec<u8>,
) -> Result<Vec<u8>, ErrorKind> {
    #[cfg(all(feature="out-scratch-flat",not(any(feature="ideal-rle1", feature="ideal-construction"))))]
    {
        decode_owned_by(b,k,s,take, |s,n,p,out,k| {
            s.inverse.invert_to_owned(&s.runs,n,p,out,k,&mut s.rle_runs)
        })
    }
    #[cfg(not(all(feature="out-scratch-flat",not(any(feature="ideal-rle1", feature="ideal-construction")))))]
    decode_owned(b,k,s,take)
}

#[inline]
fn decode_owned_by<I: bwt::InverseBwt>(
    b: &mut block::CompactSymbols,
    k: Kernels,
    s: &mut Scratch<I>,
    take: impl FnOnce(usize, block::SymBuf) -> Vec<u8>,
    invert: impl FnOnce(&mut Scratch<I>, usize, u32, &mut Vec<u8>, Kernels) -> (bool, Option<u32>),
) -> Result<Vec<u8>, ErrorKind> {"""
    f = src/"lib.rs"
    a,b = f.read_text().split(stem)
    b = replace(b,"let done = s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k);",
                "let (done, complete) = invert(s, n, orig_ptr, &mut out, k);")
    b = replace(b,"let computed = rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k);",
             """let computed = match complete {
                 Some(reg) => Ok(reg),
                 None => rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k),
             };""")
    f.write_text(a+new+b)
    with (src/"open.rs").open("a") as f:
        f.write("""
#[cfg(feature="out-scratch-flat")]
mod commit;

#[cfg(all(feature="out-scratch-flat",not(any(feature="ideal-rle1", feature="ideal-construction"))))]
impl OpenCells {
    pub(crate) fn invert_to_owned(&mut self, r: &Runs, n: usize, p: u32,
        out: &mut Vec<u8>, k: Kernels, runs: &mut Vec<crate::rle::Run>) -> (bool, Option<u32>) {
        use commit::Status;
        self.open.tour.status = Status::Armed(k);
        std::mem::swap(&mut self.open.tour.runs, runs);
        let ok = self.invert_runs(r, n, p, out, k);
        std::mem::swap(&mut self.open.tour.runs, runs);
        match std::mem::take(&mut self.open.tour.status) {
            Status::Done(sum) => (ok, Some(sum)),
            Status::Rebuild => {
                out.clear();
                (self.invert_runs(r, n, p, out, k), None)
            }
            _ => (ok, None),
        }
    }
}
""")
    edit("open/out_tail_tour.rs", [
        ("    next_page: Vec<u16>,","""    next_page: Vec<u16>,
    pub(super) status: super::commit::Status,
    pub(super) runs: Vec<crate::rle::Run>,"""),
        ("        let ok = self.spell_out_u16_v2::<FLAT_LONG>(", """        let mut st = super::commit::Cursor::new(std::mem::take(&mut self.status),std::mem::take(&mut self.runs));
        let ok = self.spell_out_u16_v2::<FLAT_LONG>(
            &mut st,"""),
        ("        if !ok {","""        self.status = st.status;
        self.runs = st.found;
        if !ok {"""),
        ("fn spell_out_u16_v2<const FLAT_LONG: bool>(\n        &self,", """fn spell_out_u16_v2<const FLAT_LONG: bool>(
        &self,
        st: &mut super::commit::Cursor,"""),
        ("return spell_evac_u32::<FLAT_LONG>(", "return spell_evac_u32::<FLAT_LONG>(st,", 2),
        ("if end > n {", "if end > n {\n                            if st.active() { return st.retry(); }"),
        ("                p = next_p;\n            }\n        }\n        finish(d, n, out)",
         """                if !st.page(out,&mut d,Some(safe_top),n) { return st.retry(); }
                p = next_p;
            }
        }
        st.finish(d,n,out)"""),
        ("fn spell_evac_u32<const FLAT_LONG: bool>(", "fn spell_evac_u32<const FLAT_LONG: bool>(\n    st: &mut super::commit::Cursor,"),
        ("    for &word in evac {","""    let raw_n = n;
    for page in evac.chunks(PAGE_CODES) {
        let n = st.ceiling(raw_n);
        if out.len() < n+INLINE {
            out.reserve_exact(n+INLINE - out.len());
            out.resize(n+INLINE,0);
        }
        for &word in page {"""),
        ("        if d >= n {\n            break;", "        if d >= n {\n            if st.active() { return st.retry(); }\n            return finish(d,n,out);"),
        ("            if d + value.len() + extra > n {", "            if d + value.len() + extra > n {\n                if st.active() { return st.retry(); }"),
        ("    finish(d, n, out)\n}", """        if !st.page(out,&mut d,None,raw_n) { return st.retry(); }
    }
    st.finish(d,raw_n,out)
}"""),
        ("fn finish(d: usize, n: usize, out:", "pub(super) fn finish(d: usize, n: usize, out:"),
    ])
