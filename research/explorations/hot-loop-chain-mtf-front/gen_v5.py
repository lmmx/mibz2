"""Generates front-screen/src/v5.rs: arm A (src/a.rs) with only its literal walk replaced.
V5: the literal positions expanded branch-free a tile of TW words at a time (a byte of `lit` to
its set bits' offsets by a 256-entry LUT, eight u32 lanes stored, popcnt advancing), then one
counted loop a literal whose successor is read from that array: no `w` test, no per-word exit
and no `seek` in the loop. The move, `emit!`, `long!`, `count!` and every check are A's."""
import sys
tw = int(sys.argv[1]) if len(sys.argv) > 1 else 16
name = sys.argv[2] if len(sys.argv) > 2 else "v5"
a = open("front-screen/src/a.rs").read()
head, rest = a.split("    let last = end / 64;\n", 1)
_, tail = rest.split("    let n: u64 = cnt.iter().map(|&x| x as u64).sum();\n", 1)
# the near/far move, verbatim from A's loop
mv_start = rest.index("            let s = *spw.add(tz) as usize;\n")
mv_end = rest.index("            let c = _mm_cvtsi128_si32(f0) as u8 as u64;\n")
move = rest[mv_start:mv_end].replace("            let s = *spw.add(tz) as usize;\n",
    "            // SAFETY: `q` is a set bit of `lit`, so `q < end == m` and `s >= 2`.\n"
    "            let s = *sp.add(q) as usize;\n")
walk = f'''    // ---- V5 walk: literal positions a tile of {tw} words at a time ----
    const TW: usize = {tw};
    let last = end / 64;
    // 1 + the count after the symbol at q, up to the non-run symbol at q2 (A's `count!`)
    macro_rules! count {{
        ($q:expr, $q2:expr) => {{{{
            let from = $q + 1;
            // SAFETY: as A's: `from <= end`, two zero words past `last`
            let bits =
                ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned() >> (from & 7);
            _bzhi_u64(bits, ($q2 - $q) as u32)
        }}}};
    }}
    // the opening run, as A's, before the first literal at q (or `end`)
    macro_rules! opening {{
        ($q:expr) => {{{{
            let q: usize = $q;
            if q > 21 {{
                return None;
            }}
            let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
            if open_len > 0 {{
                long!(*s2u.as_ptr() as u64, open_len);
            }}
        }}}};
    }}
    // the literal at q, its successor (or `end`) at q2: A's move, then A's checks and `emit!`
    macro_rules! step {{
        ($q:expr, $q2:expr) => {{{{
            let (q, q2): (usize, usize) = ($q, $q2);
{move}            let c = _mm_cvtsi128_si32(f0) as u8 as u64;
            // (A refuses a count of more than 21 run symbols wherever it falls)
            if q2 - q > 22 {{
                return None;
            }}
            emit!(c, count!(q, q2), q2 - q);
        }}}};
    }}
    let mut pos = MaybeUninit::<[u32; TW * 64 + 8]>::uninit();
    let pp = pos.as_mut_ptr() as *mut u32;
    let lut = LUT.as_ptr();
    let mut prev = usize::MAX; // the literal awaiting its successor (none before the first)
    let mut w0 = 0usize;
    while w0 <= last {{
        let w1 = (w0 + TW).min(last + 1);
        let mut k = 0usize;
        for wi in w0..w1 {{
            // SAFETY: `wi <= last < f.lit.len()`
            let w = *litp.add(wi);
            for b in 0..8 {{
                let byte = ((w >> (8 * b)) & 0xff) as usize;
                // SAFETY: `byte < 256`; a LUT row is 8 bytes
                let e = _mm_loadl_epi64(lut.add(byte) as *const __m128i);
                let v = _mm256_add_epi32(
                    _mm256_cvtepu8_epi32(e),
                    _mm256_set1_epi32((wi * 64 + 8 * b) as i32),
                );
                // SAFETY: `k` counts the set bits before this byte in the tile, at most
                // `TW * 64 - 8` here, so lanes `k..k + 8` are within `TW * 64 + 8`
                _mm256_storeu_si256(pp.add(k) as *mut __m256i, v);
                k += byte.count_ones() as usize;
            }}
        }}
        let mut j = 0;
        if prev == usize::MAX && k > 0 {{
            prev = *pp as usize;
            opening!(prev);
            j = 1;
        }}
        while j < k {{
            // SAFETY: `j < k`, lanes `0..k` written this tile
            let q2 = *pp.add(j) as usize;
            step!(prev, q2);
            prev = q2;
            j += 1;
        }}
        w0 = w1;
    }}
    if prev == usize::MAX {{
        opening!(end);
    }} else {{
        step!(prev, end);
    }}
'''
lut = '''
/// V5's LUT: a byte's set bits' offsets, ascending, padded with 0
static LUT: [[u8; 8]; 256] = {
    let mut t = [[0u8; 8]; 256];
    let mut x = 0;
    while x < 256 {
        let (mut i, mut k) = (0, 0);
        while i < 8 {
            if x & (1 << i) != 0 {
                t[x][k] = i as u8;
                k += 1;
            }
            i += 1;
        }
        x += 1;
    }
    t
};
'''
out = head.replace("pub unsafe fn front_avx2_u8(", "pub unsafe fn front(") + walk + \
      "    let n: u64 = cnt.iter().map(|&x| x as u64).sum();\n" + tail
out = out.replace(out.split("\n", 2)[0] + "\n" + out.split("\n", 2)[1] + "\n",
    f"//! V5 (TW = {tw}): arm A (src/a.rs) with its literal walk replaced by a branch-free\n"
    "//! position expansion and a counted loop. Generated by ../gen_v5.py; do not edit.\n", 1)
out = out.replace("use crate::common::*;\n", "use crate::common::*;\n" + lut, 1)
open(f"front-screen/src/{name}.rs", "w").write(out)
print(f"wrote front-screen/src/{name}.rs")
