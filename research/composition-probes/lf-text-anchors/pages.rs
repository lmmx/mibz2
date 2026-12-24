// Oracle only. Build *after* the dictionary is edited, outside timing.
impl Program {
    fn supply(&self, o: &Kernel, m: usize, root: u32, bits: u32, end: usize) -> Option<()> {
        let mut v = Vec::new();
        let mut row = root;
        let mut d = 0usize;
        for i in 0..m {
            if i % PAGE_CODES == 0 {
                v.push((row, d as u32));
            }
            let e = *o.edges.get(row as usize)?;
            let c = (e >> bits) as usize;
            let len = *o.lens.get(c)?;
            d += if len == super::LONG {
                super::super::long_word(&o.inline16[c], &o.spelling).len()
            } else {
                len as usize
            };
            row = e & ((1 << bits) - 1);
        }
        // Oracle for blocks with a single retained cycle only. Require
        // exactly the marked tour, including its edited mass.
        if d != end || row != root {
            return None;
        }
        crate::jump::POSITIONS
            .lock()
            .unwrap()
            .insert(crate::jump::KEY.get(), std::sync::Arc::new(v));
        crate::jump::hit();
        Some(())
    }
    #[inline(never)]
    fn independent(&self, v: &[(u32, u32)], dst: &mut [u8], k: Kernels) -> Option<u32> {
        const LANES: usize = 12;
        let mask = (1u32 << self.bits) - 1;
        let mut sum = !0;
        let mut at = 0;
        let mut end = 0;
        for (g, group) in v.chunks(LANES).enumerate() {
            let mut page = [[0u8; 2 * PAGE_CODES]; LANES];
            let mut state = [0; LANES];
            for (i, &(row, _)) in group.iter().enumerate() {
                state[i] = row;
            }
            for j in 0..PAGE_CODES {
                for i in 0..LANES {
                    let e = *self.links.get(state[i] as usize)?;
                    let bytes = ((e >> self.bits) as u16).to_le_bytes();
                    page[i][2 * j] = bytes[0];
                    page[i][2 * j + 1] = bytes[1];
                    state[i] = e & mask;
                }
            }
            for (i, &(_, offset)) in group.iter().enumerate() {
                let id = g * LANES + i;
                let count = (self.count - id * PAGE_CODES).min(PAGE_CODES);
                if offset as usize != end {
                    return None;
                }
                // A group is one independently writable segment. The final
                // page cannot overwrite the next segment.
                let limit = v.get((g + 1) * LANES).map_or(dst.len(), |x| x.1 as usize);
                end += super::spell_program_page(
                    &page[i][..count * 2],
                    dst.get_mut(offset as usize..limit)?,
                    &self.slots,
                    &self.widths,
                    &self.long,
                    k.avx2,
                )?;
                if end - at >= TILE {
                    sum = crc::update_with(sum, &dst[at..end], k);
                    at = end;
                }
            }
        }
        if end != dst.len() {
            return None;
        }
        Some(!crc::update_with(sum, &dst[at..end], k))
    }
}
