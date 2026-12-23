"""Apply arm U (upper bound: no zero-fill when construction grows its buffers) to a checkout.

Research-only measurement arm, never shippable: it grows `out` (construction's queue stage and
the walk's buffer) and the links/strip tables with `reserve` + `set_len` instead of
`resize(.., 0)`, so newly exposed bytes are uninitialised. Constructing `&mut [u8]` / `&mut [u32]`
over uninitialised integers is undefined behaviour in Rust's abstract machine even where every
byte is written before it is read; the arm exists only to price the fill's removal (an upper
bound on any safe fill-free scheme: reuse with a validity epoch, or write-before-read staging),
and its output is checked byte-exact against libbzip2 and the shipped decoder.
Usage: python3 arm_u.py CHECKOUT
"""
import sys
from pathlib import Path

root = Path(sys.argv[1])
p = root / "src/open.rs"
s = p.read_text()
helper = '''
/// (research arm U, explore--fill-free-construction: never shippable) grow `v` to `len` without
/// initialising the new elements
#[inline(always)]
fn grow_unfilled<T: Copy>(v: &mut Vec<T>, len: usize) {
    if v.len() < len {
        v.reserve(len - v.len());
        // SAFETY: none (measurement arm only; see research/explorations/fill-free-construction)
        unsafe { v.set_len(len) };
    }
}
'''
edits = [
    ("        out.resize(n as usize + INLINE, 0);\n        #[cfg(feature = \"ideal-construction\")]",
     "        grow_unfilled(out, n as usize + INLINE);\n        #[cfg(feature = \"ideal-construction\")]"),
    ("            self.edges.reserve_exact(add);\n            self.edges.resize(need, 0);",
     "            self.edges.reserve_exact(add);\n            grow_unfilled(&mut self.edges, need);"),
    ("        if self.edges.len() < m as usize {\n            self.edges.resize(m as usize, 0);\n        }",
     "        if self.edges.len() < m as usize {\n            grow_unfilled(&mut self.edges, m as usize);\n        }"),
]
for old, new in edits:
    assert s.count(old) == 1, old
    s = s.replace(old, new)
old = "        self.edges.reserve_exact(need - self.edges.len());\n        self.edges.resize(need, 0);\n    }"
assert s.count(old) == 2, s.count(old)
s = s.replace(old, "        self.edges.reserve_exact(need - self.edges.len());\n        grow_unfilled(&mut self.edges, need);\n    }")
s = s + helper
if "#![forbid(unsafe_code)]" in s.split("\n", 40)[0:40]:
    raise SystemExit("open.rs forbids unsafe")
p.write_text(s)
print("arm U applied to", p)
