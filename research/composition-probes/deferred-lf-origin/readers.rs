// Private experiment, opt in only the default column fallback.
impl Segmented {
    pub(crate) fn prepare_late(
        &mut self,
        b: &crate::block::CompactSymbols,
        _ll: &mut Vec<u8>,
        _counts: &mut [u32; 256],
    ) -> Result<usize, crate::ErrorKind> {
        let n = self.late.direct(b)?;
        if b.orig_ptr as usize >= n {
            return Err(crate::ErrorKind::BadOrigPtr);
        }
        Ok(n)
    }

    pub(crate) fn finish_late(&mut self, p: u32, ll: &mut Vec<u8>) {
        pages::paged_walk(&mut self.late, p, ll, &mut self.seg)
    }
}

pub(crate) fn eligible(b: &crate::block::CompactSymbols, k: crate::Kernels) -> bool {
    let a = &b.syms.bytes;
    a.len() >= 131072
        && b.max_len <= 900000
        && k.avx2
        && is_x86_feature_detected!("bmi2")
        && a[..256].iter().filter(|&&x| x >= 33).count() >= 128
}
