// Keep zero, one and two distinct in both verification and unobserved
// builds. Only the first group is peeled in 2. No data-dependent mode.
const PROBE: u8 = SQ_PROBE;

#[inline(always)]
fn literals(line: &[u8; 16]) -> Option<[u8; 8]> {
    // On an admitted Program the original literals occupy [512,768).
    // Zero width, edited width one and every LONG have another high byte.
    #[cfg(all(target_arch = "x86_64", target_feature = "sse4.1", target_feature = "ssse3"))]
    {
        use safe_arch::{m128i, shuffle_av_i8z_all_m128i, testz_m128i};
        let x = m128i::from(*line);
        let wrong = x ^ m128i::from([0x0200u16; 8]);
        if testz_m128i(wrong, m128i::from([0xff00u16; 8])) == 0 {
            return None;
        }
        let lanes = m128i::from([0u8, 2, 4, 6, 8, 10, 12, 14, 128, 128, 128, 128, 128, 128, 128, 128]);
        let zipped = shuffle_av_i8z_all_m128i(x, lanes);
        Some((u128::from(zipped) as u64).to_le_bytes())
    }
    #[cfg(not(all(target_arch = "x86_64", target_feature = "sse4.1", target_feature = "ssse3")))]
    {
        let mut out = [0; 8];
        for (pair, byte) in line.chunks_exact(2).zip(&mut out) {
            if pair[1] != 2 {
                return None;
            }
            *byte = pair[0];
        }
        Some(out)
    }
}

// SQ_GROUP_START
        macro_rules! one {
            ($line:ident, $i:literal, $exit:lifetime) => {{
                let code = u16::from_le_bytes([$line[2 * $i], $line[2 * $i + 1]]);
                let w = code as usize;
                if w >= SLOTS {
                    count(concat!("exit", stringify!($i)), 1);
                    raw = &raw[2 * $i + 2..];
                    break $exit Some(code);
                }
                view[off..off + INLINE].copy_from_slice(&packed[4 * w..4 * w + INLINE]);
                off += w >> 9;
                count("short_visits", 1);
                count("group_short", 1);
            }};
        }
        macro_rules! consume {
            ($try_pack:expr, $exit:lifetime) => {{
                let Some((line, after)) = raw.split_first_chunk::<16>() else {
                    break $exit None;
                };
                // At a real group start the offset is <65536. Within
                // this group seven increments and the last 16-byte store
                // together need at most 128 bytes. Keep the full final
                // offset, including a possible one-past value of 65536.
                debug_assert!(off < 65_536);
                off = usize::from(off as u16);
                let assigned = if $try_pack {
                    count("literal_probes", 1);
                    literals(line)
                } else {
                    None
                };
                if let Some(bytes) = assigned {
                    view[off..off + 8].copy_from_slice(&bytes);
                    off += 8;
                    count("short_visits", 8);
                    count("group_short", 8);
                    count("literal_copies", 1);
                } else {
                    one!(line, 0, $exit);
                    one!(line, 1, $exit);
                    one!(line, 2, $exit);
                    one!(line, 3, $exit);
                    one!(line, 4, $exit);
                    one!(line, 5, $exit);
                    one!(line, 6, $exit);
                    one!(line, 7, $exit);
                }
                count("groups", 1);
                raw = after;
            }};
        }
        let ex = 'run: {
            if PROBE == 2 {
                consume!(false, 'run);
            }
            loop {
                consume!(PROBE != 0, 'run);
            }
        };
