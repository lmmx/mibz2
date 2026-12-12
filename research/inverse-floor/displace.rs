#[derive(Clone)]
struct Mass {
    raw: Vec<u32>,
    full: Vec<u32>,
}
impl Mass {
    fn measure(s: &Open) -> Self {
        let mut raw = vec![];
        let mut full = vec![];
        for w in s.ends.windows(2) {
            let ((a, x), (b, y)) = (w[0], w[1]);
            let common: u32 = s.t.ops[a as usize..b as usize].iter().map(|x| x & 63).sum();
            let edits = &s.c.stops[(x >> 10) as usize..(y >> 10) as usize];
            raw.push(common + edits.len() as u32);
            full.push(
                common
                    + edits
                        .iter()
                        .map(|&(_, at)| u32::from(s.t.pool[at as usize]))
                        .sum::<u32>(),
            );
        }
        assert_eq!(raw.iter().sum::<u32>() as usize, s.t.n);
        raw.shrink_to_fit();
        full.shrink_to_fit();
        Self { raw, full }
    }
}
#[derive(Default)]
struct Scratch {
    slots: Vec<(u32, u32)>,
}
impl Scratch {
    // Writes placements in the same indexing as physical command ranges.
    // Does not move any command, cursor, source range or emitted byte.
    fn bind<const M: usize, const EARLY: bool>(&mut self, s: &Open, m: &Mass) -> usize {
        let count = s.ends.len() - 1;
        self.slots.resize(count, (0, 0));
        let mut off = 0u32;
        let mut j = s.pivot;
        for left in (0..count).rev() {
            let start = off;
            let after = s.ends[j + 1].1;
            if EARLY {
                off += m.full[j]
            } else {
                let first = (s.ends[j].1 >> 10) as usize;
                let part = &s.c.stops[first..(after >> 10) as usize];
                off += m.raw[j] - part.len() as u32;
                for &(_, pos) in part {
                    off += u32::from(s.t.pool[pos as usize])
                }
            }
            self.slots[j] = (start, off);
            let v = (after & 1023) as usize;
            if v == 0 {
                assert_eq!(left, 0);
                return off as usize;
            }
            let k = v - 1;
            let q = k ^ s.get::<M>(k >> 1) as usize;
            j = q + usize::from(q >= s.pivot);
        }
        unreachable!()
    }
    #[inline(never)]
    fn place(&self, s: &Open, buf: &mut Vec<u8>, from: usize, stop: usize) -> usize {
        if buf.len() < stop + 32 {
            buf.resize(stop + 32, 0)
        }
        let mut start = 0usize;
        let mut first = 0usize;
        for (&(a, b), &(op, tail)) in self.slots.iter().zip(&s.ends[1..]) {
            let mut x = from + a as usize;
            let end = from + b as usize;
            let saved: [u8; 32] = buf[end..end + 32].try_into().unwrap();
            let after = (tail >> 10) as usize;
            for &(mark, at) in &s.c.stops[first..after] {
                x = send(&s.t.ops[start..mark as usize], &s.t.pool, buf, x);
                let v = buf[x - 1];
                let n = s.t.pool[at as usize] as usize;
                buf[x..x + n].fill(v);
                x += n;
                start = mark as usize;
            }
            x = send(&s.t.ops[start..op as usize], &s.t.pool, buf, x);
            assert_eq!(x, end);
            buf[end..end + 32].copy_from_slice(&saved);
            start = op as usize;
            first = after;
        }
        stop
    }
    fn run<const M: usize, const EARLY: bool>(
        &mut self,
        s: &Open,
        m: &Mass,
        buf: &mut Vec<u8>,
        from: usize,
    ) -> usize {
        let size = self.bind::<M, EARLY>(s, m);
        self.place(s, buf, from, from + size)
    }
}
const MODES: usize = 7;
#[cfg(test)]
mod guard_tests {
    use super::*;
    #[test]
    fn disjoint_ranges() {
        let mut rng = 0x1234_5abe_467b_7739u64;
        let mut pick = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            rng as usize
        };
        let mut tmp = Scratch::default();
        let mut hits = 0;
        for trial in 0..6000 {
            let n = if trial % 3 == 0 {
                193
            } else {
                1 + pick() % 192
            };
            let mut order: Vec<usize> = (0..n).collect();
            for j in (1..n).rev() {
                order.swap(j, pick() % (j + 1));
            }
            let p = order[0];
            let mut after = vec![0; n];
            for w in order.windows(2) {
                after[w[0]] = (w[1] + usize::from(w[1] < p)) as u32;
            }
            let mut s = Open {
                pivot: p,
                ends: vec![(0, 0)],
                side: [0; 3],
                t: Tape::default(),
                c: Cursor::default(),
                proof: vec![],
                probe: vec![],
                payload: vec![],
            };
            let mut runs = vec![];
            for next in after {
                let mut part = vec![];
                let z = match trial % 8 {
                    0 => 0,
                    1 => 1,
                    2 => 2,
                    3 => 31,
                    4 => 32,
                    5 => 33,
                    _ => pick() % 67,
                };
                for j in (0..z).step_by(32) {
                    let w = (z - j).min(32) as u32;
                    s.t.ops.push(((s.t.pool.len() as u32) << 6) | w);
                    for _ in 0..w {
                        let x = pick() as u8;
                        s.t.pool.push(x);
                        part.push(x)
                    }
                    s.t.n += w as usize;
                }
                if trial % 4 != 0 && pick() % 4 == 0 {
                    let v = pick() as u8;
                    let count = match trial % 5 {
                        0 => 0,
                        1 => 255,
                        _ => pick() as u8,
                    };
                    s.t.ops.push(((s.t.pool.len() as u32) << 6) | 4);
                    s.t.pool.extend_from_slice(&[v; 4]);
                    s.c.stops
                        .push((s.t.ops.len() as u32, s.t.pool.len() as u32));
                    s.t.pool.push(count);
                    part.resize(part.len() + 4 + count as usize, v);
                    s.t.n += 5;
                }
                runs.push(part);
                s.ends.push((
                    s.t.ops.len() as u32,
                    ((s.c.stops.len() as u32) << 10) | next,
                ));
                hits += 1;
            }
            s.t.pool.resize(s.t.pool.len() + 32, 0xee);
            let mut want = vec![13; pick() % 47];
            let from = want.len();
            for k in order {
                want.extend_from_slice(&runs[k]);
            }
            let mut buf = vec![13; want.len() + 64];
            let m = Mass::measure(&s);
            let end = tmp.run::<1, false>(&s, &m, &mut buf, from);
            assert_eq!(end, want.len());
            assert_eq!(&buf[..end], want);
            assert!(buf[end..].iter().all(|x| *x == 13));
            buf[from..end].fill(222);
            assert_eq!(tmp.run::<1, true>(&s, &m, &mut buf, from), end);
            assert_eq!(&buf[..end], want);
            assert!(buf[end..].iter().all(|x| *x == 13));
        }
        println!("synthetic ranges {hits}");
    }
}
