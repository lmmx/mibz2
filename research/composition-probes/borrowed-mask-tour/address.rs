
// The code addresses the first unit of a self-delimiting string. Physical
// neighbours supply the overwrite padding, except at the end of the arena.
pub(super) const UNIT: usize = 16;
const PAD: usize = 32;

#[inline]
pub(super) fn record(pool: &mut Vec<u8>, body: &[u8], last: u8, ceiling: usize) -> Option<u32> {
    let p = pool.len();
    let len = body.len() + 1;
    let hdr = if len < 255 { 1 } else { 5 };
    let stop = (p + hdr + len).next_multiple_of(UNIT);
    if stop > ceiling { return None; }
    pool.resize(stop, 0);
    pool[p] = len.min(255) as u8;
    if hdr == 5 {
        pool[p+1..p+5].copy_from_slice(&(len as u32).to_le_bytes());
    }
    pool[p+hdr..p+hdr+body.len()].copy_from_slice(body);
    pool[p+hdr+body.len()] = last;
    Some((p / UNIT) as u32)
}

#[inline]
fn range(pool: &[u8], code: usize) -> (usize, usize) {
    let p = code * UNIT;
    if pool[p] == 255 {
        (p+5, u32::from_le_bytes(pool[p+1..p+5].try_into().unwrap()) as usize)
    } else {
        (p+1, pool[p] as usize)
    }
}

// Only an unsuccessful tour needs the old walk's dictionary. Rebuild
// exactly the named entries, never padding, before the fallback walk.
pub(super) fn restore(slots: &mut Vec<[u8; INLINE]>, widths: &mut [u8], pool: &[u8]) {
    slots.resize(widths.len(), [0; INLINE]);
    let mut i = 0;
    while i < widths.len() {
        let (p, len) = range(pool, i);
        if len <= INLINE {
            slots[i][..len].copy_from_slice(&pool[p..p+len]);
            widths[i] = len as u8;
        } else {
            slots[i] = super::long_slot(p as u32, (p+len) as u32);
            widths[i] = LONG;
        }
        i = (p+len).div_ceil(UNIT);
    }
}

#[inline(always)]
fn transfer(code: usize, pool: &[u8], out: &mut [u8], d: usize, top: usize) -> Option<usize> {
    let p = code * UNIT;
    let rec = &pool[p..p+1+PAD];
    let count = rec[0] as usize;
    if count <= PAD && d + PAD <= top {
        out[d..d+PAD].copy_from_slice(&rec[1..]);
        return Some(d + count);
    }
    let (start, len) = range(pool, code);
    if d + len > top { return None; }
    out[d..d+len].copy_from_slice(&pool[start..start+len]);
    Some(d+len)
}

impl Arena {
    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    fn address_spell(
        &self, path: &[usize; N], heads: &[u16; N], tails: &[u16; N],
        lengths: &[u16; N], top: usize, pool: &[u8], n: usize,
        out: &mut Vec<u8>, edges: &mut [u32],
    ) -> bool {
        let mut d = 0;
        let mut buf = [0u16; PAGE_CODES];
        for (idx,&seg) in path.iter().enumerate() {
            let mut page = heads[seg];
            while page != NONE_PAGE {
                let count = if page == tails[seg] { lengths[seg] as usize } else { PAGE_CODES };
                let next = self.next_page[page as usize];
                let base = page_start(n, page, U16_PAGE_BYTES);
                read_u16_page256(&out[base..base+U16_PAGE_BYTES], &mut buf);
                for (i,&word) in buf[..count].iter().enumerate() {
                    if let Some(end) = transfer(word as usize, pool, out, d, top) {
                        d = end;
                    } else {
                        let left = self.evacuate_to_edges(&buf[i..count], path, idx, next, heads, tails, lengths, n, out, edges);
                        for &code in &edges[..left] {
                            if let Some(end) = transfer(code as usize, pool, out, d, n) {
                                d = end;
                            } else {
                                let (s,_) = range(pool, code as usize);
                                out[d..n].copy_from_slice(&pool[s..s+n-d]);
                                return finish(n,n,out);
                            }
                        }
                        return finish(d,n,out);
                    }
                }
                page = next;
            }
        }
        finish(d,n,out)
    }
}
