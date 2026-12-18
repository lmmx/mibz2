const PROJECTED_PAGE: usize = PAGE_CODES * 3 / 2;

#[inline(always)]
fn project_quantum(dst: &mut [u8], words: &[u16; QUANTUM]) {
    // The final quantum may contain STOP after its live prefix. Those
    // digits are ignored on expansion by the certified segment length.
    let dst: &mut [u8; 48] = dst.try_into().unwrap();
    for g in 0..2 {
        for i in 0..16 {
            dst[g * 24 + i] = words[g * 16 + i] as u8;
        }
        for i in 0..8 {
            let k = g * 16 + 2 * i;
            let even = (words[k] >> 8) & 15;
            let odd = words[k + 1] >> 8;
            dst[g * 24 + 16 + i] = (even | (odd << 4)) as u8;
        }
    }
}

#[inline(never)]
fn expand<const PACKED: bool>(
    dst: &mut [u8],
    mut d: usize,
    book: &[u8],
    raw: &[u8],
    packed: &[u32],
    count: usize,
) -> Option<usize> {
    let mut low = [0u8; 32];
    for g in 0..count.div_ceil(16) {
        let mut digits = if PACKED {
            let words: &[u32; 6] = packed[6 * g..6 * g + 6].try_into().unwrap();
            for i in 0..4 {
                low[4 * i..4 * i + 4].copy_from_slice(&words[i].to_le_bytes());
            }
            u64::from(words[4]) | (u64::from(words[5]) << 32)
        } else {
            let bytes = &raw[g * 24..g * 24 + 24];
            low[..16].copy_from_slice(&bytes[..16]);
            u64::from_le_bytes(bytes[16..24].try_into().unwrap())
        };
        let take = (count - g * 16).min(16);
        if take < 16 {
            digits &= (1u64 << (4 * take)) - 1;
        }
        dst.get_mut(d..d + 16)?.copy_from_slice(&low[..16]);
        // Fold nonzero digits onto their own low bits without allowing
        // a higher digit to contaminate the tested low bit of its neighbor.
        let pairs = digits | (digits >> 1);
        let mut mask = (pairs | (pairs >> 2)) & 0x1111_1111_1111_1111;
        while mask != 0 {
            let shift = mask.trailing_zeros();
            mask &= mask - 1;
            let k = (shift / 4) as usize;
            let code = (((digits >> shift) & 15) as u16) << 8 | u16::from(low[k]);
            let (p, len) = locate(book, code);
            let at = d + k;
            let end = at + len;
            if end + INLINE > dst.len() {
                return None;
            }
            if len <= 64 && at + 64 <= dst.len() {
                dst[at..at + 64].copy_from_slice(&book[p..p + 64]);
            } else {
                dst[at..end].copy_from_slice(&book[p..p + len]);
            }
            dst[end..end + INLINE].copy_from_slice(&low[k + 1..k + 1 + INLINE]);
            d += len - 1;
        }
        d += take;
    }
    Some(d)
}
