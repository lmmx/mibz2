//! Build epoch-resolved tickets while sealing. No duplicate Band stream.
#![forbid(unsafe_code)]
use super::FlatQ16;

// At most 3 × 8192 × 16 bytes of recycled ticket payload per worker.
// Stop issuing to a full queue. The caller refuses the entire set.
const LIMIT_PER_QUEUE: usize = 8192;

#[derive(Default)]
pub(in crate::open) struct Widths {
    queues: [Vec<Ticket>; 3],
    pub(in crate::open) active: bool,
    overflow: bool,
    #[cfg(test)]
    limit: Option<usize>,
    #[cfg(test)]
    begun: usize,
}

pub(in crate::open) struct Cursor {
    q: u32,
    ep: usize,
    fence: u32,
}

struct Ticket {
    slot: u32,
    dst: u32,
    hi: u32,
    len: u32,
}

impl FlatQ16 {
    #[inline(always)]
    pub(in crate::open) fn begin_tickets(&mut self, active: bool) {
        self.widths.active = active;
        self.widths.overflow = false;
        if active {
            #[cfg(test)]
            {
                self.widths.begun += 1;
            }
            for q in &mut self.widths.queues {
                q.clear();
            }
        }
    }

    #[inline(always)]
    pub(in crate::open) fn first_slot(&self, a: usize) -> Cursor {
        Cursor {
            q: self.bases[a],
            ep: 0,
            fence: if self.ep_count > 0 {
                self.ep_pos[a][0]
            } else {
                u32::MAX
            },
        }
    }

    #[inline(always)]
    pub(in crate::open) fn issue(
        &mut self,
        c: &mut Cursor,
        a: usize,
        mut dst: u32,
        len: u32,
        hi: u32,
    ) {
        let end = c.q + len;
        if end <= c.fence {
            self.widths.push(c.q, dst, hi | (c.ep as u32) << 16, len);
            c.q = end;
            return;
        }
        while c.q < end {
            // Empty and coincident boundaries advance the epoch, never the source.
            while c.q >= c.fence {
                c.ep += 1;
                c.fence = if c.ep < self.ep_count {
                    self.ep_pos[a][c.ep]
                } else {
                    u32::MAX
                };
            }
            let take = end.min(c.fence) - c.q;
            self.widths.push(c.q, dst, hi | (c.ep as u32) << 16, take);
            c.q += take;
            dst += take;
        }
    }
}

impl Widths {
    #[inline(always)]
    fn push(&mut self, slot: u32, dst: u32, hi: u32, len: u32) {
        let class = usize::from(len >= 4) + usize::from(len >= 8);
        let q = &mut self.queues[class];
        let max = LIMIT_PER_QUEUE;
        #[cfg(test)]
        let max = self.limit.unwrap_or(max);
        if q.len() == max {
            self.overflow = true;
            return;
        }
        q.push(Ticket { slot, dst, hi, len });
    }

    #[inline]
    pub(in crate::open) fn decline(&self, incompatible: bool) -> bool {
        self.active && (self.overflow || incompatible)
    }

    #[inline(always)]
    pub(super) fn wire(&self, out: &[u8], edges: &mut [u32]) {
        for t in &self.queues[0] {
            let (d, s) = t.extents(out, edges);
            let n = d.len();
            fill::<1>(s, d, 0, t.hi);
            fill::<1>(s, d, n / 2, t.hi);
            fill::<1>(s, d, n - 1, t.hi);
        }
        for t in &self.queues[1] {
            let (d, s) = t.extents(out, edges);
            let n = d.len();
            fill::<4>(s, d, 0, t.hi);
            fill::<4>(s, d, n - 4, t.hi);
        }
        for t in &self.queues[2] {
            let (d, s) = t.extents(out, edges);
            let last = d.len() - 8;
            let mut i = 0;
            while i < last {
                fill::<8>(s, d, i, t.hi);
                i += 8;
            }
            fill::<8>(s, d, last, t.hi);
        }
    }
}

impl Ticket {
    #[inline(always)]
    fn extents<'a, 'b>(&self, out: &'a [u8], edges: &'b mut [u32]) -> (&'b mut [u32], &'a [u8]) {
        let (i, j, n) = (self.slot as usize, self.dst as usize, self.len as usize);
        (&mut edges[j..j + n], &out[2 * i..2 * (i + n)])
    }
}

// This lives inside the control's AVX2 dispatch. All accesses stay slice checked.
#[inline(always)]
fn fill<const N: usize>(s: &[u8], d: &mut [u32], i: usize, hi: u32) {
    let b = &s[2 * i..2 * (i + N)];
    let e = &mut d[i..i + N];
    for k in 0..N {
        e[k] = hi | u32::from(u16::from_le_bytes([b[2 * k], b[2 * k + 1]]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::open::lanes;

    // Deliberately unaligned source, a nonzero queue base and reverse destinations.
    // Check every packed edge against the absolute ranks, including outside guards.
    fn check(q: &mut FlatQ16, ranks: &[u32], widths: &[usize]) {
        const A: usize = 137;
        const BASE: usize = 3;
        assert_eq!(widths.iter().sum::<usize>(), ranks.len());
        let mut data = vec![0xcd; 2 * (BASE + ranks.len()) + 1];
        for (dst, &r) in data[1 + 2 * BASE..].chunks_exact_mut(2).zip(ranks) {
            dst.copy_from_slice(&(r as u16).to_le_bytes());
        }
        q.bases[A] = BASE as u32;
        q.ep_count = (ranks.last().unwrap() >> 16) as usize;
        for ep in 0..q.ep_count {
            q.ep_pos[A][ep] = (BASE + ranks.partition_point(|&r| (r >> 16) as usize <= ep)) as u32;
        }
        q.begin_tickets(true);
        let mut cursor = q.first_slot(A);
        let mut expect = vec![u32::MAX; ranks.len() + 2];
        let mut i = 0;
        for (j, &n) in widths.iter().enumerate() {
            let dst = ranks.len() - i - n;
            let hi = (j as u32 + 1) << 20;
            q.issue(&mut cursor, A, dst as u32, n as u32, hi);
            for (k, &r) in ranks[i..i + n].iter().enumerate() {
                expect[dst + 1 + k] = hi | r;
            }
            i += n;
        }
        assert_eq!(cursor.q as usize, BASE + ranks.len());
        assert!(!q.widths.decline(false));
        let length = q
            .widths
            .queues
            .iter()
            .flatten()
            .map(|t| t.len as usize)
            .sum::<usize>();
        assert_eq!(length, ranks.len());
        let mut got = vec![u32::MAX; expect.len()];
        q.widths.wire(&data[1..], &mut got[1..1 + ranks.len()]);
        assert_eq!(got, expect);
    }

    #[test]
    fn width_exact_and_coincident_fences() {
        let mut q = FlatQ16::default();
        let ranks = [
            65533, 65534, 65535, 65536, 65537, 262143, 262144, 262149, 899999,
        ];
        check(&mut q, &ranks, &[3, 2, 4]);
        check(&mut q, &ranks, &[9]);
        check(&mut q, &[65536, 65537, 65540, 65542], &[4]);
        check(&mut q, &[0, 1, 2], &[1, 2]);
    }

    #[test]
    fn width_all_fill_tails() {
        let mut q = FlatQ16::default();
        let ranks = (0..(257 * 258 / 2)).map(|i| i * 17).collect::<Vec<_>>();
        check(&mut q, &ranks, &(1..=257).collect::<Vec<_>>());
        let ranks = (0..=65536).collect::<Vec<_>>();
        check(&mut q, &ranks, &[65537]);
    }

    #[test]
    fn width_capacity_and_reuse() {
        let mut q = FlatQ16::default();
        for (class, n) in [(0, 1), (1, 4), (2, 8)] {
            q.begin_tickets(true);
            for _ in 0..LIMIT_PER_QUEUE {
                q.widths.push(0, 0, 0, n);
            }
            assert!(!q.widths.decline(false));
            q.widths.push(0, 0, 0, n);
            assert_eq!(q.widths.queues[class].len(), LIMIT_PER_QUEUE);
            assert!(q.widths.decline(false));
            q.begin_tickets(false);
            assert!(!q.widths.active && !q.widths.decline(true));
            check(&mut q, &[1, 2, 3, 4, 8], &[5]);
        }
        assert_eq!(size_of::<Ticket>(), 16);
    }

    #[test]
    fn width_packing_refusal() {
        let mut q = FlatQ16::default();
        q.begin_tickets(true);
        for bits in 8..=20 {
            let m = 1 << bits;
            let max_words = 1 << (31 - bits);
            assert!(!q.widths.decline(!lanes::fits(false, max_words, m, bits)));
            assert!(q
                .widths
                .decline(!lanes::fits(false, max_words + 1, m, bits)));
            assert!(q.widths.decline(!lanes::fits(true, 1, m, bits)));
        }
        assert!(!lanes::fits(false, 1, 255, 8));
        assert!(lanes::fits(false, 1, 256, 8));
    }

    #[test]
    #[ignore = "needs corpora/wikidata-x4.bz2 and the split ISA"]
    fn width_wikidata_and_reject_after_seal() {
        use crate::{block, bwt::OpenCells, decode_owned, stream, Kernels, Scratch};
        use std::io::Read;
        let bytes = std::fs::read("corpora/wikidata-x4.bz2").unwrap();
        let mut source = stream::Scanner::new(stream::SliceSource(&bytes));
        let mut reference = bzip2::read::MultiBzDecoder::new(&bytes[..]);
        let k = Kernels::detect();
        let mut scratch = Scratch::<OpenCells>::default();
        let mut gold = Vec::new();
        let mut out = Vec::new();
        let (mut total, mut blocks, mut passed, mut retried, mut tickets) = (0, 0, 0, 0, 0);
        while let stream::CompactEvent::Block { mut symbols, .. } =
            source.next_compact(block::SymBuf::default()).unwrap()
        {
            let mut applied = false;
            for force in [false, true, false] {
                let q = &mut scratch.inverse.open.flatq.widths;
                let before = q.begun;
                q.limit = force.then_some(0);
                let mut returned = None;
                out = decode_owned(&mut symbols, k, &mut scratch, |n, syms| {
                    returned = Some(syms);
                    out.reserve(n.saturating_sub(out.len()));
                    out
                })
                .unwrap();
                if let Some(s) = returned {
                    symbols.syms = s;
                }
                let q = &scratch.inverse.open.flatq.widths;
                if !applied {
                    gold.resize(out.len(), 0);
                    reference.read_exact(&mut gold).unwrap();
                    total += out.len();
                    blocks += 1;
                    if q.begun > before {
                        tickets += q.queues.iter().map(Vec::len).sum::<usize>();
                    }
                }
                assert!(out == gold);
                if q.begun == before {
                    assert!(!applied);
                    break;
                }
                assert_eq!(q.begun, before + 1);
                if force {
                    retried += 1;
                } else {
                    assert!(q.active && !q.overflow);
                    passed += 1;
                }
                applied = true;
            }
        }
        assert_eq!(reference.read(&mut [0]).unwrap(), 0);
        assert_eq!((total, blocks, tickets), (838_800_784, 1724, 842_369 * 4));
        assert_eq!((passed, retried), (2 * 932, 932));
    }
}
