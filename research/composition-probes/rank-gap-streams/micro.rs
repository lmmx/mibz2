use crate::runs::split16::{finish_control, finish_rank, RawStrip, SplitRuns};
use std::hint::black_box;
use std::time::Instant;

// Generate the MTF handoff from a column, outside all timed regions.
struct Input {
    n: usize,
    p: u32,
    cnt: [u32; 256],
    thin: Vec<u16>,
    raw: Vec<RawStrip>,
}

impl Input {
    fn new(l: &[u8], p: usize) -> Self {
        let (mut cnt, mut thin, mut raw) = ([0u32; 256], Vec::new(), Vec::new());
        let mut i = 0;
        while i < l.len() {
            let c = l[i];
            let mut j = i + 1;
            while j < l.len() && l[j] == c {
                j += 1;
            }
            let w = (j - i) as u32;
            if w > 16 {
                raw.push(RawStrip {
                    from: i as u32,
                    thin_before: cnt[c as usize],
                    wb: (w << 8) | u32::from(c),
                });
            } else {
                thin.push((u16::from(c) << 8) | w as u16);
                cnt[c as usize] += w;
            }
            i = j;
        }
        Self {
            n: l.len(),
            p: p as u32,
            cnt,
            thin,
            raw,
        }
    }
}

impl Kernel {
    #[inline(never)]
    fn micro_stage_control(&mut self, sr: &SplitRuns) {
        use crate::open::starts;
        let (ns, n, m) = (sr.ns, sr.n, sr.m);
        // CONTROL_INDEX
        black_box(first);
    }

    #[inline(never)]
    fn micro_stage_rank(&mut self, sr: &SplitRuns) {
        let (ns, m) = (sr.ns, sr.m);
        // RANK_SIZE
        self.tiles.clear();
    }

    #[inline(never)]
    #[allow(unused_variables)] // Pinned builder also binds fields used by the later seal.
    fn micro_control<L: Links>(
        &mut self,
        ns: usize,
        n: u32,
        scratch_out: &mut [u8],
    ) -> Option<(u32, u32)> {
        self.rle_meta.reset();
        let mut stats = Counts::default();
        let most = Self::nodes_most(ns);
        // CONTROL_BUILD
        Some((e.nodes, widest))
    }

    #[inline(never)]
    fn micro_rank(&mut self, sr: &SplitRuns, scratch: &mut [u8]) -> Option<(u32, u32)> {
        self.rle_meta.reset();
        let tape = FlatSlice::create(scratch)?;
        let (header, arena) = self.edges.split_at_mut(4 * sr.ns);
        Some(rank_nodes(sr, header, arena, tape.limit))
    }
}

// Canonical name = one-based position in the top order. Also check both
// directions, every node exactly once, and V6b word and link bounds.
fn canonical(a: &[u32], nodes: u32) -> Vec<[u32; 3]> {
    let mut ids = vec![0; nodes as usize];
    let mut order = Vec::new();
    for side in [0, 1] {
        let mut seen = vec![false; nodes as usize];
        let mut prev = 0;
        for i in 1..nodes {
            let id = a[4 * prev as usize + side] >> 16;
            assert!(id > 0 && id < nodes && !seen[id as usize]);
            seen[id as usize] = true;
            let node = &a[4 * id as usize..][..4];
            assert_eq!(node[side] & 65535, prev);
            assert!(node[2] > 0 && node[3] & FLAT_MASK <= 255);
            if side == 0 {
                ids[id as usize] = i;
            }
            order.push([ids[id as usize], node[2], node[3]]);
            prev = id;
        }
        assert_eq!(a[4 * prev as usize + side] >> 16, 0);
        assert_eq!(a[side] & 65535, prev);
    }
    order
}

#[derive(Default)]
struct Arm {
    sr: SplitRuns,
    kernel: Kernel,
    tail: Vec<u8>,
}

impl Arm {
    fn run<const RANK: bool>(&mut self, input: &Input) -> ([u64; 3], usize, u32, u32) {
        let sr = &mut self.sr;
        sr.raw_strips.clone_from(&input.raw);
        sr.thin_runs.clone_from(&input.thin);
        self.tail.resize(1 << 19, 0);
        let t = Instant::now();
        let f = if RANK { finish_rank } else { finish_control };
        let (n, equiv) = f(sr, input.cnt, input.n, input.p).unwrap();
        black_box(&*sr);
        let t1 = Instant::now();
        if RANK {
            self.kernel.micro_stage_rank(sr);
        } else {
            self.kernel.micro_stage_control(sr);
        }
        let t2 = Instant::now();
        let (nodes, widest) = if RANK {
            self.kernel.micro_rank(sr, &mut self.tail)
        } else {
            self.kernel
                .micro_control::<Narrow>(sr.ns, n as u32, &mut self.tail)
        }
        .unwrap();
        black_box((&self.kernel.edges, &self.tail, nodes, widest));
        let end = Instant::now();
        let times = [t1 - t, t2 - t1, end - t2].map(|dt| dt.as_nanos() as u64);
        (times, equiv, nodes, widest)
    }
}

#[derive(Default)]
pub struct RankBench {
    inputs: Vec<Input>,
    control: Arm,
    rank: Arm,
}

impl RankBench {
    pub fn add(&mut self, l: &[u8], p: usize) {
        self.inputs.push(Input::new(l, p));
    }

    pub fn check(&mut self) {
        for input in &self.inputs {
            let (_, e, nodes, w) = self.control.run::<false>(input);
            let (_, er, nr, wr) = self.rank.run::<true>(input);
            assert_eq!((e, nodes, w), (er, nr, wr));
            let (c, r) = (&self.control.sr, &self.rank.sr);
            assert_eq!(
                (c.ns, c.m, c.mark, c.mark_byte, c.runs),
                (r.ns, r.m, r.mark, r.mark_byte, r.runs)
            );
            assert_eq!(c.thin_runs, r.thin_runs);
            assert_eq!(c.thin_cnt, r.thin_cnt);
            assert_eq!(c.thick, r.thick);
            let off = 4 * c.ns;
            assert_eq!(
                canonical(&self.control.kernel.edges[off..], nodes),
                canonical(&self.rank.kernel.edges[off..], nr)
            );
        }
    }

    pub fn measure<const RANK: bool>(&mut self) -> [u64; 3] {
        let arm = if RANK {
            &mut self.rank
        } else {
            &mut self.control
        };
        let mut ns = [0; 3];
        for input in &self.inputs {
            let (times, _, _, _) = arm.run::<RANK>(input);
            for j in 0..3 {
                ns[j] += times[j];
            }
        }
        ns
    }
}
