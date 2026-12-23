#!/usr/bin/env python3
"""Apply the research hooks to a THROWAWAY v0.5.35 tree: overlay.py TREE. Never src/ itself.

- src/open.rs: the admission constants become process-wide settings (defaults as shipped).
- src/placed/contiguous.rs: each plan and finish job's wall time, keyed by the block's stored CRC.
- examples/adm.rs: the driver.
"""
import pathlib
import shutil
import sys

tree = pathlib.Path(sys.argv[1])
here = pathlib.Path(__file__).resolve().parent


def sub(rel, pairs):
    p = tree / rel
    t = p.read_text()
    for old, new in pairs:
        assert t.count(old) == 1, (rel, t.count(old), old[:70])
        t = t.replace(old, new)
    p.write_text(t)


sub("src/open.rs", [
    # band 0 sends every block to Segmented without a scan or a first pass
    ("        } else if crate::cells::lazy_counts_admit(records, n) {\n            if records",
     "        } else if crate::adm::band() == 0 {\n            None\n"
     "        } else if crate::cells::lazy_counts_admit(records, n) {\n            if records"),
    ("            m: DENSE_M.min((n as u64 * DENSE_M_RATIO.0 / DENSE_M_RATIO.1) as u32),\n",
     "            m: crate::adm::m_cap(n),\n"),
    ("            if records * OPEN_OUTRIGHT.1 < n * OPEN_OUTRIGHT.0 {\n",
     "            if records * 1000 < n * crate::adm::outright() {\n"),
    ("        } else if records * 64 >= n && records * OPEN_BAND.1 < n * OPEN_BAND.0 {\n",
     "        } else if records * 64 >= n && records * 1000 < n * crate::adm::band() {\n"),
])
sub("src/lib.rs", [("pub(crate) mod demand_zero;" if "pub(crate) mod demand_zero;" in (tree / "src/lib.rs").read_text()
                     else "mod demand_zero;", "mod demand_zero;\n#[doc(hidden)]\npub mod adm;")])
(tree / "src/adm.rs").write_text('''//! Research settings and per-job times (throwaway overlay)
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;
static M_ABS: AtomicU32 = AtomicU32::new(256_000);
static M_MILLE: AtomicU32 = AtomicU32::new(270);
static OUTRIGHT: AtomicUsize = AtomicUsize::new(100);
static BAND: AtomicUsize = AtomicUsize::new(210);
pub static REUSE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static HITS: AtomicUsize = AtomicUsize::new(4096);
pub(crate) fn hits() -> usize {
    HITS.load(Relaxed)
}
pub static BUILT: AtomicUsize = AtomicUsize::new(0);
pub static REASONS: [AtomicUsize; 12] = [const { AtomicUsize::new(0) }; 12];
pub(crate) fn why(i: usize) {
    REASONS[i].fetch_add(1, Relaxed);
}
pub(crate) fn reuse() -> bool {
    REUSE.load(Relaxed)
}
pub static JOBS: Mutex<Vec<(u32, u8, u64, usize)>> = Mutex::new(Vec::new());
pub fn set(m_abs: u32, m_mille: u32, outright: usize, band: usize) {
    M_ABS.store(m_abs, Relaxed);
    M_MILLE.store(m_mille, Relaxed);
    OUTRIGHT.store(outright, Relaxed);
    BAND.store(band, Relaxed);
}
pub(crate) fn m_cap(n: usize) -> u32 {
    M_ABS.load(Relaxed).min((n as u64 * u64::from(M_MILLE.load(Relaxed)) / 1000) as u32)
}
pub(crate) fn outright() -> usize {
    OUTRIGHT.load(Relaxed)
}
pub(crate) fn band() -> usize {
    BAND.load(Relaxed)
}
/// kind 0: planned through Open's program, 1: planned otherwise, 2: finished
pub(crate) fn log(crc: u32, kind: u8, t: std::time::Instant, len: usize) {
    let ns = t.elapsed().as_nanos() as u64;
    JOBS.lock().unwrap().push((crc, kind, ns, len));
}
pub static CENSUS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static ROWS: Mutex<Vec<(u32, usize, usize, usize, usize)>> = Mutex::new(Vec::new());
/// (stored CRC, n, records, retained rows, strips), off unless CENSUS is set
pub(crate) fn census(crc: u32, recs: &[u16], n: usize) {
    if !CENSUS.load(Relaxed) {
        return;
    }
    let (mut i, mut m, mut s) = (0, 0, 0);
    while i < recs.len() {
        let c = recs[i] >> 8;
        let mut w = 0;
        while i < recs.len() && recs[i] >> 8 == c {
            w += usize::from(recs[i] & 0xff);
            i += 1;
        }
        if w <= 16 { m += w } else { s += 1 }
    }
    ROWS.lock().unwrap().push((crc, n, recs.len(), m, s));
}
pub fn direct(data: &[u8], workers: usize) -> Option<Vec<u8>> {
    crate::placed::contiguous::budget::attempt_budget(
        data, workers, crate::placed::contiguous::MAX_OUTPUT).map(|r| r.0)
}
''')
sub("src/placed/contiguous.rs", [
    ("            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;\n",
     "            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;\n"
     "            crate::adm::census(b.crc, s.runs.records(), n);\n"),
    ("                    let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;\n",
     "                    let t0 = std::time::Instant::now();\n"
     "                    let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;\n"
     "                    let open = buf.program.as_ref().is_some_and(|p| p.len != 0);\n"
     "                    crate::adm::log(plan.crc, u8::from(!open), t0, plan.len);\n"),
    ("                    if buf.finish(dst, k)? != stored {\n",
     "                    let t0 = std::time::Instant::now();\n"
     "                    let len = dst.len();\n"
     "                    let got = buf.finish(dst, k)?;\n"
     "                    crate::adm::log(stored, 2, t0, len);\n"
     "                    if got != stored {\n"),
])
shutil.copy2(here / "adm.rs", tree / "examples/adm.rs")
print("overlaid", tree)
