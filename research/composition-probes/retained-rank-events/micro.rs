use crate::block::CompactSymbols as Input;

struct Bench {
    r: Runs,
    kernel: Kernel,
    out: Vec<u8>,
}

impl Bench {
    fn new() -> Self {
        Self {
            r: Runs::default(),
            kernel: Kernel::default(),
            out: Vec::new(),
        }
    }
    fn front(&mut self, arm: usize, z: &Input, k: Kernels) -> Option<usize> {
        match arm {
            0 => crate::runs::plain_front(z, &mut self.r, k),
            1 => crate::runs::front_compact(z, &mut self.r, k).ok(),
            2 => crate::runs::split_front(z, &mut self.r, k),
            _ => crate::runs::ordinal_front(z, &mut self.r, k),
        }
    }
    fn first(&mut self, arm: usize, p: u32, n: usize) -> (First, usize, outq::Heads, bool) {
        let kernel = &mut self.kernel;
        let out = &mut self.out;
        if arm == 3 {
            return kernel.ordinal_first(&self.r.ord, n, p, out);
        }
        if arm == 2 {
            return kernel.split_only(&self.r.split, n, p, out);
        }
        let recs = self.r.records();
        let cap = OpenCells::cap(recs.len(), n, p).unwrap();
        if cap.m != u32::MAX && !crate::cells::lazy_counts_admit(recs.len(), n) {
            assert!(within_cap(recs, p, LIMIT, cap));
        }
        out.resize(n + INLINE, 0);
        if arm == 0 {
            assert!(records_injective(recs));
            kernel.construct_first_slot8(recs, p, cap, out)
        } else {
            assert!(self.r.thin_valid);
            kernel.hint_thin = Some(self.r.thin_est);
            kernel.construct_first_flat(recs, p, cap, out)
        }
    }

    fn audit(
        &mut self,
        arm: usize,
        n: usize,
        p: u32,
    ) -> (Vec<u32>, Vec<u32>, Vec<u8>, usize, usize) {
        let (f, ns, heads, over) = self.first(arm, p, n);
        assert!(!over);
        let k = &mut self.kernel;
        let strips = k.edges[..3 * ns].to_vec();
        let (stats, mark, bits) =
            k.finish::<true, true>(&f, ns, &[], n as u32, p, LIMIT, &mut self.out, &heads);
        let edges = k.edges[..stats.retained].to_vec();
        k.walk(n, stats.retained, mark, bits, &mut self.out);
        (strips, edges, self.out[..n].to_vec(), ns, stats.retained)
    }
}

pub fn probe() {
    use crate::{
        bits::Bits,
        block::{read_item_compact, CompactItem},
    };
    use std::{hint::black_box as bb, time::Instant};
    let args: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&args[1]).unwrap();
    let k = Kernels::detect();
    let mut b: [Bench; 4] = std::array::from_fn(|_| Bench::new());
    let mut at = 0;
    let mut blocks = Vec::new();
    let mut census = [0usize; 6];
    while at < data.len() {
        assert_eq!(&data[at..at + 3], b"BZh");
        let level = u32::from(data[at + 3] - b'0');
        let mut br = Bits::at(&data, (at + 4) as u64 * 8);
        while let CompactItem::Block(z) = read_item_compact(&mut br, level, Default::default())
            .unwrap()
            .0
        {
            if !crate::runs::takes_runs_compact(&z) {
                continue;
            }
            let Some(n) = b[2].front(2, &z, k) else {
                continue;
            };
            for j in [0, 1, 3] {
                assert_eq!(
                    b[j].front(j, &z, k),
                    Some(n),
                    "block {}, arm {j}",
                    census[0]
                );
            }
            let p = z.orig_ptr;
            let want = b[0].audit(0, n, p);
            for j in 1..4 {
                let got = b[j].audit(j, n, p);
                assert_eq!(got.3, want.3);
                assert_eq!(got.4, want.4);
                assert!(got.0 == want.0, "strip mismatch on {} arm {j}", census[0]);
                assert!(got.1 == want.1, "edge mismatch on {} arm {j}", census[0]);
                assert!(got.2 == want.2, "raw mismatch on {} arm {j}", census[0]);
            }
            for (v, w) in census.iter_mut().zip([
                1,
                n,
                b[0].r.records().len(),
                b[3].r.ord.events.len(),
                want.3,
                want.4,
            ]) {
                *v += w;
            }
            blocks.push(z);
        }
        at = br.bit_pos().div_ceil(8) as usize;
    }
    eprintln!("blocks rows records events strips retained {census:?}");
    assert_eq!(census[0], 233);
    let mut seed = args[3].parse::<u64>().unwrap();
    let names = ["stock", "guard", "gap", "order"];
    for i in 0..=args[2].parse::<usize>().unwrap() {
        let mut order = [0usize, 1, 2, 3];
        for j in (1..4).rev() {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            order.swap(j, seed as usize % (j + 1));
        }
        for j in order {
            let work = &mut b[j];
            let mut ps = [0u128; 2];
            for z in &blocks {
                let t = Instant::now();
                let n = work.front(j, bb(z), k).unwrap();
                ps[0] += t.elapsed().as_nanos();
                let t = Instant::now();
                bb(work.first(j, z.orig_ptr, n));
                bb((&work.kernel, &work.out));
                ps[1] += t.elapsed().as_nanos();
            }
            println!("{i} {} {} {} {}", names[j], ps[0], ps[1], ps[0] + ps[1]);
        }
    }
}
