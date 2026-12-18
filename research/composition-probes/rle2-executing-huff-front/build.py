"""Build isolated fat-LTO overlay binary in target/rle2-executing-huff-front without touching src/."""

import shutil
import subprocess
import sys
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
ROOT = PROBE_DIR.parents[2]
OUT = ROOT / "target" / "rle2-executing-huff-front"
OUT.mkdir(parents=True, exist_ok=True)

COMMON_FLAGS = [
    "--edition=2021",
    "-Copt-level=3",
    "-Ccodegen-units=1",
    "-Cembed-bitcode=yes",
    "-Cdebuginfo=line-tables-only",
    "--cfg",
    'feature="out-scratch-flat"',
    "--cfg",
    'feature="pooled-division"',
]


def call(args):
    print("+", " ".join(map(str, args)), flush=True)
    subprocess.run(args, check=True)


def swap(path: Path, old: str, new: str):
    text = path.read_text()
    cnt = text.count(old)
    if cnt != 1:
        raise ValueError(f"{path}: expected 1 match, got {cnt}:\n{old[:140]}")
    path.write_text(text.replace(old, new))


def prepare_tree(name: str = "stock") -> Path:
    dst = OUT / f"src-{name}"
    if dst.exists():
        shutil.rmtree(dst)
    shutil.copytree(ROOT / "src", dst)

    shutil.copy(PROBE_DIR / "rle_huff.rs", dst / "rle_huff.rs")
    shutil.copy(PROBE_DIR / "pair32_front.rs", dst / "pair32_front.rs")
    shutil.copy(PROBE_DIR / "p32_ymm_leaf.rs", dst / "p32_ymm_leaf.rs")
    shutil.copy(PROBE_DIR / "huff2l_pool.rs", dst / "huff2l_pool.rs")

    # Copy verified #3196 AVX2 finder and packed Huffman builders into isolated overlay
    ref_dir = ROOT / "research" / "composition-probes" / "budgeted-multilane-entropy" / "src"
    shutil.copy(ref_dir / "finder.rs", dst / "finder_avx2.rs")
    ph_text = (ref_dir / "huff.rs").read_text()
    ph_text = "#![allow(dead_code)]\n" + ph_text.replace("use mibz2::ErrorKind;", "use crate::ErrorKind;")
    ph_text = ph_text.replace(
        "    #[inline(never)]\n    pub fn flush_u8(&mut self, chunk: &[u8], out: &mut SymBuf) {",
        """    #[inline(always)]
    pub fn flush_pos256(&mut self, base: u32, pos256: &mut Vec<u32>) {
        for &p in &self.pos[..self.len] {
            pos256.push(base + p as u32);
        }
        self.len = 0;
    }

    #[inline(never)]
    pub fn flush_u8(&mut self, chunk: &[u8], out: &mut SymBuf) {""",
    )
    (dst / "packed_huff.rs").write_text(ph_text)
    fa_text = (dst / "finder_avx2.rs").read_text()
    (dst / "finder_avx2.rs").write_text("#![allow(dead_code)]\n" + fa_text)

    # 0. src/bits.rs: add zero-call safe refill_inbounds on Reg
    swap(
        dst / "bits.rs",
        """    #[cold]
    #[inline(never)]
    fn refill_slow(mut self, data: &[u8]) -> Reg {""",
        """    /// Zero-call safe refill when `self.pos + 8 <= data.len()`; returns `false` near EOF.
    #[inline(always)]
    pub(crate) fn refill_inbounds(&mut self, data: &[u8]) -> bool {
        if let Some(w) = data.get(self.pos..self.pos + 8) {
            let v = u64::from_be_bytes(w.try_into().unwrap());
            self.buf |= v >> self.live;
            let take = (63 - self.live) >> 3;
            self.pos += take as usize;
            self.live += take * 8;
            true
        } else {
            false
        }
    }

    #[cold]
    #[inline(never)]
    fn refill_slow(mut self, data: &[u8]) -> Reg {""",
    )

    # 1. src/huff.rs: expose read-only accessors for census comparison
    swap(
        dst / "huff.rs",
        """    #[cold]
    #[inline(never)]
    fn decode_entry_slow(&self, e: u32, mut r: Reg, data: &[u8]) -> (Result<u16, ErrorKind>, Reg) {""",
        """    #[inline(always)]
    pub(crate) fn eob_sym(&self) -> u16 {
        self.eob
    }

    #[inline(always)]
    pub(crate) fn lut_pub(&self) -> &[u32; LUT_LEN] {
        &self.lut
    }

    #[inline(always)]
    pub(crate) fn sym_len_pub(&self) -> &[u8; 256] {
        &self.sym_len
    }

    #[inline(always)]
    pub(crate) fn decode_entry_slow_pub(&self, e: u32, r: Reg, data: &[u8]) -> (Result<u16, ErrorKind>, Reg) {
        self.decode_entry_slow(e, r, data)
    }

    #[cold]
    #[inline(never)]
    fn decode_entry_slow(&self, e: u32, mut r: Reg, data: &[u8]) -> (Result<u16, ErrorKind>, Reg) {""",
    )

    # 2. src/block.rs: expose read_selectors_pub and read_lengths_pub
    swap(
        dst / "block.rs",
        """#[inline(always)]
fn read_selectors(""",
        """#[inline(always)]
pub(crate) fn read_selectors_pub(
    r: &mut Reg,
    data: &[u8],
    n_groups: usize,
    n_sel: usize,
    runs: &mut [(u8, u16); MAX_SELECTORS],
) -> Result<(usize, u8), ErrorKind> {
    read_selectors(r, data, n_groups, n_sel, runs)
}

#[inline(always)]
fn read_selectors(""",
    )
    swap(
        dst / "block.rs",
        """#[inline(always)]
fn read_lengths(r: &mut Reg, data: &[u8], lens: &mut [u8]) -> Result<(), ErrorKind> {""",
        """#[inline(always)]
pub(crate) fn read_lengths_pub(r: &mut Reg, data: &[u8], lens: &mut [u8]) -> Result<(), ErrorKind> {
    read_lengths(r, data, lens)
}

#[inline(always)]
fn read_lengths(r: &mut Reg, data: &[u8], lens: &mut [u8]) -> Result<(), ErrorKind> {""",
    )

    # 3. src/runs.rs: expose Step/STEPS as pub(crate) + prepare_fused/finish_fused/counts_pub/raw_parts_mut_pub on Runs
    swap(
        dst / "runs.rs",
        """struct Step {
    a: [u8; 16],
    b: [u8; 16],
    c: [u8; 16],
    d: [u8; 16],
}""",
        """pub(crate) struct Step {
    pub(crate) a: [u8; 16],
    pub(crate) b: [u8; 16],
    pub(crate) c: [u8; 16],
    pub(crate) d: [u8; 16],
}""",
    )
    swap(
        dst / "runs.rs",
        "static STEPS: [Step; 32] = steps();",
        "pub(crate) static STEPS: [Step; 32] = steps();",
    )
    swap(
        dst / "runs.rs",
        """    pub(crate) fn records(&self) -> &[u16] {""",
        """    #[inline]
    pub(crate) fn prepare_fused(&mut self) -> &mut Vec<u16> {
        self.trusted = false;
        self.len = 0;
        self.runs.clear();
        &mut self.runs
    }

    #[inline]
    pub(crate) fn finish_fused(&mut self, counts: [u32; 256], n: usize) {
        self.counts = counts;
        self.len = n;
        self.trusted = n < (1 << 24);
    }

    #[inline]
    pub(crate) fn counts_pub(&self) -> &[u32; 256] {
        &self.counts
    }

    #[inline]
    pub(crate) fn raw_parts_mut_pub(&mut self) -> (&mut Vec<u64>, &mut Vec<u64>, &mut Vec<u16>) {
        (&mut self.lit, &mut self.one, &mut self.runs)
    }

    pub(crate) fn records(&self) -> &[u16] {""",
    )

    # 4. src/open.rs: expose SeqRouted::set_sym_open_pub
    swap(
        dst / "open.rs",
        """    pub(crate) fn route_block_compact(&mut self, b: &crate::block::CompactSymbols) {""",
        """    pub(crate) fn set_sym_open_pub(&mut self, v: bool) {
        self.sym_open = v;
    }

    pub(crate) fn route_block_compact(&mut self, b: &crate::block::CompactSymbols) {""",
    )

    # 5. src/lib.rs: expose probe modules and pub(crate) finish
    swap(
        dst / "lib.rs",
        "pub mod runs;",
        "pub(crate) mod finder_avx2;\npub mod huff2l_pool;\npub mod p32_ymm_leaf;\npub(crate) mod packed_huff;\npub mod pair32_front;\npub mod rle_huff;\npub mod runs;",
    )
    swap(
        dst / "lib.rs",
        "fn finish(inverted: &[u8], stored: u32, k: Kernels, out: &mut Vec<u8>) -> Result<u32, ErrorKind> {",
        "pub(crate) fn finish(inverted: &[u8], stored: u32, k: Kernels, out: &mut Vec<u8>) -> Result<u32, ErrorKind> {",
    )
    return dst


def build_driver(name: str = "stock", extra_flags=None) -> Path:
    extra_flags = extra_flags or []
    src = prepare_tree(name)
    rlib = OUT / f"libmibz2_{name}.rlib"
    call(
        [
            "rustc",
            *COMMON_FLAGS,
            *extra_flags,
            "--crate-name",
            "mibz2",
            "--crate-type",
            "rlib",
            str(src / "lib.rs"),
            "-o",
            str(rlib),
        ]
    )
    driver = OUT / f"driver_{name}"
    call(
        [
            "rustc",
            *COMMON_FLAGS,
            *extra_flags,
            "-Clto=fat",
            str(PROBE_DIR / "driver.rs"),
            "--extern",
            f"mibz2={rlib}",
            "-o",
            str(driver),
        ]
    )
    return driver


if __name__ == "__main__":
    mode = sys.argv[1] if len(sys.argv) > 1 else "stock"
    if mode == "jcc32":
        build_driver("jcc32", ["-Cllvm-args=-x86-branches-within-32B-boundaries"])
    else:
        build_driver(mode)
