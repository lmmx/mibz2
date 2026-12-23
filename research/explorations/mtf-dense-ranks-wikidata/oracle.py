"""oracle.py RUNS_RS OUT (appended to runs.rs): bound B's oracle (PLAN.md), generated from the pinned src/runs.rs.

Copies `front_avx2_u8` verbatim as `front_oracle_u8`, takes the literals' bytes precomputed
(`pre`, one per literal, in order) and replaces only the list move: the STEPS shuffles, the
second level and the head read become one byte load. Records, counts, bitmaps, run lengths and
checks are the production code's. Never a candidate: an upper bound on any move saving.
"""

import sys

src = open(sys.argv[1]).read()
start = src.index(
    '#[cfg(target_arch = "x86_64")]\n#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]\nunsafe fn front_avx2_u8('
)
end = src.index("\n}\n", start) + 3
f = src[start:end]
f = f.replace(
    "unsafe fn front_avx2_u8(", "pub(crate) unsafe fn front_oracle_u8(\n    pre: &[u8],", 1
)
move_start = f.index("            if s < 33 {")
move_end = f.index("            let c = _mm_cvtsi128_si32(f0) as u8 as u64;\n") + len(
    "            let c = _mm_cvtsi128_si32(f0) as u8 as u64;\n"
)
f = (
    f[:move_start]
    + "            let _ = s;\n            let c = *pp as u64;\n            pp = pp.add(1);\n"
    + f[move_end:]
)
f = f.replace(
    "    let first = seek!();", "    let mut pp = pre.as_ptr();\n    let first = seek!();", 1
)
assert f.count("pp = pp.add(1)") == 1 and "second(" not in f[f.index("let mut pp") :]
eq = """
pub(crate) fn oracle_fast(k: Kernels) -> bool {
    front_fast(k)
}

pub(crate) fn oracle_same(a: &Runs, b: &Runs) -> bool {
    a.runs == b.runs && a.counts == b.counts && a.len == b.len
}
"""
open(sys.argv[2], "w").write(
    "\n// bound B oracle (research/explorations/mtf-dense-ranks-wikidata/oracle.py)\n" + f + eq
)
