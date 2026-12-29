//! Safe complete induction in the pinned OSF export. The sealing body
//! is taken verbatim from the export apart from node field access.
#![forbid(unsafe_code)]
use super::*;
mod order;

#[cold]
#[inline(never)]
fn extended(t: &mut FlatSlice<'_>, a: u32, b: u32) -> Option<u32> {
    let w = t.put(a, b);
    (!t.failed).then_some(w)
}

#[inline(always)]
fn put(t: &mut FlatSlice<'_>, a: u32, b: u32) -> Option<u32> {
    if a == 0 {
        return Some(b);
    }
    if b == 0 {
        return Some(a);
    }
    let (u, v) = ((a >> 19) as usize, (b >> 19) as usize);
    let p = t.stop;
    let end = p + u + v;
    if u <= 32 && v <= 32 && end <= t.limit {
        let i = (a & FLAT_MASK) as usize;
        let j = (b & FLAT_MASK) as usize;
        let left: [u8; 32] = t.v[i..i + 32].try_into().unwrap();
        let right: [u8; 32] = t.v[j..j + 32].try_into().unwrap();
        *t.v[p..].first_chunk_mut::<32>().unwrap() = left;
        *t.v[p + u..].first_chunk_mut::<32>().unwrap() = right;
        t.stop = end;
        Some((((u + v) as u32) << 19) | p as u32)
    } else {
        extended(t, a, b)
    }
}

impl Kernel {
    #[inline(never)]
    pub(in crate::open) fn promised<const F: bool, const COUNT: bool>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        scratch_out: &mut [u8],
    ) -> Option<([usize; 256], order::Bill, usize)> {
        self.rle_meta.reset();
        if self.wide(ns) || !self.rle_meta.enabled || !self.elim_avx2 {
            return None;
        }
        let mut tape = FlatSlice::create(scratch_out)?;
        let cap = order::slots(ns)?;
        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            rle_meta,
            ..
        } = self;
        let collect_meta = rle_meta.enabled;
        let hdr_words = 4 * ns;
        let live_nodes_words = cap * 4;
        let original_size = edges.len();
        let (header, arena) = edges.split_at_mut(hdr_words);
        let (live, tail) = arena.split_at_mut_checked(live_nodes_words)?;
        let live = live.as_chunks_mut::<4>().0;
        let mut state = order::acquire::<F>(
            n,
            stats.retained as u32,
            ns,
            header,
            live,
            &rle_meta.first,
            &mut rle_meta.ret_start,
            flat_atom,
        )?;
        order::run::<F, COUNT>(&mut state, live, |x, y| put(&mut tape, x, y))?;
        stats.open_nodes = state.bill.initial;
        stats.steps = state.bill.steps;
        stats.spirals = false;
        // The dedup table must have the same effective size, including
        // for tiny inputs. Decline before writing the input header.
        const LONG_TABLE: usize = 1024;
        let long_table = if header.len() >= LONG_TABLE {
            header[..LONG_TABLE].fill(0);
            &mut header[..LONG_TABLE]
        } else if tail.len() >= LONG_TABLE {
            tail[..LONG_TABLE].fill(0);
            &mut tail[..LONG_TABLE]
        } else if original_size < hdr_words + 4 * (state.bill.initial + 1) + LONG_TABLE {
            &mut [][..]
        } else {
            return None;
        };
        // SEAL
        Some((cursors, state.bill, tape.stop))
    }
}
