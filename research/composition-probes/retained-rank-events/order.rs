#[derive(Default)]
pub(crate) struct Ordinals {
    pub events: Vec<u32>,
    pub sums: Vec<u32>,
}

impl Ordinals {
    pub(crate) fn admitted(&self, n: usize, p: u32) -> bool {
        if n == 0 || n > 900_000 || p as usize >= n {
            return false;
        }
        // The same outright gate as the gap producer. In the narrow
        // uncertain band reconstruct the original count exactly.
        let len = self.events.len();
        let retained: usize = self.sums.iter().map(|v| (v >> 12) as usize).sum();
        if 2 * retained + 34 * 256 > n || len * 100 >= n * 21 {
            return false;
        }
        if len * 64 >= n && (len + n / 127) * 10 < n {
            return true;
        }
        let mut records = len;
        let mut strips = 0;
        for &r in &self.events {
            if r >= 0xf0000000 {
                let w = ((r >> 8) & 0xfffff) as usize;
                records += (w - 1) / 127;
                strips += 1;
            }
        }
        crate::open::OpenCells::cap(records, n, p)
            .is_some_and(|cap| retained + 1 <= cap.m as usize && strips + 1 <= cap.strips)
    }
}

pub(crate) fn ordinal_front(
    b: &crate::block::CompactSymbols,
    f: &mut Runs,
    k: Kernels,
) -> Option<usize> {
    #[cfg(target_arch = "x86_64")]
    if front_fast(k)
        && b.syms.pos256.is_empty()
        && b.max_len <= 900_000
        && b.syms.bytes.len() <= 900_000
        && (2..=257).contains(&b.eob)
        && u16::from(b.syms.bytes.iter().copied().max().unwrap_or(0)) < b.eob
    {
        let mut seen = [false; 256];
        for &v in &b.seq_to_unseq[..usize::from(b.eob - 1)] {
            if std::mem::replace(&mut seen[v as usize], true) {
                return None;
            }
        }
        // SAFETY: all target features as for front_avx2_u8, no escaped
        // literals and both explicit size bounds above. The original
        // MTF, bitmap words, trailing padding and symbol span checks stay.
        let n = unsafe { ordinal_avx2(b, &b.syms.bytes, f) }?;
        if f.ord.admitted(n, b.orig_ptr) {
            return Some(n);
        }
    }
    None
}
