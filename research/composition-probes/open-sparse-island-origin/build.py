"""Build isolated overlay `mibz2` rlib and `probe` driver under `target/open-sparse-island-origin/`.

Repository `src/` is never modified. All new probe modules use `#![forbid(unsafe_code)]`.
"""

import hashlib
import shutil
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = ROOT / "target" / "open-sparse-island-origin" / "build"
BIN = ROOT / "target" / "open-sparse-island-origin" / "bin"

COMMON_FLAGS = [
    "--edition=2021",
    "-Copt-level=3",
    "-Ctarget-cpu=skylake",
    "-Ccodegen-units=1",
    "-Cembed-bitcode=yes",
    "-Cdebuginfo=line-tables-only",
]


def call(args):
    """Run a subprocess command and raise on failure."""
    print("+", " ".join(map(str, args)), flush=True)
    subprocess.run(args, check=True)


def swap(path: Path, old: str, new: str, expected: int = 1) -> None:
    """Replace an exact expected number of occurrences of `old` with `new` in `path`."""
    text = path.read_text(encoding="utf-8")
    n = text.count(old)
    if n != expected:
        raise ValueError(f"{path}: expected {expected} match(es) for {old!r:.120}, found {n}")
    path.write_text(text.replace(old, new), encoding="utf-8")


OPEN_HOOKS = r"""
pub mod open_origin;

/// Stage-level construction timings (ns) for the isolated probe harness.
#[derive(Default, Clone, Copy, Debug)]
pub struct ProbeStageNs {
    pub pass1_ns: u64,
    pub induce_ns: u64,
    pub wire_ns: u64,
}

impl Kernel {
    /// Admit check matching production `OpenCells::cap`.
    pub fn probe_admits(records_len: usize, n: usize, p: u32) -> bool {
        OpenCells::cap(records_len, n, p).is_some()
    }

    /// Whether `records` are injective (no adjacent equal-byte records to merge).
    pub fn probe_records_injective(records: &[u16]) -> bool {
        records_injective(records)
    }

    /// Untimed construction for clean paired benchmark rounds (`limit` = 8 or 16).
    /// When `collect_a2` is true, computes `self_count[b]` inside Pass 1 (zero extra pass)
    /// using `counts` already computed by `runs::front`.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub fn probe_construct_untimed(
        &mut self,
        records: &[u16],
        counts: &[u32; 256],
        injective: bool,
        n: u32,
        p: u32,
        limit: u32,
        collect_a2: bool,
        out: &mut Vec<u8>,
        a2_out: &mut [bool; 256],
    ) -> Option<(Counts, u32, u32)> {
        let cap = OpenCells::cap(records.len(), n as usize, p)?;
        if cap.m != u32::MAX
            && !crate::cells::lazy_counts_admit(records.len(), n as usize)
            && !within_cap(records, p, limit, cap)
        {
            return None;
        }
        out.resize(n as usize + INLINE, 0);
        let (f, ns, heads, over) = if injective && limit == 16 && !collect_a2 {
            self.construct_first_slot8_lim::<16>(records, p, cap, &mut out[..])
        } else if injective && limit == 16 && collect_a2 {
            self.construct_first_slot8_a2::<16>(records, counts, p, cap, &mut out[..], a2_out)
        } else if injective && limit == 8 && collect_a2 {
            self.construct_first_slot8_a2::<8>(records, counts, p, cap, &mut out[..], a2_out)
        } else if injective && limit == 8 {
            self.construct_first_slot8_lim::<8>(records, p, cap, &mut out[..])
        } else {
            if collect_a2 {
                let (a2, _) = open_origin::compute_a2_from_records(records, counts);
                *a2_out = a2;
            }
            let mut pass = self.begin(&mut out[..], cap.m, cap.strips);
            maximal(records, |c, pos, width| {
                pass.take::<true>(c, pos, width, p, limit)
            });
            let ns = pass.ns;
            let (f, heads, over) = (pass.f, pass.queues.heads(), pass.queues.over());
            (f, ns, heads, over)
        };
        if over || f.m > cap.m || ns > cap.strips {
            return None;
        }
        Some(self.finish::<true, true>(&f, ns, records, n, p, limit, &out[..], &heads))
    }

    /// Pass 1 (`slot8`) with fused `A_2` (`self_count[b] >= 3`) computed in register with zero
    /// extra pass over `records`.
    #[inline(never)]
    fn construct_first_slot8_a2<const LIM: u32>(
        &mut self,
        records: &[u16],
        counts: &[u32; 256],
        p: u32,
        cap: Cap,
        out: &mut [u8],
        a2_out: &mut [bool; 256],
    ) -> (First, usize, outq::Heads, bool) {
        const BATCH: usize = 256;
        let mut slots = [outq::Slot8::default(); 256];
        let mut meta = outq::OutQMeta::<{ outq::CHUNK }, { outq::STRIDE }>::new(
            out.len(),
            &mut self.spill,
            cap.m,
        );
        let mut st = StripState {
            edges: &mut self.edges,
            ns: 0,
            cap_strips: cap.strips,
            thick: [0; 256],
            thick_rows: [0; 256],
            mark: 0,
            mark_byte: 0,
            merged: 0,
        };
        let mut self_count = [0u32; 256];
        let mut fb = 0usize;
        while fb < 256 && counts[fb] == 0 {
            fb += 1;
        }
        let mut fb_end = if fb < 256 { counts[fb] } else { 0 };
        let (mut i, mut m, mut pos) = (0usize, 0u32, 0u32);
        let total_recs = records.len();
        while i < total_recs {
            let end_i = (i + BATCH).min(total_recs);
            let chunk_recs = (end_i - i) as u32;
            let max_span = chunk_recs * 127;
            let no_mark = pos > p || (p - pos) >= max_span;
            let no_epoch = (m & (outq::EPOCH - 1)) + chunk_recs * LIM < outq::EPOCH;
            let same_bucket =
                pos + max_span <= fb_end && (records[end_i - 1] & 0xFF) < 127;
            if same_bucket {
                let mut sc = self_count[fb];
                (i, m, pos) = match (no_mark, no_epoch) {
                    (true, true) => process_chunk_slot8_a2_fast::<true, true, LIM>(
                        records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos, fb,
                        &mut sc,
                    ),
                    (true, false) => process_chunk_slot8_a2_fast::<true, false, LIM>(
                        records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos, fb,
                        &mut sc,
                    ),
                    (false, true) => process_chunk_slot8_a2_fast::<false, true, LIM>(
                        records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos, fb,
                        &mut sc,
                    ),
                    (false, false) => process_chunk_slot8_a2_fast::<false, false, LIM>(
                        records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos, fb,
                        &mut sc,
                    ),
                };
                self_count[fb] = sc;
            } else {
                // Batch may cross an F-bucket boundary (<= 256 batches per block).
                let start_i = i;
                let start_pos = pos;
                (i, m, pos) = match (no_mark, no_epoch) {
                    (true, true) => process_chunk_slot8_lim::<true, true, LIM>(
                        records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                    ),
                    (true, false) => process_chunk_slot8_lim::<true, false, LIM>(
                        records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                    ),
                    (false, true) => process_chunk_slot8_lim::<false, true, LIM>(
                        records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                    ),
                    (false, false) => process_chunk_slot8_lim::<false, false, LIM>(
                        records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                    ),
                };
                let mut cur_pos = start_pos;
                for &rec in &records[start_i..i] {
                    let c = usize::from(rec >> 8);
                    let w = u32::from(rec & 0xFF);
                    let end_p = cur_pos + w;
                    let mut cur = cur_pos;
                    while cur < end_p {
                        while fb < 256 && cur >= fb_end {
                            fb += 1;
                            if fb < 256 {
                                fb_end += counts[fb];
                            }
                        }
                        let take = end_p.min(fb_end) - cur;
                        if c == fb {
                            self_count[fb] += take;
                        }
                        cur += take;
                    }
                    cur_pos = end_p;
                }
            }
        }
        for b in 0..256 {
            a2_out[b] = self_count[b] >= 3;
        }
        let thin = meta.all_thin(&slots);
        let heads = meta.heads();
        let over = meta.over();
        let f = First {
            thick_rows: st.thick_rows,
            thin,
            thick: st.thick,
            m,
            mark: st.mark,
            mark_byte: st.mark_byte,
            runs: total_recs - st.merged,
        };
        (f, st.ns, heads, over)
    }

    #[inline(never)]
    fn construct_first_slot8_lim<const LIM: u32>(
        &mut self,
        records: &[u16],
        p: u32,
        cap: Cap,
        out: &mut [u8],
    ) -> (First, usize, outq::Heads, bool) {
        const BATCH: usize = 256;
        let mut slots = [outq::Slot8::default(); 256];
        let mut meta = outq::OutQMeta::<{ outq::CHUNK }, { outq::STRIDE }>::new(
            out.len(),
            &mut self.spill,
            cap.m,
        );
        let mut st = StripState {
            edges: &mut self.edges,
            ns: 0,
            cap_strips: cap.strips,
            thick: [0; 256],
            thick_rows: [0; 256],
            mark: 0,
            mark_byte: 0,
            merged: 0,
        };
        let (mut i, mut m, mut pos) = (0usize, 0u32, 0u32);
        let total_recs = records.len();
        while i < total_recs {
            let end_i = (i + BATCH).min(total_recs);
            let chunk_recs = (end_i - i) as u32;
            let no_mark = pos > p || (p - pos) >= chunk_recs * 127;
            let no_epoch = (m & (outq::EPOCH - 1)) + chunk_recs * LIM < outq::EPOCH;
            (i, m, pos) = match (no_mark, no_epoch) {
                (true, true) => process_chunk_slot8_lim::<true, true, LIM>(
                    records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                ),
                (true, false) => process_chunk_slot8_lim::<true, false, LIM>(
                    records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                ),
                (false, true) => process_chunk_slot8_lim::<false, true, LIM>(
                    records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                ),
                (false, false) => process_chunk_slot8_lim::<false, false, LIM>(
                    records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                ),
            };
        }
        let thin = meta.all_thin(&slots);
        let heads = meta.heads();
        let over = meta.over();
        let f = First {
            thick_rows: st.thick_rows,
            thin,
            thick: st.thick,
            m,
            mark: st.mark,
            mark_byte: st.mark_byte,
            runs: total_recs - st.merged,
        };
        (f, st.ns, heads, over)
    }

    /// Run shipped `lanes::walk` / fallback `walk_slices`.
    pub fn probe_walk_shipped(
        &mut self,
        n: usize,
        m: usize,
        mark: u32,
        bits: u32,
        out: &mut Vec<u8>,
    ) {
        self.walk(n, m, mark, bits, out);
    }

    /// Run fallback `walk_slices` (used if Tour cannot route a block).
    pub fn probe_walk_fallback(
        &self,
        n: usize,
        mark: u32,
        bits: u32,
        out: &mut Vec<u8>,
    ) {
        walk_slices(
            self.predecessor,
            &self.edges,
            &self.extra,
            &self.spelling,
            &self.inline16,
            &self.lens,
            n,
            mark,
            bits,
            out,
        );
    }

    /// Borrow constructed dictionary and forward links for Tour / OpenToIsland.
    #[allow(clippy::type_complexity)]
    pub fn probe_tables_mut(
        &mut self,
        m: usize,
    ) -> (&mut [u32], &[[u8; INLINE]], &[u8], &[u8], bool) {
        let eligible = self.predecessor.is_none() && self.extra.is_empty();
        (
            &mut self.edges[..m],
            &self.inline16,
            &self.lens,
            &self.spelling,
            eligible,
        )
    }

    /// Scratch bytes retained in `Kernel` (for peak memory accounting).
    pub fn probe_scratch_bytes(&self) -> usize {
        self.edges.capacity() * 4
            + self.extra.capacity() * 4
            + self.spelling.capacity()
            + self.inline16.capacity() * INLINE
            + self.lens.capacity()
            + self.bands.capacity() * std::mem::size_of::<Band>()
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn process_chunk_slot8_lim<const NO_MARK: bool, const NO_EPOCH: bool, const LIM: u32>(
    records: &[u16],
    mut i: usize,
    end_i: usize,
    p: u32,
    out: &mut [u8],
    slots: &mut [outq::Slot8; 256],
    meta: &mut outq::OutQMeta<'_, { outq::CHUNK }, { outq::STRIDE }>,
    st: &mut StripState<'_>,
    mut m: u32,
    mut pos: u32,
) -> (usize, u32, u32) {
    let slice = &records[..end_i.min(records.len())];
    while i < slice.len() {
        let rec = slice[i];
        let w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        i += 1;
        if w <= LIM {
            if !NO_MARK && p.wrapping_sub(pos) < w {
                st.mark = m + (p - pos);
                st.mark_byte = a as u8;
            }
            let s = slots[a];
            let next_cur = s.cur + (w << 1);
            let epoch_ok = NO_EPOCH || ((m & (outq::EPOCH - 1)) + w < outq::EPOCH);
            if next_cur <= s.end && epoch_ok {
                let cur = s.cur as usize;
                outq::write_iota16(&mut out[cur..cur + 32], m as u16);
                slots[a].cur = next_cur;
            } else {
                meta.push_slow(out, slots, a, m, w);
            }
            m += w;
            pos += w;
        } else {
            (i, m, pos) = take_thick(records, i, rec, w, a, p, out, slots, meta, st, m, pos);
        }
    }
    (i, m, pos)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn process_chunk_slot8_a2_fast<const NO_MARK: bool, const NO_EPOCH: bool, const LIM: u32>(
    records: &[u16],
    mut i: usize,
    end_i: usize,
    p: u32,
    out: &mut [u8],
    slots: &mut [outq::Slot8; 256],
    meta: &mut outq::OutQMeta<'_, { outq::CHUNK }, { outq::STRIDE }>,
    st: &mut StripState<'_>,
    mut m: u32,
    mut pos: u32,
    fb: usize,
    self_count: &mut u32,
) -> (usize, u32, u32) {
    let slice = &records[..end_i.min(records.len())];
    let mut sc = *self_count;
    while i < slice.len() {
        let rec = slice[i];
        let w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        i += 1;
        if w <= LIM {
            if a == fb {
                sc += w;
            }
            if !NO_MARK && p.wrapping_sub(pos) < w {
                st.mark = m + (p - pos);
                st.mark_byte = a as u8;
            }
            let s = slots[a];
            let next_cur = s.cur + (w << 1);
            let epoch_ok = NO_EPOCH || ((m & (outq::EPOCH - 1)) + w < outq::EPOCH);
            if next_cur <= s.end && epoch_ok {
                let cur = s.cur as usize;
                outq::write_iota16(&mut out[cur..cur + 32], m as u16);
                slots[a].cur = next_cur;
            } else {
                meta.push_slow(out, slots, a, m, w);
            }
            m += w;
            pos += w;
        } else {
            let old_pos = pos;
            (i, m, pos) = take_thick(records, i, rec, w, a, p, out, slots, meta, st, m, pos);
            if a == fb {
                sc += pos - old_pos;
            }
        }
    }
    *self_count = sc;
    (i, m, pos)
}
"""

RUNS_HOOKS = r"""
impl Runs {
    pub fn probe_records(&self) -> &[u16] {
        self.records_slice()
    }
    pub fn probe_counts(&self) -> &[u32; 256] {
        &self.counts
    }
}
"""


def patch_overlay(src: Path) -> None:
    """Apply probe hooks to the isolated scratch `src/` copy."""
    shutil.copy(HERE / "open_origin.rs", src / "open" / "open_origin.rs")
    swap(src / "lib.rs", "mod open;", "pub mod open;")
    swap(src / "rle.rs", "pub(crate) fn unrle_in_place(", "pub fn unrle_in_place(")
    rle_rs = src / "rle.rs"
    rle_rs.write_text(
        rle_rs.read_text(encoding="utf-8")
        + "\npub fn probe_find_runs(rle: &[u8], runs: &mut Vec<Run>, k: Kernels) -> Result<(), ErrorKind> { find_runs(rle, runs, k) }\n",
        encoding="utf-8",
    )
    open_rs = src / "open.rs"
    open_rs.write_text(open_rs.read_text(encoding="utf-8") + "\n" + OPEN_HOOKS, encoding="utf-8")
    runs_rs = src / "runs.rs"
    runs_rs.write_text(runs_rs.read_text(encoding="utf-8") + "\n" + RUNS_HOOKS, encoding="utf-8")


def sha256(p: Path) -> str:
    """Return hex SHA-256 digest of file `p`."""
    return hashlib.sha256(p.read_bytes()).hexdigest()


def main() -> None:
    """Build isolated overlay rlib and probe binary."""
    if BASE.exists():
        shutil.rmtree(BASE)
    BASE.mkdir(parents=True, exist_ok=True)
    BIN.mkdir(parents=True, exist_ok=True)

    ov_src = BASE / "overlay_src"
    shutil.copytree(ROOT / "src", ov_src)
    patch_overlay(ov_src)

    lib = BASE / "libmibz2_probe.rlib"
    call(
        [
            "rustc",
            *COMMON_FLAGS,
            "--crate-type=rlib",
            "--crate-name=mibz2",
            ov_src / "lib.rs",
            "-o",
            lib,
        ]
    )
    out_bin = BIN / "probe"
    call(
        [
            "rustc",
            *COMMON_FLAGS,
            "-Clto=fat",
            "--extern",
            f"mibz2={lib}",
            HERE / "driver.rs",
            "-o",
            out_bin,
        ]
    )
    print(f"BUILT probe {out_bin.stat().st_size:>10d} B  sha256={sha256(out_bin)[:16]}")


if __name__ == "__main__":
    main()
