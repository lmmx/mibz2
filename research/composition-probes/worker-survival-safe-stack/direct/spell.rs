/// Input pages are independent of record layout. Before crossing the
/// unread tape we may roll a partial page back to its first output byte.
/// Afterwards the complete tape resides in dead links, two codes per word.
impl Arena {
    pub(super) fn walk_addresses(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        book: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) {
        if self.try_walk_out_u16_v2::<false, true>(links, root, bits, &[], &[], book, n, out) {
            return;
        }
        // Off-cycle ranks, short periods, or insufficient space for pages.
        // The same bounded marked walk and repetition as open::emit.
        out.resize(n + INLINE, 0);
        let mut d = 0;
        let mask = (1 << bits) - 1;
        let mut j = root;
        for _ in 0..links.len() {
            let edge = links[j as usize];
            let c = (edge >> bits) as u16;
            j = edge & mask;
            if c < 256 {
                out[d] = c as u8;
                d += 1;
            } else {
                let (p, len) = locate(book, c);
                let take = len.min(n - d);
                out[d..d + take].copy_from_slice(&book[p..p + take]);
                d += take;
            }
            if j == root || d == n {
                break;
            }
        }
        finish(d, n, out);
    }

    #[allow(clippy::too_many_arguments)]
    fn spell_addresses(
        &self,
        path: &[usize; N],
        head: &[u16; N],
        tail: &[u16; N],
        tail_len: &[u16; N],
        top: usize,
        book: &[u8],
        n: usize,
        out: &mut Vec<u8>,
        links: &mut [u32],
    ) {
        let mut d = 0;
        let mut moved = false;
        for &seg in path {
            let mut p = head[seg];
            while p != NONE_PAGE {
                let count = if p == tail[seg] {
                    usize::from(tail_len[seg])
                } else {
                    PAGE_CODES
                };
                let base = page_start(n, p, U16_PAGE_BYTES);
                p = self.next_page[usize::from(p)];
                if !moved {
                    let (front, tape) = out.split_at_mut(top);
                    let page = &tape[base - top..base - top + U16_PAGE_BYTES];
                    if let Some(next) = expand::<false>(front, d, book, page, &[], count) {
                        d = next;
                        continue;
                    }
                    // Transactional page retry. At most m/256+98 pages,
                    // i.e. at most m/2+12544 u32s for m >= 65536.
                    assert!((n - top) / 4 <= links.len());
                    for (w, b) in links.iter_mut().zip(out[top..n].chunks_exact(4)) {
                        *w = u32::from_le_bytes(b.try_into().unwrap());
                    }
                    moved = true;
                }
                let start = (base - top) / 4;
                d = expand::<true>(
                    &mut out[..n + INLINE],
                    d,
                    book,
                    &[],
                    &links[start..start + U16_PAGE_BYTES / 4],
                    count,
                )
                .expect("certified tape expands to n bytes with INLINE slop");
            }
        }
        assert_eq!(d, n);
        out.truncate(d);
    }
}

#[inline(always)]
fn locate(book: &[u8], code: u16) -> (usize, usize) {
    let at = usize::from(code - 256) * 8;
    let len = u16::from_le_bytes(book[at..at + 2].try_into().unwrap());
    (at + 2, 1 + usize::from(len))
}

#[inline(always)]
fn read_code<const PACKED: bool>(raw: &[u8], packed: &[u32], i: usize) -> u16 {
    if PACKED {
        (packed[i / 2] >> ((i & 1) * 16)) as u16
    } else {
        u16::from_le_bytes(raw[2 * i..2 * i + 2].try_into().unwrap())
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
    for group in 0..count / 16 {
        let mut code = [0u16; 16];
        let mut mask = 0u32;
        for k in 0..16 {
            let c = read_code::<PACKED>(raw, packed, group * 16 + k);
            code[k] = c;
            low[k] = c as u8;
            mask |= u32::from(c >= 256) << k;
        }
        // First write all 16 literal projections. For each escaping
        // address, overwrite it and restore all later literals at once.
        dst.get_mut(d..d + 16)?.copy_from_slice(&low[..16]);
        while mask != 0 {
            let k = mask.trailing_zeros() as usize;
            mask &= mask - 1;
            let (p, len) = locate(book, code[k]);
            let at = d + k;
            let end = at + len;
            if end + INLINE > dst.len() {
                return None;
            }
            if len <= INLINE {
                dst[at..at + INLINE].copy_from_slice(&book[p..p + INLINE]);
            } else {
                dst[at..end].copy_from_slice(&book[p..p + len]);
            }
            dst[end..end + INLINE].copy_from_slice(&low[k + 1..k + 1 + INLINE]);
            d += len - 1;
        }
        d += 16;
    }
    for i in count / 16 * 16..count {
        let c = read_code::<PACKED>(raw, packed, i);
        if c < 256 {
            *dst.get_mut(d)? = c as u8;
            d += 1;
        } else {
            let (p, len) = locate(book, c);
            dst.get_mut(d..d + len)?.copy_from_slice(&book[p..p + len]);
            d += len;
        }
    }
    Some(d)
}
