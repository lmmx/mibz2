"""Add the probe to an overlay copy of #3940's head. The pinned `front` stays as it is; the arms are its
text with the contract's changes behind const parameters."""
import sys
from pathlib import Path

out, here = Path(sys.argv[1]), Path(sys.argv[2])


def sub(t, old, new):
    assert t.count(old) == 1, (old, t.count(old))
    return t.replace(old, new)


def function(t, head):
    a = t.index(head)
    return t[a:t.index("\n}\n", a) + 3]


ranks = out / "src/runs/ranks.rs"
k = ranks.read_text()
g = function(k, "unsafe fn front(")
g = sub(g, "unsafe fn front(", "pub(crate) unsafe fn front_x<const C: bool, const M: bool, const T: bool>(")
g = sub(g, "    let steps = STEPS.as_ptr();\n", """    // `T`: the tables in the frame, `black_box`ed so that they stay there
    let mut own = MaybeUninit::<[Step; 32]>::uninit();
    let mut own3 = MaybeUninit::<[Step3; 32]>::uninit();
    let mut own_inc = MaybeUninit::<[u32; 17]>::uninit();
    if T {
        if M {
            own3.as_mut_ptr().copy_from_nonoverlapping(&STEPS3, 1);
            std::hint::black_box(&mut own3);
        } else {
            own.as_mut_ptr().copy_from_nonoverlapping(&STEPS, 1);
            std::hint::black_box(&mut own);
        }
        if C {
            own_inc.as_mut_ptr().copy_from_nonoverlapping(&INC, 1);
            std::hint::black_box(&mut own_inc);
        }
    }
    let steps: *const Step = if T { own.as_ptr().cast() } else { STEPS.as_ptr() };
    let steps3: *const Step3 = if T { own3.as_ptr().cast() } else { STEPS3.as_ptr() };
    let inc: *const u32 = if T { own_inc.as_ptr().cast() } else { INC.as_ptr() };
    let mut packet = iota16;
""")
# the packet starts as the ranks 0..16, so its constant is made before it
iota = "    let iota16 = _mm256_setr_epi16(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);\n"
g = sub(g, iota, "")
g = sub(g, "    // `T`: the tables", iota + "    // `T`: the tables")
g = sub(g, "let ranks = _mm256_add_epi16(_mm256_set1_epi16(low as i16), iota16);",
        "let ranks = if C { packet } else { _mm256_add_epi16(_mm256_set1_epi16(low as i16), iota16) };")
g = sub(g, "            low = l;\n", "            low = l;\n            if C {\n                // SAFETY: a packet has 1 to 16 ranks\n                packet = _mm256_add_epi16(packet, _mm256_set1_epi32(*inc.add(w as usize) as i32));\n            }\n")
a = g.index("            if s < 33 {")
b = g.index("            } else {", a)
near = g[a:b]
g = g[:a] + """            if s < 33 && M {
                // SAFETY: `2 <= s <= 32`
                let t = steps3.add(s - 1);
                let x = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                let y = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                let z = _mm_load_si128((*t).m.as_ptr() as *const __m128i);
                let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, x), _mm_shuffle_epi8(f1, y));
                f1 = _mm_blendv_epi8(f1, _mm_alignr_epi8::<15>(f1, f0), z);
                f0 = nf0;
""" + near.replace("            if s < 33 {", "            } else if s < 33 {") + g[b:]
ranks.write_text(k.replace("use super::{seq_is_injective, Runs, CAP, STEPS};", "use super::{seq_is_injective, Runs, Step, CAP, STEPS};") + """
/// `STEPS`' first half, and which bytes of the second half move
#[repr(C, align(64))]
struct Step3 {
    a: [u8; 16],
    b: [u8; 16],
    m: [u8; 16],
}
static STEPS3: [Step3; 32] = {
    let mut t = [const { Step3 { a: [0; 16], b: [0; 16], m: [0; 16] } }; 32];
    let mut k = 0;
    while k < 32 {
        t[k].a = STEPS[k].a;
        t[k].b = STEPS[k].b;
        let mut j = 0;
        while j < 16 {
            t[k].m[j] = if 16 + j <= k { 0xff } else { 0 };
            j += 1;
        }
        k += 1;
    }
    t
};
/// A width in both halves of a dword
static INC: [u32; 17] = {
    let mut t = [0; 17];
    let mut w = 0;
    while w < 17 {
        t[w] = w as u32 * 0x1_0001;
        w += 1;
    }
    t
};
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
""" + g + """
/// `try_front` with the arm's front
pub(crate) fn try_arm(arm: usize, b: &crate::block::CompactSymbols, r: &mut Runs, out: &mut Vec<u8>) -> Option<usize> {
    if b.max_len == 0
        || b.max_len > 900_000
        || b.syms.bytes.len().saturating_mul(MIN_SHARE) < b.max_len
        || !b.syms.pos256.is_empty()
        || !open::sym_open_compact(b)
        || !seq_is_injective(&b.seq_to_unseq, b.eob)
    {
        return None;
    }
    let records = raw_arm(arm, b, r, out)?;
    let t = &r.ranks;
    let cap = OpenCells::cap(records, t.n, b.orig_ptr)?;
    (t.m > 0 && t.m <= cap.m && t.strips.len() / 3 <= cap.strips).then_some(t.n)
}

pub(crate) fn raw_arm(arm: usize, b: &crate::block::CompactSymbols, r: &mut Runs, out: &mut Vec<u8>) -> Option<usize> {
    let s = &b.syms.bytes;
    // SAFETY: the probe runs only where every feature was detected
    unsafe {
        match arm {
            0 => front(b, s, r, out),
            1 => front_x::<true, false, false>(b, s, r, out),
            2 => front_x::<false, true, false>(b, s, r, out),
            3 => front_x::<true, true, false>(b, s, r, out),
            4 => front_x::<false, false, false>(b, s, r, out),
            5 => front_x::<false, false, true>(b, s, r, out),
            6 => front_x::<true, false, true>(b, s, r, out),
            7 => front_x::<false, true, true>(b, s, r, out),
            _ => front_x::<true, true, true>(b, s, r, out),
        }
    }
}

pub(crate) fn same(a: &Runs, b: &Runs) -> bool {
    let (p, q) = (&a.ranks, &b.ranks);
    p.strips == q.strips && p.rows.0 == q.rows.0 && p.thin.0 == q.thin.0 && p.thick.0 == q.thick.0
        && (p.m, p.n, p.mark, p.runs) == (q.m, q.n, q.mark, q.runs)
        && p.queues.same(&q.queues)
}
""")
q = out / "src/open/outq.rs"
q.write_text(sub(q.read_text(), "    /// Room for `chunks` links and", """    pub(crate) fn same(&self, o: &Self) -> bool {
        let (Some(a), Some(b)) = (&self.heads, &o.heads) else { return false };
        let n = a.used_chunks as usize;
        a.heads == b.heads && a.in_out == b.in_out && n == b.used_chunks as usize
            && self.spill.next[..n] == o.spill.next[..n]
            && self.spill.cuts == o.spill.cuts
    }

    /// Room for `chunks` links and"""))
(out / "src/runs/carried.rs").write_text((here / "probe.rs").read_text())
runs = out / "src/runs.rs"
runs.write_text(runs.read_text() + "\n#[doc(hidden)]\npub mod carried;\n")
(out / "examples/carried.rs").write_text("fn main() { mibz2::runs::carried::main() }\n")
