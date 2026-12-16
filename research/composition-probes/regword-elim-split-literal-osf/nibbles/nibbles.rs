//! Fixed-size pages of literal projections and executable high nibbles.
//! This module is appended to the shipped phase-one anchor traversal by stage.py.
//! No layout assumptions on Vec<u8> or Vec<u32> are needed.
const Q_BYTES: usize = QUANTUM + QUANTUM / 2;
const WORDS: usize = U16_PAGE_BYTES / 4;

#[inline(always)]
fn store(batch: &[u16; QUANTUM], bytes: &mut [u8; Q_BYTES]) {
    for i in 0..QUANTUM {
        bytes[i] = batch[i] as u8;
    }
    for i in 0..QUANTUM / 2 {
        // The caller has bounded every code to 12 bits and zeroed any tail.
        bytes[QUANTUM + i] =
            (batch[2 * i] >> 8) as u8 | ((batch[2 * i + 1] >> 4) as u8 & 0xf0);
    }
}

struct Dictionary<'a> {
    slots: &'a [[u8; INLINE]],
    widths: &'a [u8],
    long: &'a [u8],
}

impl Dictionary<'_> {
    /// Before evacuation a failure returns the incoming cursor to the caller, which
    /// will replay just this page after moving the remaining tape. The caller does
    /// not count writes from this first attempt. In final mode clamp to n instead.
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
            for start in [0, 16] {
                let mut h = u64::from_le_bytes(q[32 + start / 2..40 + start / 2].try_into().unwrap());
                let low: &[u8; 32] = q[start..start + 32].try_into().unwrap();
                let used = remaining.min(16);
                let mut prev = 0;
                while h != 0 {
                    let shift = h.trailing_zeros() & !3;
                    let i = (shift >> 2) as usize;
                    let tag = (h >> shift) & 15;
                    h ^= tag << shift;
                    let w = (tag as usize) * 256 + usize::from(low[i]);
                    let len = self.widths[w];
                    let slot = &self.slots[w];
                    // Copy the run in one fixed transfer. Up to 16 speculative
                    // bytes are overwritten by subsequent commands or truncated.
                    dst.get_mut(d..d + 16)?.copy_from_slice(&low[prev..prev + 16]);
                    d += i - prev;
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
                    dst.get_mut(d..d + 16)?.copy_from_slice(&low[prev..prev + 16]);
                    d += used - prev;
                    if FINAL && d >= n {
                        return Some(n);
                    }
                }
                remaining -= used;
                if remaining == 0 {
                    return Some(d);
                }
            }
        }
        Some(d)
    }
}

impl Arena {
    /// Only unread pages move. Keep page ids and use them as direct addresses
    /// in dead links. The admission bound proves every whole page fits.
    #[cold]
    #[inline(never)]
    fn evacuate(
        &self,
        first_page: u16,
        later: &[usize],
        head: &[u16; N],
        n: usize,
        out: &[u8],
        links: &mut [u32],
    ) {
        for mut p in std::iter::once(first_page).chain(later.iter().map(|&seg| head[seg])) {
            while p != NONE_PAGE {
                let pos = page_start(n, p, U16_PAGE_BYTES);
                let offset = usize::from(p) * WORDS;
                let words: &mut [u32; WORDS] = (&mut links[offset..offset + WORDS]).try_into().unwrap();
                let page: &[u8; U16_PAGE_BYTES] = out[pos..pos + U16_PAGE_BYTES].try_into().unwrap();
                for (word, bytes) in words.iter_mut().zip(page.chunks_exact(4)) {
                    *word = u32::from_le_bytes(bytes.try_into().unwrap());
                }
                p = self.next_page[usize::from(p)];
            }
        }
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_nibbles(
        &self,
        path: &[usize; N],
        head: &[u16; N],
        tail: &[u16; N],
        lengths: &[u16; N],
        safe_top: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
        links: &mut [u32],
    ) -> bool {
        let dict = Dictionary { slots, widths, long };
        let mut d = 0;
        let mut evacuated = false;
        for (idx, &seg) in path.iter().enumerate() {
            let mut p = head[seg];
            while p != NONE_PAGE {
                let count = if p == tail[seg] { usize::from(lengths[seg]) } else { PAGE_CODES };
                if !evacuated {
                    let offset = page_start(n, p, U16_PAGE_BYTES) - safe_top;
                    let (dst, pages) = out.split_at_mut(safe_top);
                    let page = pages[offset..offset + U16_PAGE_BYTES].try_into().unwrap();
                    if let Some(end) = dict.write_page::<false>(page, count, dst, d, n) {
                        d = end;
                        p = self.next_page[usize::from(p)];
                        continue;
                    }
                    self.evacuate(p, &path[idx + 1..], head, n, out, links);
                    evacuated = true;
                }
                let mut page = [0u8; U16_PAGE_BYTES];
                let offset = usize::from(p) * WORDS;
                for (chunk, &word) in page.chunks_exact_mut(4).zip(&links[offset..offset + WORDS]) {
                    chunk.copy_from_slice(&word.to_le_bytes());
                }
                // Before each transfer d < n. All fixed writes <= 16 bytes fit
                // the caller's n+16, and long words are clamped to n.
                d = dict.write_page::<true>(&page, count, out, d, n).unwrap();
                if d == n {
                    return finish(n, n, out);
                }
                p = self.next_page[usize::from(p)];
            }
        }
        finish(d, n, out)
    }
}
