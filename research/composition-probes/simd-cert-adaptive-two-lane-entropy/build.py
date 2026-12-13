"""Build isolated Stock (C) and Flat+Tour (FT) overlay binaries in target/simd-cert-2l without touching src/."""

import os
import shutil
import subprocess
import sys
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
ROOT = PROBE_DIR.parents[2]
POOL_PROBE = ROOT / "research" / "composition-probes" / "pool-vs-reader-regime"
OUT = ROOT / "target" / "simd-cert-2l"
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


def call(args):
    env = os.environ.copy()
    env["RUSTUP_AUTO_INSTALL"] = "0"
    print("+", " ".join(map(str, args)), flush=True)
    subprocess.run(args, check=True, env=env)


def swap(path: Path, old: str, new: str):
    text = path.read_text()
    cnt = text.count(old)
    if cnt != 1:
        raise ValueError(f"{path}: expected 1 match for snippet, got {cnt}:\n{old[:120]}")
    path.write_text(text.replace(old, new))


def between(path: Path, start: str, end: str, replacement: str):
    text = path.read_text()
    i = text.index(start)
    j = text.index(end, i)
    path.write_text(text[:i] + replacement + text[j:])


def prepare_tree(name: str) -> Path:
    dst = OUT / f"src-{name}"
    if dst.exists():
        shutil.rmtree(dst)
    shutil.copytree(ROOT / "src", dst)
    return dst


def patch_probe_modules(src: Path):
    """Expose internal block/huff helpers inside the isolated src copy and wire discovery/entropy2l/cert_pool."""
    # Expose needed crate-internal items in src/block.rs
    blk = src / "block.rs"
    swap(blk, "const MAX_GROUPS: usize = 6;", "pub(crate) const MAX_GROUPS: usize = 6;")
    swap(blk, "const MAX_SELECTORS: usize = 18002;", "pub(crate) const MAX_SELECTORS: usize = 18002;")
    swap(blk, "const PAIR_GATE_SEL: usize = 64;", "pub(crate) const PAIR_GATE_SEL: usize = 64;")
    swap(blk, "const TRIPLE_GATE_SEL: usize = 1024;", "pub(crate) const TRIPLE_GATE_SEL: usize = 1024;")
    swap(
        blk,
        "pub struct ScanScratch {\n    /// the block's selectors as `(group, count)` runs, adjacent runs of different groups\n    runs: Box<[(u8, u16); MAX_SELECTORS]>,\n    tables: Box<[Huff; MAX_GROUPS]>,\n    chunk: Box<[u8; CHUNK_LEN]>,\n    patches: Box<Patches>,\n}",
        "pub struct ScanScratch {\n    /// the block's selectors as `(group, count)` runs, adjacent runs of different groups\n    pub(crate) runs: Box<[(u8, u16); MAX_SELECTORS]>,\n    pub(crate) tables: Box<[Huff; MAX_GROUPS]>,\n    pub(crate) chunk: Box<[u8; CHUNK_LEN]>,\n    pub(crate) patches: Box<Patches>,\n}",
    )
    swap(blk, "fn decode_runs(", "pub(crate) fn decode_runs_exposed(")
    swap(blk, "    let (res, r) = decode_runs(", "    let (res, r) = decode_runs_exposed(")
    swap(blk, "fn read_selectors(", "pub(crate) fn read_selectors_exposed(")
    swap(
        blk,
        "        match read_selectors(&mut r, data, n_groups, n_sel, &mut scratch.runs) {",
        "        match read_selectors_exposed(&mut r, data, n_groups, n_sel, &mut scratch.runs) {",
    )
    swap(blk, "fn read_lengths(", "pub(crate) fn read_lengths_exposed(")
    swap(
        blk,
        "        if let Err(k) = read_lengths(&mut r, data, &mut lens[..alpha]) {",
        "        if let Err(k) = read_lengths_exposed(&mut r, data, &mut lens[..alpha]) {",
    )

    # Expose needed helpers on Huff & Patches in src/huff.rs
    hf = src / "huff.rs"
    swap(hf, "    fn push(&mut self, at: usize) {", "    pub(crate) fn push_exposed(&mut self, at: usize) {")
    swap(hf, "                    patches.push($at);", "                    patches.push_exposed($at);")
    swap(hf, "                    patches.push(at);", "                    patches.push_exposed(at);")
    swap(hf, "    fn flush(&mut self, chunk: &[u8], syms: &mut Vec<u16>) {", "    pub(crate) fn flush_exposed(&mut self, chunk: &[u8], syms: &mut Vec<u16>) {")
    swap(hf, "                    patches.flush(&chunk[..at], syms);", "                    patches.flush_exposed(&chunk[..at], syms);")
    swap(hf, "                        patches.flush(&chunk[..ck], syms);", "                        patches.flush_exposed(&chunk[..ck], syms);")
    swap(hf, "            patches.flush(&chunk[..ck], syms);", "            patches.flush_exposed(&chunk[..ck], syms);")
    swap(
        hf,
        "    #[cold]\n    #[inline(never)]\n    fn decode_entry_slow(&self, e: u32, mut r: Reg, data: &[u8]) -> (Result<u16, ErrorKind>, Reg) {",
        "    #[inline(always)]\n    pub(crate) fn eob_sym(&self) -> u16 { self.eob }\n    #[cold]\n    #[inline(never)]\n    pub(crate) fn decode_entry_slow_exposed(&self, e: u32, mut r: Reg, data: &[u8]) -> (Result<u16, ErrorKind>, Reg) {",
    )
    swap(
        hf,
        "        let (s, after) = self.decode_entry_slow(e, *r, data);",
        "        let (s, after) = self.decode_entry_slow_exposed(e, *r, data);",
    )
    swap(
        hf,
        "                let (s, after) = self.decode_entry_slow($e, r, data);",
        "                let (s, after) = self.decode_entry_slow_exposed($e, r, data);",
    )

    # Expose single-thread find_blocks in isolated src/pooled.rs for Exp1-R1 inline comparison
    pl = src / "pooled.rs"
    swap(
        pl,
        "pub fn block_magics(data: &[u8], threads: usize) -> Vec<u64> {",
        "#[doc(hidden)]\npub fn find_blocks_inline(data: &[u8]) -> Vec<u64> {\n    let mut v = Vec::new();\n    find_blocks(data, 0, last_probe(data.len()), &mut v);\n    v\n}\n\npub fn block_magics(data: &[u8], threads: usize) -> Vec<u64> {",
    )

    # Copy our three probe modules into the isolated src/
    for fname in ["discovery.rs", "entropy2l.rs", "cert_pool.rs"]:
        shutil.copy(PROBE_DIR / fname, src / fname)

    with (src / "lib.rs").open("a") as f:
        f.write("\npub mod discovery;\npub mod entropy2l;\npub mod cert_pool;\n")


def patch_ft(src: Path):
    """Apply the exact verified Flat+Tour overlay from pool-vs-reader-regime (PR #3070)."""
    import importlib.util

    spec = importlib.util.spec_from_file_location("prr_build", POOL_PROBE / "build.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    mod.patch_sentinel(src)
    mod.patch_flat(src)


def compile_variant(name: str, src: Path, extra_lib=(), extra_bin=(), reuse_lib=False):
    lib = OUT / f"libmibz2_{name}.rlib"
    if not (reuse_lib and lib.exists()):
        call(
            [
                "rustc",
                "--crate-name",
                "mibz2",
                "--crate-type",
                "rlib",
                *COMMON_FLAGS,
                *extra_lib,
                src / "lib.rs",
                "-o",
                lib,
            ]
        )
    call(
        [
            "rustc",
            *COMMON_FLAGS,
            *extra_bin,
            "-Clto=thin",
            "--extern",
            f"mibz2={lib}",
            PROBE_DIR / "driver.rs",
            "-o",
            OUT / f"driver_{name}",
        ]
    )
    return lib


def main():
    targets = set(sys.argv[1:]) or {"stock", "ft", "corpora"}
    reuse = "reuse" in targets
    stock_lib = OUT / "libmibz2_stock.rlib"
    if "stock" in targets or not stock_lib.exists():
        s = OUT / "src-stock"
        if not (reuse and stock_lib.exists()):
            s = prepare_tree("stock")
            patch_probe_modules(s)
        stock_lib = compile_variant("stock", s, reuse_lib=reuse)
    if "ft" in targets:
        s = OUT / "src-ft"
        if not (reuse and (OUT / "libmibz2_ft.rlib").exists()):
            s = prepare_tree("ft")
            patch_probe_modules(s)
            patch_ft(s)
        compile_variant(
            "ft",
            s,
            extra_lib=("--cfg", "flat_terminal"),
            extra_bin=("--cfg", 'feature="ft_overlay"'),
            reuse_lib=reuse,
        )
    if "corpora" in targets:
        call([sys.executable, PROBE_DIR / "make_corpora.py", stock_lib])


if __name__ == "__main__":
    main()
