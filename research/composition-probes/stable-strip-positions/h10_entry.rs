
#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
mod hints;

#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
#[forbid(unsafe_code)]
impl Kernel {
    pub(in crate::open) fn induced_hints(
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
        if ns < 683 || self.wide(ns) || n >= 1 << 20 || m == 0 {
            return None;
        }
        type L = Narrow;
        self.rle_meta.reset();
        let tape = FlatSlice::create(scratch_out)?;
        let Kernel {
            bands, spelling, edges, inline16, lens, rle_meta, elim_avx2, ..
        } = self;
        let collect_meta = rle_meta.enabled;
        let (hdr, arena) = edges.split_at_mut(5 * ns);
        let mut e = FlatSliceElim::<L> {
            a: arena, tape, nodes: 0, avx2: *elim_avx2, _links: std::marker::PhantomData,
        };
        let (nodes, mut remaining, widest) = hints::build_hints(
            strips, n, m, thin, thick, hdr, e.a, &mut e.tape, rle_meta.first,
            collect_meta.then(|| retained::Starts::new(&rle_meta.first, &mut rle_meta.ret_start)),
        )?;
        if collect_meta {
            rle_meta.ret_start[256] = m;
        }
        if widest > CERTIFIED_WIDTH {
            return None;
        }
        e.nodes = nodes;
        // ENTRY CHECK
        let mut steps = 0;
        e.eliminate_plain(&mut remaining, &mut steps);
        if e.tape.failed {
            return None;
        }
        e.assign_bottom(m);
        stats.open_nodes = nodes as usize - 1;
        stats.steps = steps;
        stats.spirals = false;
        let live = &e.a[..4 * nodes as usize];
        let tape = e.tape;
        const LONG_TABLE: usize = 1024;
        let long_table = &mut hdr[..LONG_TABLE];
        long_table.fill(0);
        // Continue with the stock Narrow seal.
