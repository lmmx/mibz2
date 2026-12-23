#[inline(never)]
pub(crate) fn measure<const MODE: usize>(
    b: &crate::block::CompactSymbols,
    _known: &[u8],
    ll: &mut Vec<u8>,
    ct: &mut [u32; 256],
    k: Kernels,
) -> Result<usize, ErrorKind> {
    if MODE == 0 {
        return mtf_compact(b, ll, ct, k);
    }
    // SAFETY: main verified AVX2 and BMI2 before entering the measurement.
    unsafe {
        if MODE == 1 {
            buckets::fill(
                &b.seq_to_unseq,
                b.max_len,
                &b.syms.bytes,
                &b.syms.pos256,
                ll,
                ct,
            )
        } else {
            proposal::fill(
                #[cfg(oracle)]
                _known,
                &b.seq_to_unseq,
                b.max_len,
                &b.syms.bytes,
                &b.syms.pos256,
                ll,
                ct,
            )
        }
    }
}
