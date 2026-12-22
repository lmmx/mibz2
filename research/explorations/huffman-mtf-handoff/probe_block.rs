
// ---- huffman-mtf-handoff probe (overlay only) ----

/// Discards staged chunks; `STORE = false` also deletes every symbol store.
pub(crate) struct Null<const STORE: bool>(pub(crate) usize);
impl<const ST: bool> SymSink for Null<ST> {
    const STORE: bool = ST;
    #[inline(always)]
    fn append_chunk(&mut self, chunk: &[u8], _: &[u16]) {
        self.0 += chunk.len();
    }
    #[inline(always)]
    fn push_end(&mut self, _: u16) {}
}

/// The shipped block read with the symbols going to `sink`.
#[inline(never)]
pub(crate) fn probe_read<S: SymSink>(
    br: &mut Bits,
    level: u32,
    sink: &mut S,
    scratch: &mut ScanScratch,
) -> Result<(), ErrorKind> {
    let ParsedHeader::Block { n_runs, r, .. } = read_block_header(br, level, scratch)? else {
        return Err(ErrorKind::BadBlockMagic);
    };
    let data = br.parts().0;
    let (res, r) = decode_runs(
        &scratch.tables, &scratch.runs[..n_runs], r, data,
        &mut scratch.chunk, &mut scratch.patches, sink,
    );
    br.set(r);
    res
}

#[inline(never)]
pub(crate) fn probe_header(br: &mut Bits, level: u32, scratch: &mut ScanScratch) -> usize {
    match read_block_header(br, level, scratch) {
        Ok(ParsedHeader::Block { n_runs, .. }) => n_runs,
        _ => 0,
    }
}

#[derive(Default, Clone)]
pub(crate) struct Census {
    pub sel_runs: u64,
    pub lookups: u64,
    pub slow: u64,
    /// lookups by content, L literal and R run digit: L R LL LR RL RR LLL .. RRR
    pub pat: std::collections::BTreeMap<String, u64>,
    pub tokens: u64,
    /// run tokens with every digit in one lookup
    pub one_lookup: u64,
    /// ... and both neighbouring literals too, so its end needs no later lookup
    pub closed: u64,
    /// lookups holding a run digit, and gshare misses predicting that
    pub has_run: u64,
    pub gshare_miss: u64,
}

/// Greedy lookups as `decode_run` takes them (whole entries while 3 symbols remain in the run).
pub(crate) fn probe_census(br: &mut Bits, level: u32, scratch: &mut ScanScratch, c: &mut Census) {
    let Ok(ParsedHeader::Block { n_runs, r, eob, .. }) = read_block_header(br, level, scratch) else {
        return;
    };
    br.set(r);
    let (mut hist, mut ctr) = (0usize, vec![1u8; 1 << 14]);
    let (mut open, mut open_lookups) = (false, 0u32);
    'blk: for &(g, m) in &scratch.runs[..n_runs] {
        c.sel_runs += 1;
        let t = &scratch.tables[g as usize];
        let mut rem = m as usize * GROUP;
        while rem > 0 {
            br.refill();
            let e = t.lut[br.peek(super::huff::LUT_BITS) as usize];
            let mut n = (e >> super::huff::CNT_SH) as usize;
            let mut s = [0u16; 3];
            c.lookups += 1;
            if n == 0 {
                c.slow += 1;
                let v = t.decode_slow(br).unwrap();
                if v == eob {
                    if open {
                        c.tokens += 1;
                        c.one_lookup += u64::from(open_lookups == 1);
                    }
                    break 'blk;
                }
                (s[0], n) = (v, 1);
            } else {
                for (i, x) in s.iter_mut().enumerate() {
                    *x = ((e >> (super::huff::SYM1 + 8 * i as u32)) & 0xff) as u16;
                }
                if rem < 3 {
                    n = 1;
                    br.skip(u32::from(t.sym_len[s[0] as usize]));
                } else {
                    br.skip(e & 15);
                }
            }
            rem -= n;
            let mut p = String::new();
            let mut any = false;
            if open {
                open_lookups += u32::from(s[0] <= 1);
            }
            for (i, &x) in s[..n].iter().enumerate() {
                if x <= 1 {
                    p.push('R');
                    any = true;
                    if !open {
                        (open, open_lookups) = (true, 1);
                    }
                } else {
                    p.push('L');
                    if open {
                        c.tokens += 1;
                        c.one_lookup += u64::from(open_lookups == 1);
                        c.closed += u64::from(n == 3 && i == 2 && s[0] > 1);
                        open = false;
                    }
                }
            }
            *c.pat.entry(p).or_default() += 1;
            c.has_run += u64::from(any);
            let k = &mut ctr[(hist ^ g as usize) & ((1 << 14) - 1)];
            c.gshare_miss += u64::from((*k >= 2) != any);
            *k = if any { (*k + 1).min(3) } else { k.saturating_sub(1) };
            hist = (hist << 1 | usize::from(any)) & ((1 << 12) - 1);
        }
    }
}
