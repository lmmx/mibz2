//! Alternative store and writer for the same 384-byte pages and evacuation.
//! Two interleaved rows of nibbles. Each has a carry-free nonzero circuit.
//! The combined event word handles all 32 positions with one bit-clear chain.
#[inline(always)]
fn store(batch: &[u16; QUANTUM], bytes: &mut [u8; Q_BYTES]) {
    for i in 0..QUANTUM {
        bytes[i] = batch[i] as u8;
    }
    for i in 0..8 {
        let j = 4 * i;
        bytes[32 + i] = (batch[j] >> 8) as u8 | ((batch[j + 2] >> 4) as u8 & 0xf0);
        bytes[40 + i] = (batch[j + 1] >> 8) as u8 | ((batch[j + 3] >> 4) as u8 & 0xf0);
    }
}

#[inline(always)]
fn markers(x: u64) -> u64 {
    const LOW: u64 = 0x7777_7777_7777_7777;
    (x | ((x & LOW) + LOW)) & !LOW
}

impl Dictionary<'_> {
    #[inline(never)]
    fn write_page<const FINAL: bool>(
        &self,
        page: &[u8; U16_PAGE_BYTES],
        count: usize,
        dst: &mut [u8],
        mut d: usize,
        n: usize,
    ) -> Option<usize> {
        let mut remaining = count;
        for q in page.chunks_exact(Q_BYTES).take(count.div_ceil(QUANTUM)) {
            let even = u64::from_le_bytes(q[32..40].try_into().unwrap());
            let odd = u64::from_le_bytes(q[40..48].try_into().unwrap());
            let mut events = (markers(even) >> 2) | markers(odd);
            let used = remaining.min(32);
            let mut prev = 0;
            while events != 0 {
                let i = (events.trailing_zeros() >> 1) as usize;
                events &= events - 1;
                let tag = if i & 1 == 0 { even } else { odd } >> ((i / 2) * 4);
                let w = (tag as usize & 15) * 256 + usize::from(q[i]);
                let len = self.widths[w];
                let slot = &self.slots[w];
                // start <= 31, and a second store can start only at <= 31.
                dst.get_mut(d..d + 16)?.copy_from_slice(&q[prev..prev + 16]);
                let run = i - prev;
                if run > 16 {
                    if FINAL && d + 16 >= n {
                        return Some(n);
                    }
                    dst.get_mut(d + 16..d + 32)?.copy_from_slice(&q[prev + 16..prev + 32]);
                }
                d += run;
                prev = i + 1;
                if FINAL && d >= n {
                    return Some(n);
                }
                if len == LONG {
                    let value = long_word(slot, self.long);
                    let len = if FINAL { value.len().min(n - d) } else { value.len() };
                    dst.get_mut(d..d + len)?.copy_from_slice(&value[..len]);
                    d += len;
                } else {
                    dst.get_mut(d..d + INLINE)?.copy_from_slice(slot);
                    d += usize::from(len);
                }
                if FINAL && d >= n {
                    return Some(n);
                }
            }
            if prev < used {
                dst.get_mut(d..d + 16)?.copy_from_slice(&q[prev..prev + 16]);
                let run = used - prev;
                if run > 16 {
                    if FINAL && d + 16 >= n {
                        return Some(n);
                    }
                    dst.get_mut(d + 16..d + 32)?.copy_from_slice(&q[prev + 16..prev + 32]);
                }
                d += run;
                if FINAL && d >= n {
                    return Some(n);
                }
            }
            remaining -= used;
        }
        Some(d)
    }
}
