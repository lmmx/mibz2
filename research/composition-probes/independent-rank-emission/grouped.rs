//! E5 on checked, disjoint pages. The sole new spelling path is safe Rust.
#![forbid(unsafe_code)]
use super::*;
use crate::specimen::Block;
use std::time::Instant;

#[inline(never)]
fn word_and_literals(
    mut page: &[u8],
    dst: &mut [u8],
    slots: &[[u8; 16]],
    widths: &[u8],
    long: &[u8],
    avx2: bool,
) -> Option<usize> {
    let mut d = 0;
    if slots.len() != widths.len() {
        return None;
    }
    while page.len() >= 10 && dst.len() - d >= 20 {
        let w = usize::from(u16::from_le_bytes([page[0], page[1]]));
        let raw: [u8; 8] = page[2..10].try_into().unwrap();
        let next = u64::from_le_bytes(raw);
        // The first set high-byte bit has offset in 16*k + 8..=16*k + 15.
        // All literal gives 64. Only the first k bytes of our store are committed.
        let k = ((next & 0xff00_ff00_ff00_ff00).trailing_zeros() >> 4) as usize;
        let slot = slots.get(w)?;
        let width = widths[w];
        if width == LONG {
            let bytes = long_word(slot, long);
            if bytes.len() > dst.len() - d - 4 {
                break;
            }
            copy_long_slice(&mut dst[d..d + bytes.len()], bytes);
            d += bytes.len();
        } else {
            dst[d..d + 16].copy_from_slice(slot);
            d += usize::from(width);
        }
        dst[d..d + 4].copy_from_slice(&[raw[0], raw[2], raw[4], raw[6]]);
        d += k;
        page = &page[2 + 2 * k..];
    }
    Some(d + spell_program_page(page, dst.get_mut(d..)?, slots, widths, long, avx2)?)
}

#[derive(Default)]
pub(crate) struct Pages {
    arena: Arena,
    links: Vec<u32>,
    tape: Vec<u8>,
    sequence: Vec<(usize, usize)>,
}
impl Pages {
    pub(crate) fn prepare(&mut self, b: &Block) {
        self.links.clone_from(&b.links);
        let max = b.m / DIRECT_CODES + N + 2;
        let n = max * DIRECT_PAGE_BYTES;
        self.tape.resize(n, 0);
        let bits = b.bits as u32;
        let stop = (u32::MAX >> bits).min(65535);
        let (path, _, heads, tails, used) = self
            .arena
            .chase_pages(
                &mut self.links,
                b.root as u32,
                bits,
                stop,
                max,
                &mut BackDirect {
                    out: &mut self.tape,
                    n,
                },
            )
            .unwrap();
        self.sequence.clear();
        let mut total = 0;
        for seg in path {
            let mut p = heads[seg];
            while p != NONE_PAGE {
                let cnt = if p == tails[seg] {
                    used[seg] as usize
                } else {
                    DIRECT_CODES
                };
                let start = page_start(n, p, DIRECT_PAGE_BYTES);
                self.sequence.push((start, start + 2 * cnt));
                total += cnt;
                p = self.arena.next_page[usize::from(p)];
            }
        }
        assert_eq!(total, b.m);
        assert_eq!(self.links, b.links);
    }
    pub(crate) fn count(&self) -> usize {
        self.sequence.len()
    }

    #[inline(never)]
    pub(crate) fn emit<const GROUP: bool>(
        &self,
        b: &Block,
        dst: &mut [u8],
        k: Kernels,
    ) -> (u32, u128) {
        let t = Instant::now();
        let (mut d, mut at, mut sum) = (0, 0, !0u32);
        for &(lo, hi) in &self.sequence {
            let page = &self.tape[lo..hi];
            let out = &mut dst[d..];
            d += if GROUP {
                word_and_literals(page, out, &b.slots, &b.lens, &b.long, k.avx2)
            } else {
                spell_program_page(page, out, &b.slots, &b.lens, &b.long, k.avx2)
            }
            .unwrap();
            if d - at >= 16 << 10 {
                sum = crc::update_with(sum, &dst[at..d], k);
                at = d;
            }
        }
        assert_eq!(d, b.end);
        let check = !crc::update_with(sum, &dst[at..d], k);
        (check, t.elapsed().as_nanos())
    }
}
