#[forbid(unsafe_code)]
mod checked {
    use super::*;
    // Checked-access transcription of the pinned Cells induction. No new unsafe code.
    fn get32(b: &[u8], p: usize) -> u32 {
        u32::from_ne_bytes(b[p..p + 4].try_into().unwrap())
    }
    fn get64(b: &[u8], p: usize) -> u64 {
        u64::from_ne_bytes(b[p..p + 8].try_into().unwrap())
    }
    fn put32(b: &mut [u8], p: usize, v: u32) {
        b[p..p + 4].copy_from_slice(&v.to_ne_bytes());
    }
    fn put64(b: &mut [u8], p: usize, v: u64) {
        b[p..p + 8].copy_from_slice(&v.to_ne_bytes());
    }
    fn cp16(b: &mut [u8], dst: usize, src: usize) {
        let value: [u8; 16] = b[src..src + 16].try_into().unwrap();
        b[dst..dst + 16].copy_from_slice(&value);
    }
    impl Kernel {
        #[inline(never)]
        pub(super) fn selected_cells<const SELECT: bool>(
            &mut self,
            ops: &mut [u64; 2],
        ) -> (u32, u32, u64) {
            const M: u64 = 0xFFFF_FFFF;
            let rr = self.letters;
            let lay = self.lay;
            assert!(
                rr >= 1 && self.buf.len() >= lay.rules + 80,
                "`slots` has not run"
            );
            let buffer_len = self.buf.len();
            let base = &mut self.buf[..];
            // SAFETY: `slots` sized every region for n cells; a slot's offset is a letter's
            // slot or a fresh one below the region's end; a word's offset is in the arena or
            // the rules, with 16 bytes after it inside the buffer.
            {
                let mut top = lay.arena + BYTES as usize + 256 + 16;
                let mut rp = lay.rules;
                // fresh slots: one a cell at most, on each side
                let (ft0, fb0) = (lay.tops + rr * SLOT, lay.bots + rr * SLOT);
                let (mut ft, mut fb) = (ft0, fb0);
                // the times both letters were read whole: once at the start, once after each
                // cell that ended both, once after each closed letter left behind
                let (mut whole, mut dropped) = (0u64, 0u64);
                // the slot before each letter in its order; what is left of the letter; its
                // (length, word); the slot the next cell cut from it takes in the other order
                let (mut na, mut nb);
                let (mut ra, mut rb);
                let (mut aw, mut bw);
                let (mut bs, mut ts);
                let (mut sa, mut sb) = (ft0 - SLOT, fb0 - SLOT);
                // the letter `FAR` slots on in an order, as memory has it now: its slot in
                // the other order is where its cells will be written, and its word is read then
                // (what is read there may be a slot not yet written: the address is only hinted)
                macro_rules! ahead {
                    ($s:expr) => {{
                        let far = $s - FAR * SLOT;
                        prefetch(base.as_ptr().wrapping_add(get32(base, far + 16) as usize));
                        prefetch(base.as_ptr().wrapping_add(get32(base, far + 12) as usize));
                    }};
                }
                'fresh: loop {
                    // both letters whole
                    na = get32(base, sa) as usize;
                    ra = get32(base, sa + 4) as u64;
                    aw = get64(base, sa + 8);
                    bs = get64(base, sa + 16) as usize;
                    nb = get32(base, sb) as usize;
                    rb = get32(base, sb + 4) as u64;
                    bw = get64(base, sb + 8);
                    ts = get64(base, sb + 16) as usize;
                    whole += 1;
                    ahead!(sa);
                    ahead!(sb);
                    if bs == sb {
                        // one letter, last in both orders: its points' cycles are closed
                        if aw as u32 & MARK != 0 {
                            // the four regions' ends: unchecked above, and valgrind cannot see
                            // a write from one region into the next inside the one allocation
                            debug_assert!(
                                ft <= lay.bots
                                    && fb <= lay.arena
                                    && top + 32 <= lay.rules
                                    && rp + 16 <= buffer_len
                            );
                            self.rule_end = rp;
                            let cells = (whole.max(1 + dropped) - 1 - dropped)
                                + ((ft - ft0) / SLOT) as u64
                                + ((fb - fb0) / SLOT) as u64;
                            return ((aw >> 32) as u32, aw as u32, cells);
                        }
                        dropped += 1;
                        (sa, sb) = (na, nb);
                        continue 'fresh;
                    }
                    loop {
                        // the cell's word, A's then B's: as bytes, and as a rule; one is kept
                        let (la, lb) = (aw & M, bw & M);
                        let len = la + lb;
                        let small = len <= SMALL as u64;
                        ops[usize::from(!small)] += 1;
                        if !SELECT || small {
                            cp16(base, top, (aw >> 32) as usize);
                            cp16(base, top + la.min(16) as usize, (bw >> 32) as usize);
                        }
                        if !SELECT || !small {
                            put64(base, rp, aw);
                            put64(base, rp + 8, bw);
                        }
                        let word = if small { top } else { rp };
                        top += if small { len as usize } else { 0 };
                        rp += if small { 0 } else { 16 };
                        let cw = len | (word as u64) << 32;
                        if ra == rb {
                            // both letters end: the cell is the last cut from each
                            put32(base, ts + 4, ra as u32);
                            put64(base, ts + 8, cw);
                            put64(base, ts + 16, bs as u64);
                            put32(base, bs + 4, ra as u32);
                            put64(base, bs + 8, cw);
                            put64(base, bs + 16, ts as u64);
                            (sa, sb) = (na, nb);
                            continue 'fresh;
                        } else if ra > rb {
                            // B ends; A goes on, and its next cell is promised a fresh slot
                            put32(base, ts + 4, rb as u32);
                            put64(base, ts + 8, cw);
                            put64(base, ts + 16, bs as u64);
                            let previous = get32(base, bs);
                            put32(base, fb, previous);
                            put32(base, bs, fb as u32);
                            put32(base, bs + 4, rb as u32);
                            put64(base, bs + 8, cw);
                            put64(base, bs + 16, ts as u64);
                            bs = fb;
                            fb += SLOT;
                            ra -= rb;
                            // (read after the cell is written: it may be that cell)
                            let s = nb;
                            ahead!(s);
                            nb = get32(base, s) as usize;
                            rb = get32(base, s + 4) as u64;
                            bw = get64(base, s + 8);
                            ts = get64(base, s + 16) as usize;
                        } else {
                            // A ends; B goes on
                            put32(base, bs + 4, ra as u32);
                            put64(base, bs + 8, cw);
                            put64(base, bs + 16, ts as u64);
                            let previous = get32(base, ts);
                            put32(base, ft, previous);
                            put32(base, ts, ft as u32);
                            put32(base, ts + 4, ra as u32);
                            put64(base, ts + 8, cw);
                            put64(base, ts + 16, bs as u64);
                            ts = ft;
                            ft += SLOT;
                            rb -= ra;
                            let s = na;
                            ahead!(s);
                            na = get32(base, s) as usize;
                            ra = get32(base, s + 4) as u64;
                            aw = get64(base, s + 8);
                            bs = get64(base, s + 16) as usize;
                        }
                    }
                }
            }
        }
    }
}
