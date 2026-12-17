"""Patch `m1chase` for stage.py: M1 inside the chase.

The capture's 8-lane chase (a copy of `run_out_u16_v2_fast`, same unchecked link loads and the
same B5 precondition) pre-spells each lane's 32-code quantum at flush time, instead of writing
it as u16 codes: literal and short words become bytes, LONG words a (byte offset, code) entry.
Each flush appends one record to its segment's chain of 4 KiB pre pages:
  [u16 nbytes][u8 nlong][nbytes pre-spelled bytes][nlong x (u16 offset, u16 code)]
No u16 tape is written. The finish walks the segments in cycle order, copies each record's
spans and LONG words, and folds the tile CRC every 32 KiB. Any overflow refuses the program
(capture returns None; the caller rebuilds from its runs, as on any record refusal).
The flush and finish are safe Rust; the only unsafe is the copied chase's link loads.
"""

CHASE = r'''
/// m1chase: one page of pre-spelled records per 4 KiB
pub(super) const PB: usize = 4096;
/// header + 32 short words + 16 B overshoot + 32 LONG entries
const REC_MAX: usize = 3 + QUANTUM * INLINE + INLINE + QUANTUM * 4;
const NONE_PRE: u32 = u32::MAX;

/// m1chase: segment chains of pre-spelled record pages
#[derive(Default)]
pub(crate) struct Pre {
    pub(super) bytes: Vec<u8>,
    pub(super) next: Vec<u32>,
    pub(super) used: Vec<u32>,
    pub(super) order: Vec<u32>,
}

impl Arena {
    /// m1chase: `chase_pages` with pre-spelling flushes
    #[allow(clippy::too_many_arguments)]
    pub(super) fn chase_pre(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        stop: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        pre: &mut Pre,
        max_pre_pages: usize,
    ) -> Option<()> {
        let m = links.len();
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        // SAFETY: as `chase_pages`: every `(e & mask) < m` in `links` and `initial` (wired by
        // `Kernel::finish`; deferred dictionary edits change only the code half).
        let r = unsafe {
            self.run_out_prespell(links, &initial, root, bits, stop, slots, widths, pre, max_pre_pages)
        };
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        r
    }

    /// m1chase: the 8-lane chase of `run_out_u16_v2_fast`, flushing pre-spelled records.
    ///
    /// # Safety (B5)
    /// Every entry `e` in `links` and `initial` must satisfy `((e & ((1 << bits) - 1)) as usize) < links.len()`.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    unsafe fn run_out_prespell(
        &mut self,
        links: &[u32],
        initial: &[u32; N],
        root: u32,
        bits: u32,
        stop: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        pre: &mut Pre,
        max_pre_pages: usize,
    ) -> Option<()> {
        let mask = (1u32 << bits) - 1;
        let m = links.len();
        debug_assert!(links.iter().all(|&e| ((e & mask) as usize) < m));
        let links_ptr = links.as_ptr();
        let mut follower = [N; N];
        let mut head = [NONE_PRE; N];
        let mut tail = [NONE_PRE; N];
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut next = LANES;
        let mut complete = 0;
        let mut taken = 0;
        pre.next.clear();
        pre.used.clear();
        pre.order.clear();
        if pre.bytes.len() < max_pre_pages * PB {
            pre.bytes.resize(max_pre_pages * PB, 0);
        }
        let mut low = [0u8; 32];
        let mut longs = [(0u16, 0u16); QUANTUM];

        while complete < N {
            #[allow(clippy::needless_range_loop)]
            for step in 0..QUANTUM {
                for lane in 0..LANES {
                    let x = state[lane];
                    batch[lane][step] = (x >> bits) as u16;
                    let idx = (x & mask) as usize;
                    debug_assert!(idx < m);
                    state[lane] = *links_ptr.add(idx);
                }
            }
            for lane in 0..LANES {
                let part = owner[lane];
                if part == N {
                    continue;
                }
                let done = (state[lane] >> bits) == stop;
                let len = if done {
                    batch[lane]
                        .iter()
                        .position(|&x| x == stop as u16)
                        .unwrap_or(QUANTUM)
                } else {
                    QUANTUM
                };
                taken += len;
                if taken > m || len == 0 {
                    return None;
                }
                let mut tp = tail[part];
                if tp == NONE_PRE || pre.used[tp as usize] as usize + REC_MAX > PB {
                    let p = pre.used.len();
                    if p >= max_pre_pages {
                        return None;
                    }
                    pre.used.push(0);
                    pre.next.push(NONE_PRE);
                    if tp == NONE_PRE {
                        head[part] = p as u32;
                    } else {
                        pre.next[tp as usize] = p as u32;
                    }
                    tail[part] = p as u32;
                    tp = p as u32;
                }
                let base = tp as usize * PB + pre.used[tp as usize] as usize;
                let rec = &mut pre.bytes[base..base + REC_MAX];
                let codes_all = &batch[lane][..len];
                let mut d = 3usize;
                let mut nl = 0usize;
                let mut g = 0usize;
                while g + 16 <= len {
                    let codes: &[u16; 16] = codes_all[g..g + 16].try_into().unwrap();
                    let mut mk = 0u32;
                    for i in 0..16 {
                        low[i] = codes[i] as u8;
                        mk |= u32::from(codes[i] >= 256) << i;
                    }
                    let mut prev = 0;
                    while mk != 0 {
                        let i = mk.trailing_zeros() as usize;
                        rec[d..d + INLINE].copy_from_slice(&low[prev..prev + INLINE]);
                        d += i - prev;
                        let w = usize::from(codes[i]);
                        let l = widths[w];
                        if l == LONG {
                            longs[nl] = ((d - 3) as u16, w as u16);
                            nl += 1;
                        } else {
                            rec[d..d + INLINE].copy_from_slice(&slots[w]);
                            d += usize::from(l);
                        }
                        prev = i + 1;
                        mk &= mk - 1;
                    }
                    if prev < 16 {
                        rec[d..d + INLINE].copy_from_slice(&low[prev..prev + INLINE]);
                        d += 16 - prev;
                    }
                    g += 16;
                }
                for &c in &codes_all[g..] {
                    let w = usize::from(c);
                    let l = widths[w];
                    if l == LONG {
                        longs[nl] = ((d - 3) as u16, w as u16);
                        nl += 1;
                    } else {
                        rec[d..d + INLINE].copy_from_slice(&slots[w]);
                        d += usize::from(l);
                    }
                }
                let nb = d - 3;
                rec[0..2].copy_from_slice(&(nb as u16).to_le_bytes());
                rec[2] = nl as u8;
                for (k, &(off, code)) in longs[..nl].iter().enumerate() {
                    rec[d + 4 * k..d + 4 * k + 2].copy_from_slice(&off.to_le_bytes());
                    rec[d + 4 * k + 2..d + 4 * k + 4].copy_from_slice(&code.to_le_bytes());
                }
                pre.used[tp as usize] += (d + 4 * nl) as u32;

                if done {
                    let x = (state[lane] & mask) as usize;
                    let offset = (x + m - root as usize) % m;
                    let id = (offset * N).div_ceil(m);
                    if id >= N || id * m / N != offset {
                        return None;
                    }
                    follower[part] = id;
                    complete += 1;
                    if next < N {
                        owner[lane] = next;
                        state[lane] = initial[next];
                        next += 1;
                    } else {
                        owner[lane] = N;
                    }
                }
            }
        }
        if taken != m {
            return None;
        }
        let path = trace_cycle(&follower)?;
        pre.order.extend(path.iter().map(|&s| head[s]));
        Some(())
    }
}
'''

PROG_FIELDS_OLD = "    long: Vec<u8>,\n    key: u64,\n}\n"
PROG_FIELDS_NEW = "    long: Vec<u8>,\n    key: u64,\n    pre: super::Pre,\n    pre_ok: bool,\n}\n"

CAPTURE_OLD = "            self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;\n            if xmode == 1 {\n                let mut lin"
CAPTURE_NEW = """            if xmode == 0 {
                // m1chase: pre-spell while chasing (no u16 tape); bound the record pages
                let bound = (end + m / 2) + (end + m / 2) / 4 + (N + 16) * super::PB;
                let max_pre = bound / super::PB + N + 16;
                self.pre_ok = false;
                self.arena.chase_pre(
                    &mut o.edges[..m], root, bits, stop, &o.inline16, &o.lens, &mut self.pre, max_pre,
                )?;
                self.pre_ok = true;
            } else {
                self.pre_ok = false;
            self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;
            }
            if xmode == 1 {
                let mut lin"""

FINISH_OLD = "        let r = self.emit(scratch, dst, kernels);\n        if xmode == 1 {\n            // span form"
FINISH_NEW = """        if xmode == 0 && self.pre_ok {
            crate::xdig::C[4].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return self.emit_pre(dst, kernels);
        }
        let r = self.emit(scratch, dst, kernels);
        if xmode == 1 {
            // span form"""

EMIT_PRE = r'''
    /// m1chase finish: segments in cycle order, records in page order; spans, then LONG words
    #[inline(never)]
    fn emit_pre(&self, dst: &mut [u8], k: Kernels) -> Option<u32> {
        let pre = &self.pre;
        let (mut d, mut at, mut sum) = (0usize, 0usize, !0u32);
        for &h in &pre.order {
            let mut p = h;
            while p != u32::MAX {
                let page = pre.bytes.get(p as usize * super::PB..(p as usize + 1) * super::PB)?;
                let used = *pre.used.get(p as usize)? as usize;
                let mut r = 0usize;
                while r < used {
                    let nb = usize::from(u16::from_le_bytes([page[r], page[r + 1]]));
                    let nl = usize::from(page[r + 2]);
                    let b0 = r + 3;
                    let l0 = b0 + nb;
                    let mut from = 0usize;
                    for j in 0..nl {
                        let e = page.get(l0 + 4 * j..l0 + 4 * j + 4)?;
                        let off = usize::from(u16::from_le_bytes([e[0], e[1]]));
                        let w = usize::from(u16::from_le_bytes([e[2], e[3]]));
                        let span = off.checked_sub(from)?;
                        dst.get_mut(d..d + span)?.copy_from_slice(page.get(b0 + from..b0 + off)?);
                        d += span;
                        from = off;
                        let word = long_word(self.slots.get(w)?, &self.long);
                        dst.get_mut(d..d + word.len())?.copy_from_slice(word);
                        d += word.len();
                    }
                    let span = nb.checked_sub(from)?;
                    dst.get_mut(d..d + span)?.copy_from_slice(page.get(b0 + from..b0 + nb)?);
                    d += span;
                    r = l0 + 4 * nl;
                    if d - at >= TILE {
                        sum = crc::update_with(sum, &dst[at..d], k);
                        at = d;
                    }
                }
                p = *pre.next.get(p as usize)?;
            }
        }
        sum = crc::update_with(sum, &dst[at..d], k);
        (d == self.len).then_some(!sum)
    }

'''
