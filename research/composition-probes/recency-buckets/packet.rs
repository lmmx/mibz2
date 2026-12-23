#[inline(never)]
pub(crate) fn bucket(
    b: &crate::block::CompactSymbols,
    ll: &mut Vec<u8>,
    counts: &mut [u32; 256],
    _k: Kernels,
) -> Result<usize, ErrorKind> {
    let max = b.max_len;
    ll.clear();
    ll.reserve(max);
    *counts = [0; 256];
    let bytes = &b.syms.bytes;
    let mut q = Queue::init(&b.seq_to_unseq);
    let mut cursor = 0usize;
    let mut n = 0usize;
    let result = (|| {
        let out = &mut ll.spare_capacity_mut()[..max];
        macro_rules! one {
            ($s:expr, $o:expr) => {
                let c = q.shift($s);
                counts[c as usize] += 1;
                $o.write(c);
            };
        }
        for at in b
            .syms
            .pos256
            .iter()
            .map(|&x| Some(x as usize))
            .chain([None])
        {
            let stop = at.unwrap_or(bytes.len());
            if at.is_some() && (stop >= bytes.len() || stop < cursor) {
                return Err(ErrorKind::Internal("unsorted pos256".into()));
            }
            let mut span = &bytes[cursor..stop];
            while !span.is_empty() {
                #[cfg(any(
                    issue = "g",
                    issue = "h",
                    issue = "i",
                    issue = "j",
                    issue = "k",
                    issue = "l",
                    issue = "m",
                    issue = "n"
                ))]
                if q.ticker & 15 == 0 && span.len() >= 16 && n + 16 <= max {
                    let a: &[u8; 16] = span[..16].try_into().unwrap();
                    if a.iter().all(|&x| x > 1) {
                        q.stripe(a, &mut out[n..n + 16], counts);
                        span = &span[16..];
                        n += 16;
                        continue;
                    }
                }
                if cfg!(issue = "f") && span.len() >= 8 && n + 8 <= max {
                    let a: &[u8; 8] = span[..8].try_into().unwrap();
                    let word = u64::from_le_bytes(*a) & 0xfefefefefefefefe;
                    if word.wrapping_sub(0x0101010101010101) & !word & 0x8080808080808080 == 0 {
                        let dst = &mut out[n..n + 8];
                        for j in 0..8 {
                            one!(a[j] - 1, dst[j]);
                        }
                        span = &span[8..];
                        n += 8;
                        continue;
                    }
                }
                let s = span[0];
                if s <= 1 {
                    let (mut run, mut weight) = (0u32, 1u32);
                    while let Some(&sb @ 0..=1) = span.first() {
                        if weight >= MAX_RUN_WEIGHT {
                            return Err(ErrorKind::RunTooLong);
                        }
                        run += (sb as u32 + 1) * weight;
                        weight <<= 1;
                        span = &span[1..];
                    }
                    let next = n + run as usize;
                    if next > max {
                        return Err(ErrorKind::BlockTooLong);
                    }
                    counts[q.head as usize] += run;
                    out[n..next].fill(std::mem::MaybeUninit::new(q.head));
                    n = next;
                } else {
                    if n >= max {
                        return Err(ErrorKind::BlockTooLong);
                    }
                    one!(s - 1, out[n]);
                    n += 1;
                    span = &span[1..];
                }
            }
            if at.is_some() {
                if n >= max {
                    return Err(ErrorKind::BlockTooLong);
                }
                one!(255, out[n]);
                n += 1;
                cursor = stop + 1;
            }
        }
        Ok(n)
    })();
    // SAFETY: n advances only after a successful store or complete
    // fill into out, a subslice of the reserved tail starting at zero.
    // Neither success nor an error path invalidates those first n bytes.
    unsafe {
        ll.set_len(n);
    }
    result
}
