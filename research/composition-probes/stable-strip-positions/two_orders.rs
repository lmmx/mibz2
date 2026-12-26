//! Research-only join of the two final orders. Active lists are
//! built and eliminated by the original retained-rank path.
#![forbid(unsafe_code)]

use super::*;
use crate::open::{
    interval_rle::RleMeta,
    lanes,
    outq::{Heads, Position, Spill},
};
use crate::runs::ranks::Ranks;

// CELL

// Called only on exhausted input or a continuation of a physical
// node. The current id is the next *available* part of this node.
// The final part links to the first part of the next original node.
#[cold]
#[inline(never)]
fn pieces(
    slots: &mut Cells<'_>,
    spill: &Spill,
    pos: &mut Position,
    mut id: u32,
    after: u32,
    free: &mut u32,
    a: usize,
    mut k: u32,
    end: u32,
    more: bool,
    pack: u32,
) -> u32 {
    while k < end {
        if k == pos.stop {
            pos.advance(spill, a, k);
        }
        let stop = end.min(pos.stop);
        let next = if stop < end || more {
            let p = *free;
            *free += 1;
            p
        } else {
            after
        };
        slots.set(
            id,
            next,
            pos.bias.wrapping_add(k),
            stop - k,
            pack | pos.high,
        );
        k = stop;
        id = next;
    }
    id
}

#[inline(always)]
fn put32(input: &[u8; 64], output: &mut [u32; 32], high: u32) {
    let [_, _, a, b] = high.to_le_bytes();
    for j in 0..32 {
        output[j] = u32::from_le_bytes([input[2 * j], input[2 * j + 1], a, b]);
    }
}

// A padded source can reach into the start of the sealed tape.
// The caller supplies 31 initialized extra destinations. The only
// live destinations on entry to a piece are strictly below dst.
#[inline(never)]
fn ordered_wire(
    mut slots: Cells<'_>,
    mut id: u32,
    input: &[u8],
    output: &mut [u32],
    m: u32,
    rle_meta: &mut RleMeta,
) {
    let mut dst = 0u32;
    while id != 0 {
        let (next, p, w, hi) = slots.consume(id, dst);
        let n = (w as usize + 31) & !31;
        let pos = 2 * p as usize;
        let src = &input[pos..pos + 2 * n];
        let target = &mut output[dst as usize..dst as usize + n];
        for (s, d) in src
            .as_chunks::<64>()
            .0
            .iter()
            .zip(target.as_chunks_mut::<32>().0)
        {
            put32(s, d, hi);
        }
        dst += w;
        id = next;
    }
    assert_eq!(dst, m);
    for band in &mut rle_meta.suffix_bands {
        band.dst = slots.resolve(band.dst);
    }
    for band in &mut rle_meta.interior_bands {
        band.dst = slots.resolve(band.dst);
    }
}

impl Kernel {
    // None requests the old direct path with its original header.
    // Some(false) is the same lane refusal as after old seal.
    #[inline(never)]
    pub(in crate::open) fn ordered_reduce(
        &mut self,
        r: &Ranks,
        heads: &Heads,
        work: &mut [u8],
        offset: usize,
        maximum: usize,
        bits: u32,
        stats: &mut Counts,
    ) -> Option<bool> {
        let (m, n, ns) = (r.m, r.n as u32, stats.thick);
        let thin = &r.thin.0;
        let spill = &r.queues.spill;
        let tape = FlatSlice::create(&mut work[offset..])?;
        let Self {
            edges,
            spelling,
            inline16,
            lens,
            rle_meta,
            elim_avx2,
            ..
        } = self;
        rle_meta.reset();
        let collect_meta = rle_meta.enabled;
        let start = ORDER_START;
        let (hdr, arena) = edges.split_at_mut(start);
        let (raw, image) = hdr.split_at_mut(3 * ns);
        let (nodes, widest) = retained::rank_nodes_from_edges(
            ns,
            n,
            m,
            thin,
            &r.thick.0,
            raw,
            image,
            arena,
            tape.limit,
            collect_meta.then(|| retained::Starts::new(&rle_meta.first, &mut rle_meta.ret_start)),
        );
        if widest > CERTIFIED_WIDTH {
            return None;
        }
        let mut e = FlatSliceElim::<Narrow> {
            a: arena,
            tape,
            nodes,
            avx2: *elim_avx2,
            _links: std::marker::PhantomData,
        };
        let (mut remaining, mut steps) = (n, 0);
        e.eliminate_plain(&mut remaining, &mut steps);
        if e.tape.failed {
            return None;
        }
        let tape = e.tape;
        // STORAGE
        stats.open_nodes = nodes as usize - 1;
        stats.steps = steps;
        let mut free = nodes;
        let mut nb = 0;
        const LONG_TABLE: usize = 1024;
        let long_table = &mut hdr[..LONG_TABLE];
        long_table.fill(0);
        begin_inline_reset(if n >= 65536 { 2048 } else { 0 }, inline16, lens);
        let first_b = live(0).1;
        let mut id = live(0).0;
        let mut cell = read(id);
        let mut current = id;
        let mut in_node = 0u32;
        let mut k = 0;
        for a in 0..256 {
            if thin[a] == 0 {
                continue;
            }
            let end = k + thin[a];
            let mut pos = Position::first(heads, spill, a, k);
            while k < end {
                let [top, bot, node_width, node_word] = cell;
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = id | (in_node << 16);
                // DICTIONARY
                let pack = code << bits;
                let stop = k + width;
                if stop <= pos.stop && width == node_width {
                    slots.single(id, bot, pos.bias.wrapping_add(k), width, pack | pos.high);
                } else {
                    current = pieces(
                        &mut slots,
                        spill,
                        &mut pos,
                        current,
                        bot >> 16,
                        &mut free,
                        a,
                        k,
                        stop,
                        in_node + width != node_width,
                        pack,
                    );
                }
                nb += 1;
                k = stop;
                in_node += width;
                if in_node == node_width {
                    id = top >> 16;
                    current = id;
                    cell = read(id);
                    in_node = 0;
                }
            }
        }
        assert_eq!((id, k), (0, m));
        stats.bands = nb;
        if collect_meta {
            rle_meta.valid = true;
        }
        if lens.len() - 1 > (u32::MAX >> bits) as usize || !lanes::fits(false, lens.len(), m, bits)
        {
            return Some(false);
        }
        assert!(free as usize <= nodes as usize + maximum);
        // FINISH
        // CHECKPOINT
        Some(true)
    }
}
