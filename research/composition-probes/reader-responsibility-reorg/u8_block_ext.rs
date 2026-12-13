#[derive(Default)]
pub struct SymU8 {
    pub bytes: Vec<u8>,
    pub patch256: Vec<u32>,
}

pub struct BlockU8 {
    pub crc: u32,
    pub orig_ptr: u32,
    pub seq_to_unseq: [u8; 256],
    pub syms: SymU8,
    pub eob: u16,
    pub max_len: usize,
}

#[allow(clippy::large_enum_variant)]
pub enum ItemU8 {
    Block(BlockU8),
    End(u32),
}

#[inline(always)]
fn decode_runs_u8_inner(
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    mut r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    out: &mut SymU8,
) -> (Result<(), ErrorKind>, Reg) {
    let data_len = data.len();
    let mut ck = 0usize;
    patches.clear();
    for &(g, n) in runs {
        let mut rem = n as usize;
        let t = &tables[g as usize];
        while rem > 0 {
            let need = rem * 125 + 16;
            let (take, check_overran) = if r.pos.saturating_add(need) <= data_len {
                (rem, false)
            } else {
                let safe_m = data_len.saturating_sub(r.pos.saturating_add(16)) / 125;
                if safe_m >= 1 {
                    (safe_m, false)
                } else {
                    (1, true)
                }
            };
            match t.decode_run_u8(&mut r, data, chunk, patches, &mut ck, out, take * GROUP) {
                Ok(true) => return (Ok(()), r),
                Ok(false) => {}
                Err(err) => return (Err(err), r),
            }
            if check_overran && r.pos > data_len && r.overran(data) {
                return (Err(ErrorKind::Truncated), r);
            }
            rem -= take;
        }
    }
    (Err(ErrorKind::SelectorOverrun), r)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
unsafe fn decode_runs_u8_bmi2(
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    out: &mut SymU8,
) -> (Result<(), ErrorKind>, Reg) {
    decode_runs_u8_inner(tables, runs, r, data, chunk, patches, out)
}

fn decode_runs_u8_scalar(
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    out: &mut SymU8,
) -> (Result<(), ErrorKind>, Reg) {
    decode_runs_u8_inner(tables, runs, r, data, chunk, patches, out)
}

fn decode_runs_u8(
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    out: &mut SymU8,
) -> (Result<(), ErrorKind>, Reg) {
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("bmi2") {
        // SAFETY: runtime BMI2 detection matches `decode_runs` above; body is 100% safe Rust.
        return unsafe { decode_runs_u8_bmi2(tables, runs, r, data, chunk, patches, out) };
    }
    decode_runs_u8_scalar(tables, runs, r, data, chunk, patches, out)
}

/// Zero-widening, exact-sized `SymU8` counterpart to `read_item_with_scratch`.
/// Reserves only `(n_sel * GROUP).min(MAX_SYMS)` bytes instead of `MAX_SYMS * 2` (`1.80 MiB`).
pub fn read_item_u8_with_scratch(
    br: &mut Bits,
    level: u32,
    mut syms: SymU8,
    scratch: &mut ScanScratch,
) -> Result<ItemU8, (ErrorKind, SymU8)> {
    macro_rules! fail {
        ($k:expr) => {
            return Err(($k, syms))
        };
    }
    let magic = (br.bits(24) as u64) << 24 | br.bits(24) as u64;
    if magic == END_MAGIC {
        return Ok(ItemU8::End(br.bits(32)));
    }
    if magic != BLOCK_MAGIC {
        fail!(ErrorKind::BadBlockMagic);
    }
    let crc = br.bits(32);
    if br.bit() {
        fail!(ErrorKind::Randomised);
    }
    let orig_ptr = br.bits(24);
    let max_len = 100_000 * level as usize;
    if orig_ptr as usize > 10 + max_len {
        fail!(ErrorKind::BadOrigPtr);
    }

    let (data, mut r) = br.parts();

    let in_use16 = r.bits(data, 16) as u16;
    let mut seq_to_unseq = [0u8; 256];
    let mut n_in_use = 0usize;
    for i in 0..16 {
        if in_use16 & (0x8000 >> i) != 0 {
            let mut w = (r.bits(data, 16) as u16).reverse_bits();
            let base_b = (i * 16) as u8;
            while w != 0 {
                let tz = w.trailing_zeros() as u8;
                w &= w - 1;
                seq_to_unseq[n_in_use] = base_b + tz;
                n_in_use += 1;
            }
        }
    }
    if n_in_use == 0 {
        br.set(r);
        fail!(ErrorKind::NoSymbols);
    }
    let alpha = n_in_use + 2;
    let n_groups = r.bits(data, 3) as usize;
    if !(2..=MAX_GROUPS).contains(&n_groups) {
        br.set(r);
        fail!(ErrorKind::BadGroups);
    }
    let n_sel = r.bits(data, 15) as usize;
    if n_sel < 1 {
        br.set(r);
        fail!(ErrorKind::BadSelectors);
    }

    let (n_runs, used_groups) =
        match read_selectors(&mut r, data, n_groups, n_sel, &mut scratch.runs) {
            Ok(v) => v,
            Err(k) => {
                br.set(r);
                fail!(k);
            }
        };

    let build_pairs = n_sel >= PAIR_GATE_SEL;
    let build_triples = n_sel >= TRIPLE_GATE_SEL;
    let mut lens = [0u8; MAX_ALPHA];
    for g in 0..n_groups {
        if let Err(k) = read_lengths(&mut r, data, &mut lens[..alpha]) {
            br.set(r);
            fail!(k);
        }
        if (used_groups >> g) & 1 != 0 {
            scratch.tables[g].build_into(&lens[..alpha], build_pairs, build_triples);
        }
    }

    let eob = (alpha - 1) as u16;
    let cap_hint = n_sel.saturating_mul(GROUP).min(MAX_SYMS);
    syms.bytes.clear();
    syms.patch256.clear();
    if syms.bytes.capacity() < cap_hint {
        syms.bytes.reserve(cap_hint - syms.bytes.len());
    }
    let (res, r) = decode_runs_u8(
        &scratch.tables,
        &scratch.runs[..n_runs],
        r,
        data,
        &mut scratch.chunk,
        &mut scratch.patches,
        &mut syms,
    );

    br.set(r);
    if let Err(err) = res {
        fail!(err);
    }
    Ok(ItemU8::Block(BlockU8 {
        crc,
        orig_ptr,
        seq_to_unseq,
        syms,
        eob,
        max_len,
    }))
}
