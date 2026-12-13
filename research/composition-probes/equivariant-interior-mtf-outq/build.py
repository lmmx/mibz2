#!/usr/bin/env python3
"""Build isolated equivariant-interior-mtf-outq overlay binaries outside repository `src/`."""

import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BUILD = ROOT / "target" / "eq-probe" / "build"
BIN = ROOT / "target" / "eq-probe" / "bin"

COMMON_FLAGS = [
    "--edition=2021",
    "-Copt-level=3",
    "-Ccodegen-units=1",
    "-Cdebuginfo=line-tables-only",
    "--cfg",
    'feature="mtf-fold"',
]


def call(args):
    print("+", " ".join(map(str, args)), flush=True)
    subprocess.run(args, check=True)


def swap(path: Path, old: str, new: str, expected: int = 1) -> None:
    text = path.read_text(encoding="utf-8")
    n = text.count(old)
    if n != expected:
        raise ValueError(f"{path}: expected {expected} match(es) for {old!r:.120}, found {n}")
    path.write_text(text.replace(old, new), encoding="utf-8")


def patch_overlay(src: Path) -> None:
    # 1. Copy zero-unsafe eq_outq.rs into open/
    shutil.copy(HERE / "eq_outq.rs", src / "open" / "eq_outq.rs")

    # 2. Export pub(crate) hooks on src/open.rs for eq_outq.rs (no logic changes to shipped code)
    open_rs = src / "open.rs"
    swap(open_rs, "mod outq;", "pub(crate) mod eq_outq;\nmod outq;")
    swap(open_rs, "struct Band(u64);", "pub(crate) struct Band(u64);")
    swap(open_rs, "    fn end(self) -> u32 {", "    pub(crate) fn end(self) -> u32 {")
    swap(open_rs, "    fn dst(self) -> u32 {", "    pub(crate) fn dst(self) -> u32 {")
    swap(open_rs, "    fn code(self) -> u32 {", "    pub(crate) fn code(self) -> u32 {")
    swap(open_rs, "    edges: Vec<u32>,", "    pub(crate) edges: Vec<u32>,")
    swap(open_rs, "    extra: Vec<u32>,", "    pub(crate) extra: Vec<u32>,")
    swap(open_rs, "    bands: Vec<Band>,", "    pub(crate) bands: Vec<Band>,")
    swap(open_rs, "    spelling: Vec<u8>,", "    pub(crate) spelling: Vec<u8>,")
    swap(open_rs, "    offsets: Vec<u32>,", "    pub(crate) offsets: Vec<u32>,")
    swap(open_rs, "    lens: Vec<u8>,", "    pub(crate) lens: Vec<u8>,")
    swap(open_rs, "    endpoint: endpoint::Endpoint,\n    predecessor: Option<u32>,", "    endpoint: endpoint::Endpoint,\n    pub(crate) predecessor: Option<u32>,")
    swap(open_rs, "    fn walk(", "    pub(crate) fn walk(")
    swap(open_rs, "    open: Kernel,", "    pub(crate) open: Kernel,")
    swap(open_rs, "    fallback: Segmented,", "    pub(crate) fallback: Segmented,")

    # 3. Export pub(crate) flush_pub on huff::Patches and pub(crate) fields on block::ScanScratch
    huff_rs = src / "huff.rs"
    swap(
        huff_rs,
        "    fn flush(&mut self, chunk: &[u8], syms: &mut Vec<u16>) {",
        "    pub(crate) fn flush_pub(&mut self, chunk: &[u8], syms: &mut Vec<u16>) { self.flush(chunk, syms); }\n    fn flush(&mut self, chunk: &[u8], syms: &mut Vec<u16>) {",
    )

    block_rs = src / "block.rs"
    swap(block_rs, "    runs: Box<[(u8, u16); MAX_SELECTORS]>,", "    pub(crate) runs: Box<[(u8, u16); MAX_SELECTORS]>,")
    swap(block_rs, "    tables: Box<[Huff; MAX_GROUPS]>,", "    pub(crate) tables: Box<[Huff; MAX_GROUPS]>,")
    swap(block_rs, "    chunk: Box<[u8; CHUNK_LEN]>,", "    pub(crate) chunk: Box<[u8; CHUNK_LEN]>,")
    swap(block_rs, "    patches: Box<Patches>,", "    pub(crate) patches: Box<Patches>,")

    header_helper = """
#[derive(Clone, Copy, Debug)]
pub struct EqBlockHeader {
    pub crc: u32,
    pub orig_ptr: u32,
    pub seq_to_unseq: [u8; 256],
    pub eob: u16,
    pub max_len: usize,
    pub n_runs: usize,
}

pub(crate) fn read_header_for_eq(
    br: &mut Bits,
    level: u32,
    scratch: &mut ScanScratch,
) -> Result<EqBlockHeader, ErrorKind> {
    let magic = (br.bits(24) as u64) << 24 | br.bits(24) as u64;
    if magic != BLOCK_MAGIC {
        return Err(ErrorKind::BadBlockMagic);
    }
    let crc = br.bits(32);
    if br.bit() {
        return Err(ErrorKind::Randomised);
    }
    let orig_ptr = br.bits(24);
    let max_len = 100_000 * level as usize;
    if orig_ptr as usize > 10 + max_len {
        return Err(ErrorKind::BadOrigPtr);
    }
    let (data, mut r) = br.parts();
    let in_use16 = r.bits(data, 16) as u16;
    let mut seq_to_unseq = [0u8; 256];
    let mut n_in_use = 0usize;
    for i in 0..16 {
        if in_use16 & (0x8000 >> i) != 0 {
            let mut w = (r.bits(data, 16) as u16).reverse_bits();
            let base_b = (i * 16) as u8;
            while w != 0 {
                let tz = w.trailing_zeros() as u8;
                w &= w - 1;
                seq_to_unseq[n_in_use] = base_b + tz;
                n_in_use += 1;
            }
        }
    }
    if n_in_use == 0 {
        br.set(r);
        return Err(ErrorKind::NoSymbols);
    }
    let alpha = n_in_use + 2;
    let n_groups = r.bits(data, 3) as usize;
    if !(2..=MAX_GROUPS).contains(&n_groups) {
        br.set(r);
        return Err(ErrorKind::BadGroups);
    }
    let n_sel = r.bits(data, 15) as usize;
    if n_sel < 1 {
        br.set(r);
        return Err(ErrorKind::BadSelectors);
    }
    let (n_runs, used_groups) = match read_selectors(&mut r, data, n_groups, n_sel, &mut scratch.runs) {
        Ok(v) => v,
        Err(k) => {
            br.set(r);
            return Err(k);
        }
    };
    let build_pairs = n_sel >= PAIR_GATE_SEL;
    let build_triples = n_sel >= TRIPLE_GATE_SEL;
    let mut lens = [0u8; MAX_ALPHA];
    for g in 0..n_groups {
        if let Err(k) = read_lengths(&mut r, data, &mut lens[..alpha]) {
            br.set(r);
            return Err(k);
        }
        if (used_groups >> g) & 1 != 0 {
            scratch.tables[g].build_into(&lens[..alpha], build_pairs, build_triples);
        }
    }
    br.set(r);
    Ok(EqBlockHeader {
        crc,
        orig_ptr,
        seq_to_unseq,
        eob: (alpha - 1) as u16,
        max_len,
        n_runs,
    })
}
"""
    block_rs.write_text(block_rs.read_text(encoding="utf-8") + header_helper, encoding="utf-8")

    # 4. Expose pub(crate) fields on runs::Runs for settle_and_decode_segmented
    runs_rs = src / "runs.rs"
    swap(runs_rs, "    runs: Vec<u16>,", "    pub(crate) runs: Vec<u16>,")
    swap(runs_rs, "    counts: [u32; 256],", "    pub(crate) counts: [u32; 256],")
    swap(runs_rs, "    len: usize,", "    pub(crate) len: usize,")
    swap(runs_rs, "    trusted: bool,", "    pub(crate) trusted: bool,")
    swap(runs_rs, "    pub(crate) fn records(&self) -> &[u16] {", "    pub fn records(&self) -> &[u16] {")

    # 5. Expose thin public research entry points on src/lib.rs for driver.rs and test_edge.rs
    lib_rs = src / "lib.rs"
    swap(lib_rs, "mod open;", "pub mod open;")
    api_add = """
pub mod eq_probe_api {
    use crate::block::{EqBlockHeader, ScanScratch, Symbols};
    use crate::bwt::Segmented;
    use crate::open::eq_outq::{
        self, EqDecodeStats, EqRelabelSeg, EqSegment,
    };
    pub use crate::open::OpenCells;
    use crate::runs::Runs;
    use crate::{ErrorKind, Kernels};

    pub use crate::open::eq_outq::seq_to_unseq_injective;

    pub fn open_try_run_stock(
        oc: &mut OpenCells,
        recs: &[u16],
        injective: bool,
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
    ) -> bool {
        let Some(cap) = OpenCells::cap(recs.len(), n, p) else {
            return false;
        };
        oc.open
            .try_run_with::<true, true>(recs, injective, n, p, crate::open::LIMIT, cap, out)
            .is_some()
    }

    pub fn open_fold_stock(
        oc: &mut OpenCells,
        b: &mut Symbols,
        runs_scratch: &mut Runs,
        k: Kernels,
        out: &mut Vec<u8>,
    ) -> crate::runs::fold::Outcome {
        let mut kept = Vec::new();
        let res = oc.fold(b, runs_scratch, out, k, &mut |_, s| kept = s);
        if !kept.is_empty() {
            b.syms = kept;
        }
        res
    }

    pub fn eq_zero_revisit_decode<const C: usize, const STRIDE: usize>(
        b: &Symbols,
        cuts: &[usize],
        oc: &mut OpenCells,
        segs: &mut Vec<EqSegment<C, STRIDE>>,
        out: &mut Vec<u8>,
    ) -> Result<(EqDecodeStats, u64), ErrorKind> {
        let p_cnt = cuts.len() - 1;
        while segs.len() < p_cnt {
            segs.push(EqSegment::new());
        }
        let t0 = std::time::Instant::now();
        for k in 0..p_cnt {
            let slice = &b.syms[cuts[k]..cuts[k + 1]];
            segs[k].exec(slice, b.eob, b.max_len, k == 0);
        }
        let seg_ns = t0.elapsed().as_nanos() as u64;
        let stats = eq_outq::settle_and_decode_open(&segs[..p_cnt], b, &mut oc.open, out)?;
        Ok((stats, seg_ns))
    }

    pub fn eq_zero_revisit_decode_par<const C: usize, const STRIDE: usize>(
        b: &Symbols,
        cuts: &[usize],
        oc: &mut OpenCells,
        segs: &mut Vec<EqSegment<C, STRIDE>>,
        out: &mut Vec<u8>,
    ) -> Result<(EqDecodeStats, u64), ErrorKind> {
        let p_cnt = cuts.len() - 1;
        while segs.len() < p_cnt {
            segs.push(EqSegment::new());
        }
        let t0 = std::time::Instant::now();
        if p_cnt >= 2 {
            let mid = p_cnt / 2;
            let (left, right) = segs[..p_cnt].split_at_mut(mid);
            std::thread::scope(|s| {
                s.spawn(|| {
                    for k in 0..mid {
                        let slice = &b.syms[cuts[k]..cuts[k + 1]];
                        left[k].exec(slice, b.eob, b.max_len, k == 0);
                    }
                });
                for (j, seg) in right.iter_mut().enumerate() {
                    let k = mid + j;
                    let slice = &b.syms[cuts[k]..cuts[k + 1]];
                    seg.exec(slice, b.eob, b.max_len, false);
                }
            });
        } else {
            segs[0].exec(&b.syms[cuts[0]..cuts[1]], b.eob, b.max_len, true);
        }
        let seg_ns = t0.elapsed().as_nanos() as u64;
        let stats = eq_outq::settle_and_decode_open(&segs[..p_cnt], b, &mut oc.open, out)?;
        Ok((stats, seg_ns))
    }

    pub fn eq_relabel_decode_open(
        b: &Symbols,
        cuts: &[usize],
        oc: &mut OpenCells,
        segs: &mut Vec<EqRelabelSeg>,
        recs_buf: &mut Vec<u16>,
        out: &mut Vec<u8>,
    ) -> Result<(bool, usize, u64, u64), ErrorKind> {
        let p_cnt = cuts.len() - 1;
        while segs.len() < p_cnt {
            segs.push(EqRelabelSeg::default());
        }
        let t0 = std::time::Instant::now();
        for k in 0..p_cnt {
            let slice = &b.syms[cuts[k]..cuts[k + 1]];
            segs[k].exec(slice, b.eob, b.max_len, k == 0);
        }
        let seg_ns = t0.elapsed().as_nanos() as u64;
        let t1 = std::time::Instant::now();
        let mut counts = [0u32; 256];
        let n = eq_outq::settle_relabel_records(&segs[..p_cnt], b, recs_buf, &mut counts)?;
        let relabel_ns = t1.elapsed().as_nanos() as u64;
        let inj = seq_to_unseq_injective(b);
        let admitted = open_try_run_stock(oc, recs_buf, inj, n, b.orig_ptr, out);
        Ok((admitted, n, seg_ns, relabel_ns))
    }

    pub fn eq_relabel_decode_segmented_par(
        b: &Symbols,
        cuts: &[usize],
        seg_bwt: &mut Segmented,
        runs: &mut Runs,
        segs: &mut Vec<EqRelabelSeg>,
        k: Kernels,
        parallel: bool,
        out: &mut Vec<u8>,
    ) -> Result<(usize, u64, u64), ErrorKind> {
        let p_cnt = cuts.len() - 1;
        while segs.len() < p_cnt {
            segs.push(EqRelabelSeg::default());
        }
        let t0 = std::time::Instant::now();
        if parallel && p_cnt >= 2 {
            let mid = p_cnt / 2;
            let (left, right) = segs[..p_cnt].split_at_mut(mid);
            std::thread::scope(|s| {
                s.spawn(|| {
                    for j in 0..mid {
                        left[j].exec(&b.syms[cuts[j]..cuts[j + 1]], b.eob, b.max_len, j == 0);
                    }
                });
                for (j, seg) in right.iter_mut().enumerate() {
                    let idx = mid + j;
                    seg.exec(&b.syms[cuts[idx]..cuts[idx + 1]], b.eob, b.max_len, false);
                }
            });
        } else {
            for j in 0..p_cnt {
                segs[j].exec(&b.syms[cuts[j]..cuts[j + 1]], b.eob, b.max_len, j == 0);
            }
        }
        let seg_ns = t0.elapsed().as_nanos() as u64;
        let t1 = std::time::Instant::now();
        let n = eq_outq::settle_and_decode_segmented(&segs[..p_cnt], b, seg_bwt, runs, k, out)?;
        let inv_ns = t1.elapsed().as_nanos() as u64;
        Ok((n, seg_ns, inv_ns))
    }

    pub fn stream_huff_packets_pub(
        data: &[u8],
        bit_start: u64,
        level: u32,
        scan: &mut ScanScratch,
        packet_syms: usize,
        on_packet: impl FnMut(usize, Vec<u16>),
    ) -> Result<(u64, EqBlockHeader), ErrorKind> {
        eq_outq::stream_huff_packets(data, bit_start, level, scan, packet_syms, on_packet)
    }

    pub fn settle_segments_pub<const C: usize, const STRIDE: usize>(
        segs: &[EqSegment<C, STRIDE>],
        b: &Symbols,
        oc: &mut OpenCells,
        out: &mut Vec<u8>,
    ) -> Result<EqDecodeStats, ErrorKind> {
        eq_outq::settle_and_decode_open(segs, b, &mut oc.open, out)
    }

    pub fn alloc_segments<const C: usize, const STRIDE: usize>(n: usize) -> Vec<EqSegment<C, STRIDE>> {
        (0..n).map(|_| EqSegment::new()).collect()
    }

    pub fn alloc_relabel_segments(n: usize) -> Vec<EqRelabelSeg> {
        (0..n).map(|_| EqRelabelSeg::default()).collect()
    }

    pub fn exec_one_segment<const C: usize, const STRIDE: usize>(
        seg: &mut EqSegment<C, STRIDE>,
        syms: &[u16],
        eob: u16,
        max_len: usize,
        is_first: bool,
    ) {
        seg.exec(syms, eob, max_len, is_first);
    }

    pub fn finish_rle1_crc(out: &mut Vec<u8>, expected_crc: u32, k: Kernels) -> Result<u32, ErrorKind> {
        let mut rruns = Vec::new();
        let mut stage = Vec::new();
        let crc = crate::rle::unrle_in_place(out, &mut rruns, &mut stage, k)?;
        if crc != expected_crc {
            return Err(ErrorKind::BlockCrc {
                stored: expected_crc,
                computed: crc,
            });
        }
        Ok(crc)
    }

    pub type SegPool<const C: usize, const STRIDE: usize> = Vec<EqSegment<C, STRIDE>>;
    pub type RelabelPool = Vec<EqRelabelSeg>;
    pub type Stats = EqDecodeStats;
}
"""
    lib_rs.write_text(lib_rs.read_text(encoding="utf-8") + api_add, encoding="utf-8")


def main() -> None:
    if BUILD.exists():
        shutil.rmtree(BUILD)
    BUILD.mkdir(parents=True)
    BIN.mkdir(parents=True, exist_ok=True)

    src = BUILD / "src"
    shutil.copytree(ROOT / "src", src)
    patch_overlay(src)

    rlib = BUILD / "libmibz2.rlib"
    call([
        "rustc",
        *COMMON_FLAGS,
        "--crate-name", "mibz2",
        "--crate-type", "lib",
        str(src / "lib.rs"),
        "-o", str(rlib),
    ])

    for name in ("test_edge", "driver"):
        rs = HERE / f"{name}.rs"
        if rs.exists():
            call([
                "rustc",
                *COMMON_FLAGS,
                str(rs),
                "--extern", f"mibz2={rlib}",
                "-o", str(BIN / name),
            ])


if __name__ == "__main__":
    main()
