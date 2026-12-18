//! A dictionary plus either the edited permutation or checked pages.
//! The construction arena is worker-local and is never part of a plan.
#![forbid(unsafe_code)]

use super::{long_word, records_injective, within_cap, OpenCellsOf, Runs, INLINE, LIMIT, LONG};
use crate::Kernels;
use std::mem;

const EARLY: bool = cfg!(early_links);
const PAGE_CODES: usize = 256;
const NONE_PAGE: u16 = u16::MAX;
const N: usize = 96;
const LANES: usize = 8;
const QUANTUM: usize = 32;
const CRC_TILE: usize = 32 << 10;

#[derive(Default)]
pub(crate) struct Ticket {
    m: usize,
    root: u32,
    bits: u32,
    links: Vec<u32>,
    dict: Dictionary,
    tape: Option<Box<Tape>>,
}

#[derive(Default)]
struct Dictionary {
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    spelling: Vec<u8>,
}

pub(crate) struct Tape {
    pages: Vec<[u16; PAGE_CODES]>,
    next_page: Vec<u16>,
    path: [usize; N],
    head: [u16; N],
    tail: [u16; N],
    tail_len: [u16; N],
}

impl Default for Tape {
    fn default() -> Self {
        Self {
            pages: Vec::new(),
            next_page: Vec::new(),
            path: [0; N],
            head: [NONE_PAGE; N],
            tail: [NONE_PAGE; N],
            tail_len: [0; N],
        }
    }
}

impl<const FORCED: bool> OpenCellsOf<FORCED> {
    pub(crate) fn try_ticket(
        &mut self,
        r: &Runs,
        n: usize,
        p: u32,
        scratch: &mut Vec<u8>,
        next: &mut Ticket,
    ) -> Option<usize> {
        let recs = r.records();
        let cap = Self::cap(recs.len(), n, p)?;
        if cap.m != u32::MAX
            && !crate::cells::lazy_counts_admit(recs.len(), n)
            && !within_cap(recs, p, LIMIT, cap)
        {
            return None;
        }
        let o = &mut self.open;
        let (stats, root, bits) = o.construct_and_record::<true, true, true>(
            recs,
            records_injective(recs),
            n as u32,
            p,
            LIMIT,
            cap,
            scratch,
        )?;
        let m = stats.retained;
        let len = super::interval_rle::prepare(o, n, m, root, bits)?;
        // Counts are additive over a complete cycle. The early cut defers
        // the coverage check to Finish. No result is exposed on refusal.
        if EARLY {
            next.m = m;
            next.root = root;
            next.bits = bits;
            mem::swap(&mut next.links, &mut o.edges);
        } else {
            let tape = next.tape.get_or_insert_with(Default::default);
            tape.chase(&mut o.edges[..m], root, bits, o.lens.len())?;
        }
        mem::swap(&mut next.dict.inline16, &mut o.inline16);
        mem::swap(&mut next.dict.lens, &mut o.lens);
        mem::swap(&mut next.dict.spelling, &mut o.spelling);
        #[cfg(ticket_witness)]
        {
            let held = next.dict.inline16.capacity() * INLINE
                + next.dict.lens.capacity()
                + next.dict.spelling.capacity()
                + next.links.capacity() * 4
                + next.tape.as_ref().map_or(0, |t| t.heap());
            eprintln!(
                "ticket {} {} {} {} {} {}",
                n,
                len,
                m,
                held,
                scratch.capacity(),
                next.tape.as_ref().map_or(0, |t| t.next_page.len())
            );
        }
        Some(len)
    }
}

impl Ticket {
    pub(crate) fn finish(
        &mut self,
        dst: &mut [u8],
        k: Kernels,
        local: &mut Option<Box<Tape>>,
    ) -> Option<u32> {
        let tape = if EARLY {
            let t = local.get_or_insert_with(Default::default);
            t.chase(
                self.links.get_mut(..self.m)?,
                self.root,
                self.bits,
                self.dict.lens.len(),
            )?;
            t
        } else {
            self.tape.as_mut()?
        };
        #[cfg(ticket_witness)]
        eprintln!(
            "spell {} {} {}",
            dst.len(),
            tape.next_page.len(),
            tape.heap()
        );
        tape.spell(&self.dict, dst, k)
    }
}

impl Tape {
    #[cfg(ticket_witness)]
    fn heap(&self) -> usize {
        self.pages.capacity() * PAGE_CODES * 2 + self.next_page.capacity() * 2
    }

    fn chase(&mut self, links: &mut [u32], root: u32, bits: u32, words: usize) -> Option<()> {
        let m = links.len();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return None;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if words > stop as usize || m > 1 << bits {
            return None;
        }
        let max_pages = m / PAGE_CODES + N + 2;
        if max_pages >= usize::from(NONE_PAGE) {
            return None;
        }
        if self.pages.len() < max_pages {
            self.pages.reserve_exact(max_pages - self.pages.len());
            self.pages.resize(max_pages, [0; PAGE_CODES]);
        }
        self.next_page.clear();
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let mut head = [NONE_PAGE; N];
        let mut tail = [NONE_PAGE; N];
        let mut tail_len = [0u16; N];
        // The graph dies here. Restoring sentinels cannot make an edited
        // dictionary safe for a raw replay. Any replay rebuilds from Runs.
        let (path, _) = self.chase_pages(
            links,
            &initial,
            root,
            bits,
            stop,
            max_pages,
            &mut head,
            &mut tail,
            &mut tail_len,
        )?;
        self.path = path;
        self.head = head;
        self.tail = tail;
        self.tail_len = tail_len;
        Some(())
    }

    fn spell(&self, dict: &Dictionary, dst: &mut [u8], k: Kernels) -> Option<u32> {
        let mut d = 0;
        let mut from = 0;
        let mut crc = !0;
        for &seg in &self.path {
            let mut p = self.head[seg];
            loop {
                let page = self.pages.get(usize::from(p))?;
                let last = p == self.tail[seg];
                let count = if last {
                    usize::from(self.tail_len[seg])
                } else {
                    PAGE_CODES
                };
                // No evacuation, endian conversion or widening. Copy full
                // slots in the interior. Only a committed prefix enters CRC.
                for &code in &page[..count] {
                    let c = usize::from(code);
                    let len = *dict.lens.get(c)?;
                    let slot = &dict.inline16[c];
                    if len == LONG {
                        let bytes = long_word(slot, &dict.spelling);
                        dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);
                        d += bytes.len();
                    } else {
                        let take = usize::from(len);
                        if d + INLINE <= dst.len() {
                            dst[d..d + INLINE].copy_from_slice(slot);
                        } else {
                            dst.get_mut(d..d + take)?.copy_from_slice(&slot[..take]);
                        }
                        d += take;
                    }
                }
                while d - from >= CRC_TILE {
                    crc = crate::crc::update_with(crc, &dst[from..from + CRC_TILE], k);
                    from += CRC_TILE;
                }
                if last {
                    break;
                }
                p = self.next_page[usize::from(p)];
            }
        }
        if d != dst.len() {
            return None;
        }
        Some(!crate::crc::update_with(crc, &dst[from..], k))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_cycle_reuses_pages_and_stays_inside_the_destination() {
        let mut dict = Dictionary::default();
        let mut words = vec![];
        for (i, n) in [0, 1, 3, 15, 16, 17, 31, 64, 256].into_iter().enumerate() {
            let word: Vec<u8> = (0..n).map(|j| (i + j) as u8).collect();
            let (arr, len) = if n <= INLINE {
                let mut slot = [0; INLINE];
                slot[..n].copy_from_slice(&word);
                (slot, n as u8)
            } else {
                let start = dict.spelling.len() as u32;
                dict.spelling.extend_from_slice(&word);
                (
                    super::super::long_slot(start, dict.spelling.len() as u32),
                    LONG,
                )
            };
            dict.inline16.push(arr);
            dict.lens.push(len);
            words.push(word);
        }
        let k = Kernels::detect();
        let mut tape = Tape::default();
        for m in [24_576, 96, 97, 768, 999, 16_383, 384] {
            let mut want = Vec::new();
            let mut edges = vec![0; m];
            let root = m - 1;
            // Coprime step -1, with unequal segments when m % 96 != 0.
            for i in 0..m {
                let a = root - i;
                let code = i % words.len();
                edges[a] = ((code as u32) << 15) | ((a + m - 1) % m) as u32;
                want.extend_from_slice(&words[code]);
            }
            let want_crc = !crate::crc::update_with(!0, &want, k);
            tape.chase(&mut edges, root as u32, 15, words.len())
                .unwrap();
            let n = want.len();
            let mut dst = vec![0xfb; n + 2];
            assert_eq!(tape.spell(&dict, &mut dst[1..=n], k), Some(want_crc));
            assert_eq!(&dst[1..=n], want.as_slice());
            assert_eq!([dst[0], dst[n + 1]], [0xfb; 2]);
            assert_eq!(tape.spell(&dict, &mut dst[1..n], k), None);
            assert_eq!(tape.spell(&dict, &mut dst[1..], k), None);
        }
    }

    #[test]
    fn rejects_split_cycle_and_short_or_impossible_graphs() {
        let mut tape = Tape::default();
        let links: Vec<u32> = (0..256).map(|x| (x + 2) % 256).collect();
        for (root, bits, words) in [(1, 8, 1), (1, 7, 1), (1, 8, 65_536), (256, 8, 1)] {
            assert_eq!(tape.chase(&mut links.clone(), root, bits, words), None);
        }
        assert_eq!(tape.chase(&mut [0; 95], 1, 8, 1), None);
        assert_eq!(tape.chase(&mut [257; 256], 1, 9, 1), None);
    }
}
