//! H3 offline oracle. The unfilled cells may never be read. Counts include
//! all O slots, then overwrites and additional ranks from positive winners.
use super::Product;
use std::collections::BinaryHeap;
const MASK: u32 = (1 << 20) - 1;
const CAP: usize = 4096;

fn belady(trace: &[u32], limit: usize) -> usize {
    let mut queue = BinaryHeap::new();
    let mut next = vec![usize::MAX; limit.div_ceil(16)];
    let mut when = vec![0; trace.len()];
    for (i, &x) in trace.iter().enumerate().rev() {
        let l = x as usize / 16;
        when[i] = next[l];
        next[l] = i;
    }
    let mut alive = vec![false; next.len()];
    let mut misses = 0;
    for (i, &x) in trace.iter().enumerate() {
        let l = x as usize / 16;
        if !alive[l] {
            if misses >= CAP {
                loop {
                    let (_, e) = queue.pop().unwrap();
                    if alive[e] {
                        alive[e] = false;
                        break;
                    }
                }
            }
            misses += 1;
            alive[l] = true;
        }
        queue.push((when[i], l));
    }
    misses
}
impl<const B: u32> Product<B> {
    pub fn address(&self, r: &[u16]) -> (Vec<u8>, [usize; 12]) {
        let n = (self.limit - (B - 1)) as usize;
        let mut codes = vec![u32::MAX; n];
        let mut rows = self.hist.clone();
        let mut q = 0;
        let mut i = 0;
        let mut writes = 0;
        while i < r.len() {
            let w = r[i];
            let c = (w >> 8) as usize;
            let mut d = (w & 255) as u32;
            i += 1;
            if d == 127 {
                while i < r.len() && r[i] >> 8 == w >> 8 {
                    d += (r[i] & 255) as u32;
                    i += 1;
                }
            }
            let a = rows[c] - (B - 1);
            for j in (0..d.min(B - 1)).chain((B - 1).max(d.saturating_sub(B - 1))..d) {
                codes[(a + j) as usize] = (c as u32) << 20 | (q + j);
                writes += 1;
            }
            q += d;
            rows[c] += d;
        }
        let mut desc = Vec::new();
        let mut extra = 0;
        let mut patched = 0;
        for z in &self.choices {
            if z.len == 0 {
                continue;
            }
            let key = desc.len() as u32 + 256;
            assert!(key < 4096);
            desc.push(z.slice(&self.words));
            for x in z.lo.max(B - 1)..z.hi {
                let j = (x - (B - 1)) as usize;
                extra += usize::from(codes[j] == u32::MAX);
                codes[j] = (key << 20) | ((j as u32).wrapping_add(z.delta));
                patched += 1;
            }
        }
        let mut idx = self.mark - (B - 1);
        let seed = usize::from(self.lookup(self.mark).is_none() && self.initial.len > 0);
        let mut out = Vec::with_capacity(n);
        if seed == 1 {
            idx = idx.wrapping_add(self.initial.delta);
            out.extend_from_slice(self.initial.slice(&self.words));
        }
        let mut trace = Vec::new();
        let mut positives = seed;
        while out.len() < n {
            trace.push(idx);
            let z = codes[idx as usize];
            assert_ne!(z, u32::MAX);
            let key = (z >> 20) as usize;
            idx = z & MASK;
            if key < 256 {
                out.push(key as u8)
            } else {
                positives += 1;
                out.extend_from_slice(desc[key - 256]);
            }
        }
        out.truncate(n);
        let b = belady(&trace, n);
        trace.sort_unstable();
        let mut lines = [0usize; 16];
        if !trace.is_empty() {
            lines.fill(1);
            for x in trace.windows(2) {
                for (j, l) in lines.iter_mut().enumerate() {
                    *l += usize::from((x[0] + j as u32) / 16 != (x[1] + j as u32) / 16)
                }
            }
        }
        let m = *lines.iter().min().unwrap();
        assert!(b >= lines[0]);
        (
            out,
            [
                writes,
                patched,
                extra,
                desc.len(),
                trace.len() + seed,
                positives,
                seed,
                lines[0],
                m,
                m.saturating_sub(CAP),
                b,
                b.saturating_sub(CAP),
            ],
        )
    }
}
