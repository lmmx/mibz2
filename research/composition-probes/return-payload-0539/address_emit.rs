// Within the existing per-block assignment. The low nibble advances even
// in the careful tail and no store can leave the provided destination.
impl Program {
    #[inline(never)]
    fn direct_addresses(&self, mut raw: &[u8], dst: &mut [u8]) -> Option<usize> {
        let book = &self.address;
        let small = book.small.first_chunk::<32784>()?;
        let mut at = 0usize;
        if raw.len() > 512 || raw.len() & 1 != 0 {
            return None;
        }
        if let Some(window) = dst.first_chunk_mut::<8208>() {
            while let Some(bytes) = raw.first_chunk::<2>() {
                let k = usize::from(u16::from_le_bytes(*bytes));
                let n = k & 15;
                if n != 0 {
                    // Since the last extended word, at can have increased by
                    // at most 15*256. Both masks are identities on this path.
                    let from = 2 * (k & 16383);
                    let to = at & 8191;
                    window[to..to + 16].copy_from_slice(&small[from..from + 16]);
                    at += n;
                } else {
                    let [p, q] = *book.ext.get(k >> 4)?;
                    let data = self.long.get(p as usize..q as usize)?;
                    let end = at + data.len();
                    if end > 8191 - 15 * 256 {
                        break;
                    }
                    super::copy_long_slice(&mut window[at..end], data);
                    at = end;
                }
                raw = &raw[2..];
            }
        }
        for bytes in raw.chunks_exact(2) {
            let key = u16::from_le_bytes(bytes.try_into().unwrap());
            let word = book.view(u32::from(key), &self.long);
            let end = at + word.len();
            super::copy_long_slice(dst.get_mut(at..end)?, word);
            at = end;
        }
        Some(at)
    }
}
