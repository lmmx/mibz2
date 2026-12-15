// Entered exactly where the real narrow induction starts. Both list
// formation and release through the actual dictionary are on the clock.
impl Kernel {
    #[inline(never)]
    fn measure_pop(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
        tail: &mut [u8],
    ) -> Option<[usize; 256]> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static BLOCK: AtomicUsize = AtomicUsize::new(0);
        let block = BLOCK.fetch_add(1, Ordering::Relaxed);
        let arg = std::env::args().nth(3).unwrap().parse::<usize>().unwrap();
        let h = self.edges[..4 * ns].to_vec();
        let old = *stats;
        let saved = tail.to_vec();
        let mut reference = None;
        let mut result = None;
        let mut seed = (block + 1) * 27831;
        let mut arms = [0, 1, 2];
        for pass in 0..=arg {
            if pass > 0 {
                for i in [2, 1] {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    arms.swap(i, (seed >> 13) % (i + 1));
                }
            }
            for arm in arms {
                self.edges[..4 * ns].copy_from_slice(&h);
                if pass == 0 {
                    tail.copy_from_slice(&saved);
                }
                self.bands.clear();
                self.spelling.clear();
                *stats = old;
                let now = std::time::Instant::now();
                result = match arm {
                    0 => {
                        self.induced_out_scratch_flat_with::<Narrow>(ns, n, thin, stats, most, tail)
                    }
                    1 => self.induced_hole(ns, n, thin, stats, most, tail),
                    2 => self.induced_pop(ns, n, thin, stats, most, tail),
                    _ => unreachable!(),
                };
                let elapsed = now.elapsed().as_nanos();
                assert!(result.is_some(), "decline on block {block} arm {arm}");
                if pass == 0 {
                    let value = (
                        result,
                        self.bands.iter().map(|b| b.0).collect::<Vec<_>>(),
                        self.lens.clone(),
                        self.inline16.clone(),
                        self.spelling.clone(),
                        stats.open_nodes,
                        stats.steps,
                    );
                    if let Some(r) = reference.as_ref() {
                        assert!(&value == r, "mismatch block {block} arm {arm}");
                    } else {
                        reference = Some(value);
                    }
                } else {
                    println!(
                        "{block} {pass} {arm} {elapsed} {ns} {n} {} {} {} {}",
                        stats.open_nodes,
                        stats.steps,
                        self.bands.len(),
                        self.spelling.len()
                    );
                }
            }
        }
        result
    }
}
