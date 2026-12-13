impl Patches {
    /// Append the staged `chunk` directly as `u8` into `SymU8` (zero widening on scanner),
    /// recording exact positions of symbol `256` in `patch256`.
    #[inline(never)]
    pub(crate) fn flush_u8(&mut self, chunk: &[u8], out: &mut crate::block::SymU8) {
        let base = out.bytes.len() as u32;
        out.bytes.extend_from_slice(chunk);
        for &p in &self.pos[..self.len] {
            out.patch256.push(base + p as u32);
        }
        self.len = 0;
    }
}

impl Huff {
    /// Zero-widening `SymU8` counterpart to `decode_run`: stages bytes into the same L1d-hot
    /// `chunk` and flushes directly via `extend_from_slice` into `out.bytes` (`u8`), storing
    /// `eob` out-of-band on `BlockU8`.
    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    pub(crate) fn decode_run_u8(
        &self,
        r_out: &mut Reg,
        data: &[u8],
        chunk: &mut [u8; CHUNK_LEN],
        patches: &mut Patches,
        ck_out: &mut usize,
        out: &mut crate::block::SymU8,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        debug_assert!(target >= GROUP && *ck_out <= CHUNK_STOP);
        let mut r = *r_out;
        let mut ck = *ck_out;
        let eob = self.eob;
        let mut rem_syms = target;

        macro_rules! slow_u8 {
            ($e:expr, $at:expr, $place:expr) => {{
                if ($e & SYM256) != 0 {
                    r.skip_short($e & 63);
                    patches.push($at);
                    $place = 0;
                } else {
                    slow_call_u8!($e, $at, $place);
                }
            }};
        }
        macro_rules! slow_call_u8 {
            ($e:expr, $at:expr, $place:expr) => {{
                let (s, after) = self.decode_entry_slow($e, r, data);
                r = after;
                let s = match s {
                    Ok(s) => s,
                    Err(err) => {
                        *r_out = r;
                        return Err(err);
                    }
                };
                let at = $at;
                if s == eob {
                    patches.flush_u8(&chunk[..at], out);
                    *ck_out = 0;
                    *r_out = r;
                    return Ok(true);
                }
                if s > 255 {
                    patches.push(at);
                }
                $place = s as u8;
            }};
        }

        macro_rules! step_u8 {
            ($batch:ident, $bk:ident, $refill:expr, $wide:expr) => {{
                let e = self.lut[r.peek_live(LUT_BITS) as usize];
                if $refill {
                    r.refill(data);
                }
                let c = (e >> CNT_SH) as usize;
                if c != 0 {
                    r.skip_short_shl_low4(e);
                    let idx = $bk & 15;
                    if $wide {
                        $batch[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                    } else {
                        $batch[idx] = (e >> SYM1) as u8;
                    }
                    $bk += c;
                } else {
                    cold();
                    slow_u8!(e, ck + $bk, $batch[$bk & 15]);
                    $bk += 1;
                }
            }};
        }

        macro_rules! batches_u8 {
            ($most:expr, |$batch:ident, $bk:ident| $body:block) => {
                while rem_syms >= $most {
                    let stop_ck = (ck + (rem_syms - $most)).min(CHUNK_STOP);
                    let before_ck = ck;
                    while ck <= stop_ck {
                        let $batch: &mut [u8; 20] = (&mut chunk[ck..ck + 20]).try_into().unwrap();
                        let mut $bk = 0usize;
                        $body
                        ck += $bk;
                    }
                    rem_syms -= ck - before_ck;
                    if ck > CHUNK_STOP {
                        patches.flush_u8(&chunk[..ck], out);
                        ck = 0;
                    }
                }
            };
        }

        r.refill(data);
        if self.multi {
            batches_u8!(BATCH_SYMS, |batch, bk| {
                step_u8!(batch, bk, false, true);
                step_u8!(batch, bk, false, true);
                step_u8!(batch, bk, false, true);
                step_u8!(batch, bk, true, true);
            });
        } else {
            batches_u8!(SINGLE_STEPS, |batch, bk| {
                step_u8!(batch, bk, false, false);
                step_u8!(batch, bk, false, false);
                step_u8!(batch, bk, false, false);
                step_u8!(batch, bk, false, false);
                step_u8!(batch, bk, false, false);
                r.refill(data);
            });
        }

        while rem_syms >= 3 {
            if r.live < LUT_BITS {
                r.refill(data);
            }
            let e = self.lut[r.peek_live(LUT_BITS) as usize];
            let c = (e >> CNT_SH) as usize;
            if c != 0 {
                r.skip_short_shl_low4(e);
                let idx = ck & CHUNK_MASK;
                chunk[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                ck += c;
                rem_syms -= c;
            } else {
                slow_u8!(e, ck, chunk[ck & CHUNK_MASK]);
                ck += 1;
                rem_syms -= 1;
            }
        }
        while rem_syms > 0 {
            let e = self.lut[r.peek(data, LUT_BITS) as usize];
            if (e >> CNT_SH) != 0 {
                let s = (e >> SYM1) as u8;
                r.skip_short(self.sym_len[s as usize] as u32);
                chunk[ck & CHUNK_MASK] = s;
            } else {
                slow_u8!(e, ck, chunk[ck & CHUNK_MASK]);
            }
            ck += 1;
            rem_syms -= 1;
        }
        if ck > CHUNK_STOP {
            patches.flush_u8(&chunk[..ck], out);
            ck = 0;
        }
        *ck_out = ck;
        *r_out = r;
        Ok(false)
    }
}
