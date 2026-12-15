impl Kernel {
    fn ordinal_first(
        &mut self,
        t: &crate::runs::Ordinals,
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
    ) -> (First, usize, outq::Heads, bool) {
        out.resize(n + INLINE, 0);
        let mut total = 0u32;
        let starts: [u32; 256] = std::array::from_fn(|a| {
            let at = total;
            total += 2 * (t.sums[a] >> 12) + 34;
            at
        });
        assert!(total as usize <= n);
        // A thick primary is the only exception. Put its spare row
        // before all later writes to the same character's bucket.
        let mut base = starts;
        let mut st = StripState {
            edges: &mut self.edges,
            ns: 0,
            cap_strips: usize::MAX / 4,
            thick: [0; 256],
            thick_rows: [0; 256],
            mark: 0,
            mark_byte: 0,
            merged: 0,
        };
        outq::spill_reset_cuts(&mut self.spill);
        let mut ends = starts;
        let (mut m, mut deleted) = (0u32, 0u32);
        for batch in t.events.chunks(256) {
            let (m0, x0) = (m, m + deleted);
            let local = (m & 65535) + 16 * (batch.len() as u32) < 65536;
            (m, deleted) = if local {
                scatter::<true>(
                    batch,
                    p,
                    out,
                    &starts,
                    &mut base,
                    &mut ends,
                    &mut self.spill,
                    &mut st,
                    m,
                    deleted,
                )
            } else {
                scatter::<false>(
                    batch,
                    p,
                    out,
                    &starts,
                    &mut base,
                    &mut ends,
                    &mut self.spill,
                    &mut st,
                    m,
                    deleted,
                )
            };
            if x0 <= p && p < m + deleted {
                // Find a thin mark at most once, outside the hot loop.
                let (mut x, mut y) = (x0, m0);
                for &r in batch {
                    let thin = r < 0xf0000000;
                    let w = if thin {
                        1 + ((r >> 8) & 15)
                    } else {
                        (r >> 8) & 0xfffff
                    };
                    if x + w > p {
                        st.mark_byte = r as u8;
                        if thin {
                            st.mark = y + (p - x);
                        }
                        break;
                    }
                    if thin {
                        y += w;
                    }
                    x += w;
                }
            }
        }
        let thin = std::array::from_fn(|a| (ends[a] - starts[a]) / 2);
        let f = First {
            mark: st.mark,
            mark_byte: st.mark_byte,
            m,
            thin,
            thick: st.thick,
            thick_rows: st.thick_rows,
            runs: t.events.len(),
        };
        debug_assert_eq!(m + deleted, n as u32);
        debug_assert_eq!(thin.iter().sum::<u32>(), m);
        (
            f,
            st.ns,
            outq::flat_heads(starts, thin, total as usize),
            false,
        )
    }

    fn ordinal_decode(
        &mut self,
        t: &crate::runs::Ordinals,
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
    ) -> Counts {
        let (f, ns, heads, _) = self.ordinal_first(t, n, p, out);
        let (stats, mark, bits) =
            self.finish::<true, true>(&f, ns, &[], n as u32, p, LIMIT, out, &heads);
        self.walk(n, stats.retained, mark, bits, out);
        stats
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn scatter<const LOCAL: bool>(
    batch: &[u32],
    p: u32,
    out: &mut [u8],
    starts: &[u32; 256],
    base: &mut [u32; 256],
    ends: &mut [u32; 256],
    spill: &mut outq::Spill,
    st: &mut StripState<'_>,
    mut m: u32,
    mut deleted: u32,
) -> (u32, u32) {
    for &r in batch {
        let a = r as u8 as usize;
        if r < 0xf0000000 {
            let w = 1 + ((r >> 8) & 15);
            let q = r >> 12;
            let cur = (base[a] + 2 * q) as usize;
            outq::write_iota16(&mut out[cur..cur + 32], m as u16);
            // This store never feeds a thin destination. A strip or
            // rollover is the only use before the end of this pass.
            ends[a] = cur as u32 + 2 * w;
            if !LOCAL && (m & 65535) + w >= 65536 {
                let mut cut = std::array::from_fn(|i| (ends[i] - starts[i]) / 2);
                cut[a] -= (m + w) & 65535;
                outq::spill_push_cut(spill, cut);
            }
            m += w;
        } else {
            let w = (r >> 8) & 0xfffff;
            let pos = m + deleted;
            // Absolute exclusive ends include a prior insertion.
            let at = (ends[a] - starts[a]) / 2;
            if p.wrapping_sub(pos) < w {
                if p > pos {
                    st.push_strip(a as u8, pos, p - pos, at);
                }
                st.mark = m;
                let cur = ends[a] as usize;
                out[cur..cur + 2].copy_from_slice(&(m as u16).to_le_bytes());
                base[a] += 2;
                ends[a] += 2;
                m += 1;
                if m & 65535 == 0 {
                    let cut = std::array::from_fn(|i| (ends[i] - starts[i]) / 2);
                    outq::spill_push_cut(spill, cut);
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
