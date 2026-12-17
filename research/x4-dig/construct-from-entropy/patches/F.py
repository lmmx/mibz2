# Paid prototype (round 2): the MTF/RLE2 front folded into the first pass (`mtf-fold`'s
# runs::fold + FoldSink, unchanged) on the direct contiguous route, feeding the same
# finish_with + deferred-tour capture as try_program. Built with --features mtf-fold.
# The changed mechanism against the recorded fold STOP (dead-ends rows 2, 58): admission is
# decided from the Huffman symbols before anything folds - records = literal symbols +
# 127-cap splits of the decoded zero-run widths, n = sum of run widths (RUNA/RUNB decoded, no
# MTF) - so a block the open kernel refuses never runs the fold (the text guard failure).
# Any refusal falls back to the unchanged shipped path from the untouched symbols.
import sys, pathlib
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from _util import rep

METHOD = r'''
#[cfg(all(feature = "out-scratch-flat", feature = "mtf-fold"))]
impl OpenCellsOf<false> {
    /// Admission from the Huffman symbols alone (no MTF): the exact record count and row
    /// count `runs::front` would produce. A literal symbol (MTF rank >= 1, symbol >= 2) always
    /// changes byte and opens a record; RUNA/RUNB digits (0/1) extend the open run by the
    /// bijective base-2 value; each run of width w costs ceil(w / 127) records.
    fn admit_from_syms(b: &crate::block::CompactSymbols) -> Option<(usize, usize)> {
        if !b.syms.pos256.is_empty() {
            return None;
        }
        let (mut n, mut recs, mut w, mut zr, mut bit) = (0usize, 0usize, 0usize, 0usize, 1usize);
        let mut close = |w: usize, recs: &mut usize| {
            if w > 0 {
                *recs += w.div_ceil(127);
            }
        };
        for &s in &b.syms.bytes {
            if s < 2 {
                zr += (s as usize + 1) * bit;
                bit <<= 1;
                if bit > (1 << 22) {
                    return None;
                }
            } else {
                if bit != 1 {
                    w += zr;
                    zr = 0;
                    bit = 1;
                }
                close(w, &mut recs);
                n += w;
                w = 1;
            }
        }
        if bit != 1 {
            w += zr;
        }
        close(w, &mut recs);
        n += w;
        Some((recs, n))
    }

    /// `try_program` with its records never written: the front folds straight into the first
    /// pass (`fold`'s body up to `finish_with`), then the same capture. `None` sends the caller
    /// the shipped way from the untouched symbols.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_program_folded(
        &mut self,
        b: &mut crate::block::CompactSymbols,
        scratch_runs: &mut Runs,
        buf: &mut Vec<u8>,
        scratch: &mut Vec<u8>,
        plan: &mut Program,
        k: Kernels,
    ) -> Option<usize> {
        use crate::runs::fold::{self, Outcome};
        if !fold::wants_compact(b) {
            return None;
        }
        let bound = b.max_len;
        let p = b.orig_ptr;
        let (recs0, n0) = Self::admit_from_syms(b)?;
        if n0 < 65_536 || p as usize >= n0 || n0 > bound {
            return None;
        }
        let cap = Self::cap(recs0, n0, p)?;
        let strips = bound / (LIMIT as usize + 1) + 2;
        let room = bound + bound / 16 + 64;
        if buf.capacity() < room {
            buf.reserve_exact(room - buf.len());
        }
        buf.resize(bound + INLINE, 0);
        let mut sink = FoldSink {
            pass: self.open.begin_folded(&mut buf[..], bound as u32, strips),
            p,
            c: 0,
            pos: 0,
            width: 0,
        };
        let (n, records) = match fold::front_compact(b, scratch_runs, k, &mut sink, usize::MAX) {
            Ok(x) => x,
            Err(_) => return None,
        };
        sink.flush();
        let pass = sink.pass;
        let ns = pass.ns;
        let (f, heads, over) = (pass.f, pass.queues.heads(), pass.queues.over());
        if n != n0 || records != recs0 || p as usize >= n || over || ns > strips {
            return None;
        }
        if f.m > cap.m || ns > cap.strips {
            return None;
        }
        self.open.rle_meta.enabled = true;
        let (stats, root, bits) = self
            .open
            .finish_with::<true, true, { outq::FOLD_CHUNK }, { outq::FOLD_STRIDE }>(
                &f, ns, &[], n as u32, p, LIMIT, &mut buf[..], &heads,
            );
        self.open.rle_meta.enabled = false;
        let _ = Outcome::Bailed;
        plan.capture(&mut self.open, n, stats.retained, root, bits, scratch)
    }
}
'''

def apply(d):
    d = pathlib.Path(d)
    o = d / "src/open.rs"
    o.write_text(o.read_text() + METHOD)
    c = d / "src/placed/contiguous.rs"
    rep(c, "        let (CompactItem::Block(b), _) = block::read_item_compact_with_scratch(",
           "        let (CompactItem::Block(mut b), _) = block::read_item_compact_with_scratch(")
    rep(c, "        let len = if s.inverse.reads_runs() && runs::takes_runs_compact(&b) {\n",
           """        let len = if s.inverse.reads_runs() && runs::takes_runs_compact(&b) {
            #[cfg(feature = "mtf-fold")]
            {
                let program = buf.program.get_or_insert_with(Box::default);
                if let Some(len) = s
                    .inverse
                    .try_program_folded(&mut b, &mut s.runs, &mut s.rle, &mut buf.pre, program, k)
                {
                    self.syms = b.syms;
                    return Some(Plan {
                        end: br.bit_pos(),
                        level,
                        len,
                        crc: b.crc,
                    });
                }
                program.reset();
            }
""")
