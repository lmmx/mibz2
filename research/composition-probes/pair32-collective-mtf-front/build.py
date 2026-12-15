#!/usr/bin/env python3
"""Build isolated fat-LTO overlay binaries in target/pair32-collective-mtf-front without touching src/."""

import os
import shutil
import subprocess
import sys
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
ROOT = PROBE_DIR.parents[2]
OUT = ROOT / "target" / "pair32-collective-mtf-front"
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


def call(args, env=None):
    print("+", " ".join(map(str, args)), flush=True)
    subprocess.run(args, check=True, env=env)


def swap(path: Path, old: str, new: str):
    text = path.read_text()
    cnt = text.count(old)
    if cnt != 1:
        raise ValueError(f"{path}: expected 1 match, got {cnt}:\n{old[:160]}")
    path.write_text(text.replace(old, new))


def prepare_tree(name: str) -> Path:
    dst = OUT / f"src-{name}"
    if dst.exists():
        shutil.rmtree(dst)
    shutil.copytree(ROOT / "src", dst)
    shutil.copy(PROBE_DIR / "pair32.rs", dst / "pair32.rs")

    # 1. src/block.rs: expose SymBuf, CompactSymbols, CompactItem, read_item_compact_with_scratch,
    #    read_block_header_pub, decode_runs_pub, ParsedHeaderPub, ScanScratch fields.
    swap(
        dst / "block.rs",
        "pub(crate) struct SymBuf {\n    pub(crate) bytes: Vec<u8>,\n    pub(crate) pos256: Vec<u32>,\n}",
        "pub struct SymBuf {\n    pub bytes: Vec<u8>,\n    pub pos256: Vec<u32>,\n}",
    )
    swap(
        dst / "block.rs",
        """pub(crate) struct CompactSymbols {
    pub(crate) crc: u32,
    pub(crate) orig_ptr: u32,
    pub(crate) seq_to_unseq: [u8; 256],
    pub(crate) syms: SymBuf,
    #[allow(dead_code)]
    pub(crate) eob: u16,
    pub(crate) max_len: usize,
}

#[allow(clippy::large_enum_variant)]
pub(crate) enum CompactItem {
    Block(CompactSymbols),
    End(u32),
}""",
        """pub struct CompactSymbols {
    pub crc: u32,
    pub orig_ptr: u32,
    pub seq_to_unseq: [u8; 256],
    pub syms: SymBuf,
    #[allow(dead_code)]
    pub eob: u16,
    pub max_len: usize,
}

#[allow(clippy::large_enum_variant)]
pub enum CompactItem {
    Block(CompactSymbols),
    End(u32),
}""",
    )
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
        """#[allow(clippy::large_enum_variant)]
enum ParsedHeader {""",
        """#[allow(clippy::large_enum_variant)]
pub(crate) enum ParsedHeaderPub {""",
    )
    # Replace remaining ParsedHeader occurrences in block.rs
    btxt = (dst / "block.rs").read_text()
    btxt = btxt.replace("ParsedHeader::", "ParsedHeaderPub::")
    btxt = btxt.replace("-> Result<ParsedHeader, ErrorKind>", "-> Result<ParsedHeaderPub, ErrorKind>")
    btxt = btxt.replace("fn read_block_header(", "pub(crate) fn read_block_header_pub(")
    btxt = btxt.replace("match read_block_header(", "match read_block_header_pub(")
    btxt = btxt.replace("fn decode_runs<S: SymSink>(", "pub(crate) fn decode_runs_pub<S: SymSink>(")
    btxt = btxt.replace("let (res, r) = decode_runs(", "let (res, r) = decode_runs_pub(")
    btxt = btxt.replace(
        """#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
unsafe fn decode_runs_bmi2<S: SymSink>(""",
        """#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub(crate) unsafe fn decode_runs_avx2<S: SymSink>(
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut S,
) -> (Result<(), ErrorKind>, Reg) {
    decode_runs_inner(tables, runs, r, data, chunk, patches, syms)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
unsafe fn decode_runs_bmi2<S: SymSink>(""",
    )
    btxt = btxt.replace(
        "pub(crate) fn read_item_compact_with_scratch(",
        "pub fn read_item_compact_with_scratch(",
    )
    (dst / "block.rs").write_text(btxt)

    # 2. src/runs.rs: expose fields to crate & public wrappers
    swap(
        dst / "runs.rs",
        "pub(crate) fn takes_runs_compact(",
        "pub fn takes_runs_compact(",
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
    pub(crate) runs: Vec<u16>,
    #[cfg(feature = "ideal-mtf")]
    shared_runs: Option<std::sync::Arc<[u16]>>,
    pub(crate) counts: [u32; 256],
    #[cfg(any(test, feature = "ideal-mtf"))]
    per: [u32; 256],
    pub(crate) lit: Vec<u64>,
    pub(crate) one: Vec<u64>,
    pub(crate) trusted: bool,
    pub(crate) len: usize,
}""",
    )
    swap(
        dst / "runs.rs",
        "    pub(crate) fn records(&self) -> &[u16] {",
        "    pub fn records(&self) -> &[u16] {",
    )
    swap(
        dst / "runs.rs",
        "pub(crate) fn front_compact(",
        """pub fn front_compact_pub(
    b: &crate::block::CompactSymbols,
    r: &mut Runs,
    k: Kernels,
) -> Result<usize, ErrorKind> {
    front_compact(b, r, k)
}

pub(crate) fn front_compact(""",
    )

    # 3. src/mtf.rs: expose public wrapper
    swap(
        dst / "mtf.rs",
        "pub(crate) fn mtf_compact(",
        """pub fn mtf_compact_pub(
    b: &crate::block::CompactSymbols,
    ll: &mut Vec<u8>,
    counts: &mut [u32; 256],
    k: Kernels,
) -> Result<usize, ErrorKind> {
    mtf_compact(b, ll, counts, k)
}

pub(crate) fn mtf_compact(""",
    )

    # 4. src/lib.rs: wire pub mod pair32, pub mod open, Scratch::runs_mut, finish_runs_block_pub,
    #    decode_block_compact_pair32_pub, and atomic PAIR32 toggle for pooled.rs PSHL.
    swap(
        dst / "lib.rs",
        "mod open;",
        "pub mod open;",
    )
    swap(
        dst / "lib.rs",
        "pub mod runs;",
        "pub mod runs;\npub mod pair32;\nstatic POOL_USE_PAIR32: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);",
    )
    swap(
        dst / "lib.rs",
        "    #[cfg(any(test, feature = \"trace\"))]\n    pub fn buffers(&self) -> Vec<trace::Buffer> {",
        """    pub fn runs_mut(&mut self) -> &mut runs::Runs {
        &mut self.runs
    }

    #[cfg(any(test, feature = "trace"))]
    pub fn buffers(&self) -> Vec<trace::Buffer> {""",
    )
    swap(
        dst / "lib.rs",
        """        #[cfg(not(feature = "ideal-mtf"))]
        if s.inverse.reads_runs() && runs::takes_runs_compact(b) {
            Some(runs::front_compact(b, &mut s.runs, k)?)
        } else {
            None
        }""",
        """        #[cfg(not(feature = "ideal-mtf"))]
        if s.inverse.reads_runs() && runs::takes_runs_compact(b) {
            if POOL_USE_PAIR32.load(std::sync::atomic::Ordering::Relaxed) {
                Some(pair32::front_compact_pair32::<3>(b, &mut s.runs, k)?)
            } else {
                Some(runs::front_compact(b, &mut s.runs, k)?)
            }
        } else {
            None
        }""",
    )
    swap(
        dst / "lib.rs",
        """        #[cfg(not(feature = "ideal-mtf"))]
        if cooperative {
            mtf::mtf_checkpoints_compact(b, &mut s.ll, &mut s.counts, &mut s.checkpoints, k)?
        } else {
            mtf::mtf_compact(b, &mut s.ll, &mut s.counts, k)?
        }""",
        """        #[cfg(not(feature = "ideal-mtf"))]
        if cooperative {
            mtf::mtf_checkpoints_compact(b, &mut s.ll, &mut s.counts, &mut s.checkpoints, k)?
        } else if POOL_USE_PAIR32.load(std::sync::atomic::Ordering::Relaxed) {
            pair32::mtf_compact_pair32(b, &mut s.ll, &mut s.counts, k)?
        } else {
            mtf::mtf_compact(b, &mut s.ll, &mut s.counts, k)?
        }""",
    )
    # Append public helpers at end of src/lib.rs
    extra_lib = """
pub fn finish_runs_block_pub<I: bwt::InverseBwt>(
    s: &mut Scratch<I>,
    n: usize,
    orig_ptr: u32,
    crc: u32,
    k: Kernels,
    out: &mut Vec<u8>,
) -> Result<u32, ErrorKind> {
    if orig_ptr as usize >= n {
        return Err(ErrorKind::BadOrigPtr);
    }
    let done = s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut s.ll, k);
    if done {
        return finish(&s.ll, crc, k, out);
    }
    Err(ErrorKind::BadOrigPtr)
}

pub fn decode_block_compact_pair32_pub<I: bwt::InverseBwt>(
    b: &block::CompactSymbols,
    mode: u8,
    k: Kernels,
    s: &mut Scratch<I>,
    out: &mut Vec<u8>,
) -> Result<u32, ErrorKind> {
    if s.inverse.reads_runs() && runs::takes_runs_compact(b) {
        let n = match mode {
            3 => pair32::front_compact_pair32::<3>(b, &mut s.runs, k)?,
            5 => pair32::front_compact_pair32::<5>(b, &mut s.runs, k)?,
            _ => pair32::front_compact_pair32::<1>(b, &mut s.runs, k)?,
        };
        if b.orig_ptr as usize >= n {
            return Err(ErrorKind::BadOrigPtr);
        }
        let done = s.inverse.invert_runs(&s.runs, n, b.orig_ptr, &mut s.ll, k);
        if done {
            return finish(&s.ll, b.crc, k, out);
        }
        debug_assert!(false, "the run records don't tile the block");
    }
    let n = pair32::mtf_compact_pair32(b, &mut s.ll, &mut s.counts, k)?;
    if b.orig_ptr as usize >= n {
        return Err(ErrorKind::BadOrigPtr);
    }
    column(s, n, b.orig_ptr, b.crc, b.max_len, k, out)
}

pub fn decode_pooled_pair32_pub(data: &[u8], threads: usize) -> Result<Vec<u8>, Error> {
    POOL_USE_PAIR32.store(true, std::sync::atomic::Ordering::Relaxed);
    let res = decode_parallel(data, threads);
    POOL_USE_PAIR32.store(false, std::sync::atomic::Ordering::Relaxed);
    res
}
"""
    (dst / "lib.rs").write_text((dst / "lib.rs").read_text() + extra_lib)
    return dst


def build_variant(name: str, extra_flags):
    env = os.environ.copy()
    env["RUSTUP_AUTO_INSTALL"] = "0"
    src_dir = prepare_tree(name)
    rlib = OUT / f"libmibz2_{name}.rlib"
    exe = OUT / f"driver_{name}"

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
        ],
        env=env,
    )
    call(
        [
            "rustc",
            "--crate-type=bin",
            str(PROBE_DIR / "driver.rs"),
            "--extern",
            f"mibz2={rlib}",
            "-Clto=fat",
            "-o",
            str(exe),
            *COMMON_FLAGS,
            *extra_flags,
        ],
        env=env,
    )
    print(f"[BUILT] {exe}", flush=True)


def main():
    which = sys.argv[1] if len(sys.argv) > 1 else "default"
    if which in ("default", "all"):
        build_variant("default", [])
    if which in ("jcc32", "all"):
        build_variant(
            "jcc32",
            ["-Cllvm-args=-x86-branches-within-32B-boundaries"],
        )


if __name__ == "__main__":
    main()
