#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn scatter<const LOCAL: bool>(
    batch: &[u64],
    p: u32,
    out: &mut [u8],
    starts: &[u32; 256],
    base: &mut [u32; 256],
    ends: &mut [u64; 256],
    spill: &mut outq::Spill,
    st: &mut StripState<'_>,
    mut m: u32,
    mut deleted: u32,
) -> (u32, u32) {
    for &r in batch {
        let a = r as u8 as usize;
        let w = (r >> 32) as u32;
        let q = (r as u32) >> 8;
        let cur = base[a].wrapping_add(2 * q);
        ends[a] = r;
        if w <= 16 {
            let j = cur as usize;
            outq::write_iota16(&mut out[j..j + 32], m as u16);
            if !LOCAL && (m & 65535) + w >= 65536 {
                let mut cut = snapshot(ends, base, starts);
                cut[a] -= (m + w) & 65535;
                outq::spill_push_cut(spill, cut);
            }
            m += w;
        } else {
            let pos = m + deleted;
            let at = (cur - starts[a]) / 2;
            // base may be negative for early letters. The provisional
            // rank cancels every previous correction before indexing.
            base[a] = base[a].wrapping_sub(2 * (w & 31));
            if p.wrapping_sub(pos) < w {
                if pos < p {
                    st.push_strip(a as u8, pos, p - pos, at);
                }
                st.mark = m;
                let j = cur as usize;
                out[j..j + 2].copy_from_slice(&(m as u16).to_le_bytes());
                base[a] = base[a].wrapping_add(2);
                m += 1;
                if !LOCAL && m & 65535 == 0 {
                    outq::spill_push_cut(spill, snapshot(ends, base, starts));
                }
                if p + 1 < pos + w {
                    st.push_strip(a as u8, p + 1, pos + w - p - 1, at + 1);
                }
                deleted += w - 1;
            } else {
                st.push_strip(a as u8, pos, w, at);
                deleted += w;
            }
        }
    }
    (m, deleted)
}

#[inline(never)]
fn snapshot(last: &[u64; 256], base: &[u32; 256], starts: &[u32; 256]) -> [u32; 256] {
    std::array::from_fn(|i| {
        let r = last[i];
        let charged = (r as u32 >> 8) + (r >> 32) as u32 % 32;
        (base[i].wrapping_add(2 * charged) - starts[i]) / 2
    })
}
