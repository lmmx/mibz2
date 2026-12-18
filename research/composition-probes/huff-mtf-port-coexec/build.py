"""Build isolated fat-LTO overlay binaries in target/huff-mtf-port-coexec without touching src/."""

import shutil
import subprocess
import sys
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
ROOT = PROBE_DIR.parents[2]
OUT = ROOT / "target" / "huff-mtf-port-coexec"
OUT.mkdir(parents=True, exist_ok=True)

COMMON_FLAGS = [
    "--edition=2021",
    "-Copt-level=3",
    "-Ccodegen-units=1",
    "-Cembed-bitcode=yes",
    "-Cdebuginfo=line-tables-only",
    "--cfg",
    'feature="pooled-division"',
]

JCC_FLAGS = [
    "-Cllvm-args=-x86-align-branch-boundary=32",
    "-Cllvm-args=-x86-align-branch=fused+jcc+jmp",
]


def call(args):
    print("+", " ".join(map(str, args)), flush=True)
    subprocess.run(args, check=True)


def swap(path: Path, old: str, new: str):
    text = path.read_text()
    cnt = text.count(old)
    if cnt != 1:
        raise ValueError(f"{path}: expected 1 match for snippet, got {cnt}:\n{old[:160]}")
    path.write_text(text.replace(old, new))


def prepare_tree() -> Path:
    dst = OUT / "src-overlay"
    if dst.exists():
        shutil.rmtree(dst)
    shutil.copytree(ROOT / "src", dst)
    shutil.copy(PROBE_DIR / "coexec.rs", dst / "coexec.rs")

    # 1. src/huff.rs: expose eob, multi, decode_entry_slow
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
    pub(crate) fn is_multi(&self) -> bool {
        self.multi
    }

    #[cold]
    #[inline(never)]
    pub(crate) fn decode_entry_slow(&self, e: u32, mut r: Reg, data: &[u8]) -> (Result<u16, ErrorKind>, Reg) {""",
    )

    # 2. src/block.rs: expose ScanScratch fields, ParsedHeader, read_block_header, decode_runs
    swap(
        dst / "block.rs",
        """pub struct ScanScratch {
    /// the block's selectors as `(group, count)` runs, adjacent runs of different groups
    runs: Box<[(u8, u16); MAX_SELECTORS]>,
    tables: Box<[Huff; MAX_GROUPS]>,
    chunk: Box<[u8; CHUNK_LEN]>,
    patches: Box<Patches>,
}""",
        """pub struct ScanScratch {
    /// the block's selectors as `(group, count)` runs, adjacent runs of different groups
    pub(crate) runs: Box<[(u8, u16); MAX_SELECTORS]>,
    pub(crate) tables: Box<[Huff; MAX_GROUPS]>,
    pub(crate) chunk: Box<[u8; CHUNK_LEN]>,
    pub(crate) patches: Box<Patches>,
}""",
    )
    swap(
        dst / "block.rs",
        """enum ParsedHeader {
    End(u32),
    Block {
        crc: u32,
        orig_ptr: u32,
        seq_to_unseq: [u8; 256],
        eob: u16,
        max_len: usize,
        n_runs: usize,
        r: Reg,
    },
}

#[inline(always)]
fn read_block_header(""",
        """pub(crate) enum ParsedHeader {
    End(u32),
    Block {
        crc: u32,
        orig_ptr: u32,
        seq_to_unseq: [u8; 256],
        eob: u16,
        max_len: usize,
        n_runs: usize,
        r: Reg,
    },
}

#[inline(always)]
pub(crate) fn read_block_header(""",
    )
    swap(
        dst / "block.rs",
        """fn decode_runs<S: SymSink>(""",
        """pub(crate) fn decode_runs<S: SymSink>(""",
    )
    swap(
        dst / "block.rs",
        """const MAX_GROUPS: usize = 6;""",
        """pub(crate) const MAX_GROUPS: usize = 6;""",
    )

    # 3. src/runs.rs: expose Runs fields, Step, STEPS, second, CAP
    swap(
        dst / "runs.rs",
        """const CAP: u32 = 127;""",
        """pub(crate) const CAP: u32 = 127;""",
    )
    swap(
        dst / "runs.rs",
        """pub struct Runs {
    /// the runs of L in L order, cut at CAP: byte << 8 | length
    runs: Vec<u16>,
    /// (research only, `ideal-mtf`) zero-copy shared run records replayed from the frozen store
    #[cfg(feature = "ideal-mtf")]
    shared_runs: Option<std::sync::Arc<[u16]>>,
    /// each byte's rows
    counts: [u32; 256],
    /// each byte's records (unused in production; kept for internal tests and `ideal-mtf`)
    #[cfg(any(test, feature = "ideal-mtf"))]
    per: [u32; 256],
    /// the symbols' bitmaps (the AVX2 kernel's): not a run symbol; not RUNA
    lit: Vec<u64>,
    one: Vec<u64>,
    /// Whether `runs` and `counts` were produced by a completed `front_scalar` or `front_avx2`
    /// call for `len < 2^24` rows and have not been modified since: guarantees every record has
    /// `1 <= len <= CAP`, each byte's record lengths sum to `counts[c]`, and the total is `len`.
    trusted: bool,
    /// The block row count validated when `trusted` is true.
    len: usize,
}""",
        """pub struct Runs {
    /// the runs of L in L order, cut at CAP: byte << 8 | length
    pub(crate) runs: Vec<u16>,
    /// (research only, `ideal-mtf`) zero-copy shared run records replayed from the frozen store
    #[cfg(feature = "ideal-mtf")]
    shared_runs: Option<std::sync::Arc<[u16]>>,
    /// each byte's rows
    pub(crate) counts: [u32; 256],
    /// each byte's records (unused in production; kept for internal tests and `ideal-mtf`)
    #[cfg(any(test, feature = "ideal-mtf"))]
    pub(crate) per: [u32; 256],
    /// the symbols' bitmaps (the AVX2 kernel's): not a run symbol; not RUNA
    pub(crate) lit: Vec<u64>,
    pub(crate) one: Vec<u64>,
    /// Whether `runs` and `counts` were produced by a completed `front_scalar` or `front_avx2`
    /// call for `len < 2^24` rows and have not been modified since: guarantees every record has
    /// `1 <= len <= CAP`, each byte's record lengths sum to `counts[c]`, and the total is `len`.
    pub(crate) trusted: bool,
    /// The block row count validated when `trusted` is true.
    pub(crate) len: usize,
}""",
    )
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
        """static STEPS: [Step; 32] = steps();""",
        """pub(crate) static STEPS: [Step; 32] = steps();""",
    )
    swap(
        dst / "runs.rs",
        """#[inline(always)]
unsafe fn second(""",
        """#[inline(always)]
pub(crate) unsafe fn second(""",
    )

    # 3b. src/pooled.rs: expose zero-spawn single-thread find_blocks_pub
    swap(
        dst / "pooled.rs",
        """pub(crate) fn find_blocks(data: &[u8], from: usize, to: usize, out: &mut Vec<u64>) {""",
        """pub(crate) fn find_blocks_pub(data: &[u8], out: &mut Vec<u64>) {
    find_blocks(data, 0, last_probe(data.len()), out);
}

pub(crate) fn find_blocks(data: &[u8], from: usize, to: usize, out: &mut Vec<u64>) {""",
    )

    # 4. src/lib.rs: wire pub mod coexec;
    swap(
        dst / "lib.rs",
        """pub mod bits;""",
        """pub mod bits;\npub mod coexec;""",
    )
    return dst


def build_one(src_dir: Path, name: str, extra_flags):
    rlib = OUT / f"libmibz2_{name}.rlib"
    bin_path = OUT / f"driver_{name}"
    call(
        [
            "rustc",
            "--crate-type=rlib",
            "--crate-name=mibz2",
            str(src_dir / "lib.rs"),
            "-o",
            str(rlib),
            *COMMON_FLAGS,
            *extra_flags,
        ]
    )
    call(
        [
            "rustc",
            "--edition=2021",
            "-Copt-level=3",
            "-Ccodegen-units=1",
            "-Clto=fat",
            "-Cdebuginfo=line-tables-only",
            str(PROBE_DIR / "driver.rs"),
            "--extern",
            f"mibz2={rlib}",
            "-o",
            str(bin_path),
            *extra_flags,
        ]
    )
    print(f"Built {bin_path}", flush=True)


def main():
    targets = sys.argv[1:] or ["default", "jcc32"]
    src_dir = prepare_tree()
    for t in targets:
        if t == "default":
            build_one(src_dir, "default", [])
        elif t == "jcc32":
            build_one(src_dir, "jcc32", JCC_FLAGS)
        else:
            raise ValueError(f"unknown target: {t}")


if __name__ == "__main__":
    main()
