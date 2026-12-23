"""Emit the harness arm P from src/open/endpoint/out_scratch_flat.rs: the production
`narrow_sound`, `eliminate_narrow`, `NarrowArena` and `put_cold`, verbatim, in a shim."""
import re, sys
src = open(sys.argv[1]).read()

def item(start_marker, end_marker):
    i = src.index(start_marker)
    # include preceding doc comments / attributes
    j = src.rindex("\n\n", 0, i) + 2
    k = src.index(end_marker, i)
    return src[j:k]

sound = item("    fn narrow_sound(&self) -> bool {", "    /// `eliminate::<false>` on `Narrow` links")
narrow = item("    unsafe fn eliminate_narrow(&mut self", "\n}\n")
arena_i = src.index("/// The `Narrow` arena behind a raw pointer")
arena_k = src.index("/// `FlatSlice::put` on the tape `v[..len]` at `stop`")
arena = src[arena_i:arena_k]
put_i = arena_k
put_k = src.index("\n}\n", src.index("unsafe fn put_cold(")) + 3
put = src[put_i:put_k]
out = f"""
pub use super::a::FlatSlice;
pub const NARROW_NODES: usize = 1 << 16;
pub trait Links {{ const STRIDE: usize; const BOTTOM: usize; }}
pub struct Narrow;
impl Links for Narrow {{ const STRIDE: usize = 4; const BOTTOM: usize = 1; }}
pub struct FlatSliceElim<'a, 'b, L: Links> {{
    pub a: &'a mut [u32],
    pub tape: FlatSlice<'b>,
    pub nodes: u32,
    pub _links: std::marker::PhantomData<L>,
}}
impl<'a, 'b, L: Links> FlatSliceElim<'a, 'b, L> {{
    pub fn run(&mut self, remaining: &mut u32, steps: &mut usize) {{
        // the shipped dispatch: I by construction, no pass
        unsafe {{ self.eliminate_narrow(remaining, steps) }}
    }}
{sound}
{narrow}
}}
{arena}
{put}
"""
open(sys.argv[2], "w").write(out)
