
#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
mod slots;

#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
#[forbid(unsafe_code)]
impl Kernel {
    pub(in crate::open) fn induced_arrivals(
        &mut self,
        strips: &[u32],
        n: u32,
        m: u32,
        thin: &[u32; 256],
        thick: &[u32; 256],
        stats: &mut Counts,
        scratch_out: &mut [u8],
    ) -> Option<[usize; 256]> {
        let ns = strips.len() / 3;
        if ns < 205 || 20 * ns + 20 > (m as usize).max(17 * ns + 12) || self.wide(ns) {
            return None;
        }
        self.rle_meta.reset();
        let mut tape = FlatSlice::create(scratch_out)?;
        let Kernel { bands, spelling, edges, inline16, lens, rle_meta, .. } = self;
        let collect_meta = rle_meta.enabled;
        let (top, rest) = edges.split_at_mut(4 * (3 * ns + 3));
        let (live, _) = top.as_chunks_mut::<4>();
        let (bottom, _) = rest[..4 * (2 * ns + 2)].as_chunks_mut::<4>();
        let built = slots::build_arrivals(
            live, bottom, strips, n, m, thin, thick,
            collect_meta.then(|| retained::Starts::new(&rle_meta.first, &mut rle_meta.ret_start)),
        );
        if collect_meta {
            rle_meta.ret_start[256] = m;
        }
        if built.widest > CERTIFIED_WIDTH {
            return None;
        }
        let steps = slots::eliminate_arrivals(live, bottom, &mut tape, &built, n);
        if tape.failed {
            return None;
        }
        stats.open_nodes = built.nodes;
        stats.steps = steps;
        const LONG_TABLE: usize = 1024;
        let long_table = &mut rest[..LONG_TABLE];
        long_table.fill(0);
        // Continue with the registered stock seal and changed node accessors.
