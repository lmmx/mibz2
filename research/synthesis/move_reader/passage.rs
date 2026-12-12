#![forbid(unsafe_code)]
use super::*;
use crate::runs::words::Tape;
impl OpenCellsOf<false> {
    pub(crate) fn from_tape(&mut self, t: &Tape, n: usize, p: u32, buf: &mut Vec<u8>) -> bool {
        let Some(cap) = Self::cap(t.records, n, p) else {
            return false;
        };
        let words = &t.w[t.begin..t.end];
        if words.len() > cap.m as usize + cap.strips.min(n) {
            return false;
        }
        buf.resize(n + INLINE, 0);
        let mut sink = FoldSink {
            pass: self.open.begin_folded(buf, n as u32, cap.strips),
            p,
            c: 0,
            pos: 0,
            width: 0,
        };
        for a in words.chunks(512) {
            sink.flush_batch_direct(a);
        }
        if sink.pos as usize != n {
            return false;
        }
        let pass = sink.pass;
        let ns = pass.ns;
        let (f, heads, over) = (pass.f, pass.queues.heads(), pass.queues.over());
        if over || f.m > cap.m || ns > cap.strips {
            return false;
        }
        let (stats, mark, bits) = self
            .open
            .finish_with::<true, true, { outq::FOLD_CHUNK }, { outq::FOLD_STRIDE }>(
                &f,
                ns,
                &[],
                n as u32,
                p,
                LIMIT,
                &buf[..],
                &heads,
            );
        self.open.walk(n, stats.retained, mark, bits, buf);
        true
    }
}
