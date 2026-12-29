#[inline(always)]
fn literals(dst: &mut [u8], at: usize, raw: &[u8; 48], first: usize, k: usize) -> Option<usize> {
    if let Some(to) = dst.get_mut(at..at + 16) {
        to.copy_from_slice(&raw[first..first + 16]);
    } else {
        dst.get_mut(at..at + k)?
            .copy_from_slice(&raw[first..first + k]);
    }
    Some(at + k)
}
#[inline(never)]
pub(super) fn spell(
    page: &[u8],
    mut words: usize,
    dst: &mut [u8],
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
) -> Option<usize> {
    let mut at = 0;
    for q in page.chunks_exact(48) {
        let raw: &[u8; 48] = q.try_into().unwrap();
        for half in 0..2 {
            if words == 0 {
                return Some(at);
            }
            let n = words.min(16);
            words -= n;
            let offset = half * 16;
            let i = 32 + 8 * half;
            let tags = u64::from_le_bytes(raw[i..i + 8].try_into().unwrap());
            const LOW: u64 = 0x7777_7777_7777_7777;
            // Top bit is set iff at least one of the four bits was set.
            // Low three plus seven cannot carry into the next nibble.
            let mut mask = (((tags & LOW) + LOW) | tags) & !LOW & (u64::MAX >> (4 * (16 - n)));
            let mut prev = 0;
            while mask != 0 {
                let bit = mask.trailing_zeros() as usize;
                let pos = bit >> 2;
                mask &= mask - 1;
                at = literals(dst, at, raw, offset + prev, pos - prev)?;
                let id = (raw[offset + pos] as usize) | (((tags >> (bit - 3)) as usize & 15) << 8);
                let l = widths[id];
                let slot = &slots[id];
                if l == LONG {
                    let data = long_word(slot, long);
                    super::copy_long_slice(dst.get_mut(at..at + data.len())?, data);
                    at += data.len();
                } else {
                    let k = l as usize;
                    if let Some(to) = dst.get_mut(at..at + 16) {
                        to.copy_from_slice(slot);
                    } else {
                        dst.get_mut(at..at + k)?.copy_from_slice(&slot[..k]);
                    }
                    at += k;
                }
                prev = pos + 1;
            }
            at = literals(dst, at, raw, offset + prev, n - prev)?;
        }
    }
    (words == 0).then_some(at)
}
