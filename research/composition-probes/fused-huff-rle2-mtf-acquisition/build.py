"""Build isolated fat-LTO overlay binaries in target/fused-huff-rle2-mtf-acquisition without touching src/."""

import shutil
import subprocess
import sys
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
ROOT = PROBE_DIR.parents[2]
OUT = ROOT / "target" / "fused-huff-rle2-mtf-acquisition"
OUT.mkdir(parents=True, exist_ok=True)

COMMON_FLAGS = [
    "--edition=2021",
    "-Copt-level=3",
    "-Ccodegen-units=1",
    "-Cembed-bitcode=yes",
    "-Cdebuginfo=line-tables-only",
    "--cfg",
    'feature="pooled-division"',
    "--cfg",
    'feature="mtf-fold"',
]


def call(args):
    """Run a subprocess command and raise on non-zero exit."""
    print("+", " ".join(map(str, args)), flush=True)
    subprocess.run(args, check=True)


def swap(path: Path, old: str, new: str):
    """Replace a unique substring in a copied overlay source file."""
    text = path.read_text()
    cnt = text.count(old)
    if cnt != 1:
        raise ValueError(f"{path}: expected 1 match for snippet, got {cnt}:\n{old[:120]}")
    path.write_text(text.replace(old, new))


def prepare_tree(name: str, with_flat_tour: bool = False) -> Path:
    """Copy src/ into an isolated overlay tree and wire fused_entropy/fused_system."""
    dst = OUT / f"src-{name}"
    if dst.exists():
        shutil.rmtree(dst)
    shutil.copytree(ROOT / "src", dst)

    # Expose minimal pub(crate) accessors on Huff, Patches, Runs, OpenCells, and wire fused_entropy
    shutil.copy(PROBE_DIR / "fused_entropy.rs", dst / "fused_entropy.rs")
    shutil.copy(PROBE_DIR / "fused_system.rs", dst / "fused_system.rs")

    # 1. src/huff.rs: expose Patches::positions, push_pos and Huff::eob_sym, is_multi, decode_entry_slow_pub
    swap(
        dst / "huff.rs",
        """    /// (in bounds: one position a chunk slot, cleared at each flush and block)
    #[inline(always)]
    fn push(&mut self, at: usize) {""",
        """    #[inline(always)]
    pub(crate) fn positions(&self) -> &[u16] {
        &self.pos[..self.len]
    }

    #[inline(always)]
    pub(crate) fn push_pos(&mut self, at: usize) {
        self.push(at);
    }

    /// (in bounds: one position a chunk slot, cleared at each flush and block)
    #[inline(always)]
    fn push(&mut self, at: usize) {""",
    )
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

    #[inline(always)]
    pub(crate) fn decode_entry_slow_pub(&self, e: u32, r: Reg, data: &[u8]) -> (Result<u16, ErrorKind>, Reg) {
        self.decode_entry_slow(e, r, data)
    }

    #[cold]
    #[inline(never)]
    fn decode_entry_slow(&self, e: u32, mut r: Reg, data: &[u8]) -> (Result<u16, ErrorKind>, Reg) {""",
    )

    # 2. src/runs.rs: expose prepare_fused / finish_fused on Runs
    swap(
        dst / "runs.rs",
        """    /// Read-only records for the experimental cells kernel; format unchanged.
    #[cfg(not(feature = "moonshot"))]
    pub(crate) fn records(&self) -> &[u16] {""",
        """    /// Prepare `Runs` for direct fused entropy+RLE2+MTF emission.
    #[inline]
    pub(crate) fn prepare_fused(&mut self) -> &mut Vec<u16> {
        self.trusted = false;
        self.len = 0;
        self.runs.clear();
        &mut self.runs
    }

    /// Mark `Runs` as completed and trusted after direct fused emission.
    #[inline]
    pub(crate) fn finish_fused(&mut self, counts: [u32; 256], n: usize) {
        self.counts = counts;
        self.len = n;
        self.trusted = n < (1 << 24);
    }

    /// Read-only records for the experimental cells kernel; format unchanged.
    #[cfg(not(feature = "moonshot"))]
    pub(crate) fn records(&self) -> &[u16] {""",
    )

    # 3. src/open.rs: add fold_from_bits_f3 on OpenCellsOf
    swap(
        dst / "open.rs",
        """        Outcome::Done(n)
    }
}

/// One pass over the run records checking whether the block fits within `cap`""",
        """        Outcome::Done(n)
    }

    /// Arm F3: stream directly from Huffman bitstream -> L1d chunk -> AVX2 MTF -> FoldSink -> OpenCells.
    /// Zero `syms: Vec<u16>`, zero heap bitmaps, zero `runs: Vec<u16>`, zero `CAP=127` cut/re-merge.
    /// Returns:
    /// - `Ok(Some(n))` if decoded directly by OpenCells into `buf`
    /// - `Ok(None)` if block is not eligible/admitted by OpenCells (caller falls back from block start)
    /// - `Err(ErrorKind)` on bitstream or MTF error
    pub(crate) fn fold_from_bits_f3(
        &mut self,
        br: &mut crate::bits::Bits,
        hdr: &crate::fused_entropy::ParsedHeader,
        sc: &mut crate::fused_entropy::F1Scratch,
        buf: &mut Vec<u8>,
    ) -> Result<Option<usize>, crate::ErrorKind> {
        use crate::runs::fold;
        let bound = hdr.max_len;
        if bound > fold::MAX_LEN {
            return Ok(None);
        }
        let p = hdr.orig_ptr;
        let strips = bound / (LIMIT as usize + 1) + 2;
        let room = bound + bound / 16 + 64;
        if buf.capacity() < room {
            buf.reserve_exact(room - buf.len());
        }
        buf.resize(bound + INLINE, 0);
        let mut sink = FoldSink {
            pass: self.open.begin_folded(&mut buf[..], bound as u32, strips),
            p,
            c: 0,
            pos: 0,
            width: 0,
        };
        let refused = if FORCED {
            usize::MAX
        } else {
            fold::refused(bound)
        };
        let Some((n, records)) = crate::fused_entropy::stream_f1_into_sink(br, hdr, sc, &mut sink, refused)? else {
            return Ok(None);
        };
        sink.flush();
        let pass = sink.pass;
        let ns = pass.ns;
        let (f, heads, over) = (pass.f, pass.queues.heads(), pass.queues.over());
        if p as usize >= n {
            return Err(crate::ErrorKind::BadOrigPtr);
        }
        if over || ns > strips {
            return Ok(None);
        }
        let Some(cap) = Self::cap(records, n, p) else {
            return Ok(None);
        };
        if f.m > cap.m || ns > cap.strips {
            return Ok(None);
        }
        let (stats, mark, bits) = self
            .open
            .finish_with::<true, true, { outq::FOLD_CHUNK }, { outq::FOLD_STRIDE }>(
                &f,
                ns,
                &[],
                n as u32,
                p,
                LIMIT,
                &buf[..],
                &heads,
            );
        self.open.walk(n, stats.retained, mark, bits, buf);
        Ok(Some(n))
    }
}

/// One pass over the run records checking whether the block fits within `cap`""",
    )

    # 4. src/lib.rs: expose pub mod fused_entropy, pub mod fused_system, and pub(crate) finish/column helpers
    swap(
        dst / "lib.rs",
        "pub mod runs;",
        "pub mod fused_entropy;\npub mod fused_system;\npub mod runs;",
    )
    swap(
        dst / "lib.rs",
        "fn column<I: bwt::InverseBwt>(",
        "pub(crate) fn column<I: bwt::InverseBwt>(",
    )
    swap(
        dst / "lib.rs",
        "fn finish(",
        "pub(crate) fn finish(",
    )

    # Optional Flat+Tour overlay (reusing exact #3070 sentinel.rs + flat_arena.rs to test composition!)
    if with_flat_tour:
        pvr = ROOT / "research" / "composition-probes" / "pool-vs-reader-regime"
        shutil.copy(pvr / "sentinel.rs", dst / "open" / "sentinel.rs")
        shutil.copy(pvr / "flat_arena.rs", dst / "open" / "flat_arena.rs")
        swap(
            dst / "open.rs",
            "    lanes: lanes::Arena,",
            "    lanes: lanes::Arena,\n    tour: sentinel::Arena,",
        )
        swap(
            dst / "open.rs",
            "        let use_lanes = self.predecessor.is_none()",
            """        if self.tour.try_walk(
            &mut self.edges[..m],
            self.predecessor.is_none() && self.extra.is_empty(),
            mark,
            bits,
            &self.inline16,
            &self.lens,
            &self.spelling,
            n,
            out,
        ) {
            return;
        }
        let use_lanes = self.predecessor.is_none()""",
        )
        swap(
            dst / "open.rs",
            "mod lanes;",
            "mod flat_arena;\nmod lanes;\nmod sentinel;",
        )
        # Apply Flat arena patch identical to pool-vs-reader-regime/build.py
        swap(
            dst / "open.rs",
            """        let mut dict = dict::Dict::new();""",
            """        let mut dict = flat_arena::FlatDict::new();""",
        )
        # Check if Dict::new exists or how pool-vs-reader-regime patches flat; let's inspect if needed
    return dst


def build_variant(name: str, with_flat_tour: bool = False):
    """Build the isolated fat-LTO rlib and driver binary for a variant."""
    src = prepare_tree(name, with_flat_tour=with_flat_tour)
    rlib = OUT / f"libmibz2_{name}.rlib"
    call(
        [
            "rustc",
            *COMMON_FLAGS,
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
    variants = sys.argv[1:] or ["stock"]
    for v in variants:
        if v == "ft":
            build_variant("ft", with_flat_tour=True)
        else:
            build_variant(v, with_flat_tour=False)
