"""A marked copy of the decoder that shows this crate what it is compared with.

usage: python3 make.py [TO]      from anywhere; TO is target/cfe-windows/head by default

`../shipped/make.py` writes the copy (the tree's HEAD, with marks at its stage borders). This adds to its public module
`cfe` what the ordinary route needs: the records front, its scalar form, the plain column front, the table's fill, and
what the front leaves behind for the stages after it. The decoder's own code is not touched.
"""
import pathlib
import subprocess
import sys

here = pathlib.Path(__file__).resolve().parent
root = here.parents[3]
to = pathlib.Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else root / "target/cfe-windows/head"
subprocess.run([sys.executable, str(here.parent / "shipped/make.py"), "HEAD", str(to)], check=True, cwd=root)

lib = to / "src/lib.rs"
s = lib.read_text()
s = s.replace("pub mod cfe {\n", '''pub mod cfe {
    /// A block as Huffman leaves it, from parts, with the places of symbol 256
    pub fn block(bytes: Vec<u8>, pos256: Vec<u32>, seq: [u8; 256], eob: u16, max_len: usize) -> Syms {
        let mut s = Syms::new(bytes, seq, eob, 0, max_len);
        s.0.syms.pos256 = pos256;
        s
    }
    /// The records front and all it leaves: records, each byte's rows, whether they are trusted, the length, whether injective
    #[derive(Default)]
    pub struct Records(crate::runs::Runs);
    impl Records {
        #[inline(never)]
        pub fn front(&mut self, s: &Syms) -> Result<usize, String> {
            crate::runs::front_compact(&s.0, &mut self.0, crate::Kernels::detect()).map_err(|e| format!("{e:?}"))
        }
        #[inline(never)]
        pub fn scalar(&mut self, s: &Syms) -> Result<usize, String> {
            crate::runs::front_scalar_compact_with_syms(&s.0, &s.0.syms.bytes, &s.0.syms.pos256, &mut self.0).map_err(|e| format!("{e:?}"))
        }
        pub fn left(&self) -> (&[u16], &[u32; 256], bool, usize, bool) {
            self.0.left()
        }
        /// The LF table from the records
        #[inline(never)]
        pub fn fill(&self, n: usize, tt: &mut Table32) -> bool {
            crate::runs::fill(&self.0, n, &mut tt.0, crate::Kernels::detect())
        }
    }
    #[derive(Default)]
    pub struct Table32(crate::bwt::TVector);
    impl Table32 {
        pub fn get(&self) -> &[u32] {
            &self.0 .0
        }
    }
    /// The route of the ordinary blocks: records, or the plain column front
    pub fn takes_runs(s: &Syms) -> bool {
        crate::runs::takes_runs_compact(&s.0)
    }
    /// The plain column front
    #[inline(never)]
    pub fn column(s: &Syms, ll: &mut Vec<u8>, counts: &mut [u32; 256]) -> Result<usize, String> {
        crate::mtf::mtf_compact(&s.0, ll, counts, crate::Kernels::detect()).map_err(|e| format!("{e:?}"))
    }
''', 1)
lib.write_text(s)

runs = to / "src/runs.rs"
s = runs.read_text()
s = s.replace("impl Runs {\n", '''impl Runs {
    #[allow(clippy::type_complexity)]
    pub(crate) fn left(&self) -> (&[u16], &[u32; 256], bool, usize, bool) {
        (&self.runs, &self.counts, self.trusted, self.len, self.injective)
    }
''', 1)
runs.write_text(s)
print(to)
