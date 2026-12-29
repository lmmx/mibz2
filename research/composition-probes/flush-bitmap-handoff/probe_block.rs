// ---- flush-bitmap-handoff probe (overlay only) ----

/// `SymBuf`, and the front's two bitmaps kept up as its chunks arrive.
#[derive(Default)]
pub(crate) struct FlushBits {
    pub(crate) syms: SymBuf,
    pub(crate) lit: Vec<u64>,
    pub(crate) one: Vec<u64>,
}

impl FlushBits {
    /// The words of every whole 64 symbols not yet classified.
    ///
    /// # Safety
    /// AVX2.
    #[target_feature(enable = "avx2")]
    #[inline(never)]
    unsafe fn classify(&mut self) {
        use std::arch::x86_64::*;
        let (from, to) = (self.lit.len(), self.syms.bytes.len() / 64);
        self.lit.reserve(to - from + 3);
        self.one.reserve(to - from + 3);
        let (v0, v1) = (_mm256_setzero_si256(), _mm256_set1_epi8(1));
        // SAFETY: words `from..to` are reserved above, and word `w` reads symbols
        // `64 w..64 w + 64`, at most `64 * to <= bytes.len()`
        unsafe {
            let (lit, one, s) = (self.lit.as_mut_ptr(), self.one.as_mut_ptr(), self.syms.bytes.as_ptr());
            for w in from..to {
                let x0 = _mm256_loadu_si256(s.add(64 * w).cast());
                let x1 = _mm256_loadu_si256(s.add(64 * w + 32).cast());
                let bits = |a, b| {
                    u64::from(_mm256_movemask_epi8(a) as u32)
                        | u64::from(_mm256_movemask_epi8(b) as u32) << 32
                };
                *lit.add(w) = !bits(
                    _mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x0), v0),
                    _mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x1), v0),
                );
                *one.add(w) = !bits(_mm256_cmpeq_epi8(x0, v0), _mm256_cmpeq_epi8(x1, v0));
            }
            self.lit.set_len(to);
            self.one.set_len(to);
        }
    }

    /// The last word, the implicit end's bit and the two zero words, as Pass 1 leaves them
    fn close(&mut self) {
        let (mut l, mut o) = (0u64, 0u64);
        let rest = &self.syms.bytes[64 * self.lit.len()..];
        for (t, &s) in rest.iter().enumerate() {
            o |= u64::from(s != 0) << t;
            l |= u64::from(s > 1) << t;
        }
        o |= 1 << rest.len();
        self.lit.extend([l, 0, 0]);
        self.one.extend([o, 0, 0]);
    }
}

impl SymSink for FlushBits {
    #[inline(always)]
    fn append_chunk(&mut self, chunk: &[u8], pos: &[u16]) {
        self.syms.append_chunk(chunk, pos);
        // SAFETY: the probe runs only where AVX2 was detected (`main`)
        unsafe { self.classify() }
    }
    #[inline(always)]
    fn push_end(&mut self, _: u16) {
        self.close();
    }
}

/// Discards the staged chunks.
pub(crate) struct Null(pub(crate) usize);
impl SymSink for Null {
    #[inline(always)]
    fn append_chunk(&mut self, chunk: &[u8], _: &[u16]) {
        self.0 += chunk.len();
    }
    #[inline(always)]
    fn push_end(&mut self, _: u16) {}
}

#[inline(never)]
pub(crate) fn probe_read<S: SymSink>(
    br: &mut Bits,
    level: u32,
    sink: &mut S,
    scratch: &mut ScanScratch,
) -> Result<CompactSymbols, ErrorKind> {
    let ParsedHeader::Block { crc, orig_ptr, seq_to_unseq, eob, max_len, n_runs, r } =
        read_block_header(br, level, scratch)?
    else {
        return Err(ErrorKind::BadBlockMagic);
    };
    let data = br.parts().0;
    let (res, r) = decode_runs(
        &scratch.tables, &scratch.runs[..n_runs], r, data,
        &mut scratch.chunk, &mut scratch.patches, sink,
    );
    br.set(r);
    res.map(|()| CompactSymbols { crc, orig_ptr, seq_to_unseq, syms: SymBuf::default(), eob, max_len })
}

/// `read_item_compact_with_scratch` with the bitmaps: the block's symbols are in the result, its
/// bitmaps in `f`.
pub(crate) fn read_flush(
    br: &mut Bits,
    level: u32,
    f: &mut FlushBits,
    scratch: &mut ScanScratch,
) -> Result<CompactSymbols, ErrorKind> {
    f.syms.clear();
    f.lit.clear();
    f.one.clear();
    if f.syms.bytes.capacity() < MAX_SYMS {
        f.syms.bytes.reserve(MAX_SYMS);
        f.lit.reserve(MAX_SYMS / 64 + 3);
        f.one.reserve(MAX_SYMS / 64 + 3);
    }
    let mut b = probe_read(br, level, f, scratch)?;
    b.syms = std::mem::take(&mut f.syms);
    Ok(b)
}
