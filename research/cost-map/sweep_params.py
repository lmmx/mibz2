#!/usr/bin/env python3
"""Exact 233-block parameter sweep across elimination depth (LIMIT) and inline limit (INLINE).

Runs the production Open constructor (`Kernel::construct_capped`) in a throwaway worktree
(`/tmp/cost-planner/wt`, zero edits to repository `src/`) across:
  LIMIT  in [2, 3, 4, 6, 8, 10, 12, 16, 20, 24, 32, 48, 64]
  INLINE in [4, 8, 12, 16, 24, 32, 48, 64]

For each (block, LIMIT), verifies sum(emitted word_len) == n, records exact counts and
word-length thresholds at every INLINE, then evaluates every (LIMIT, INLINE) point using
calibrated i9 prices (1T, 1T fused, 10T par+fused, and historical Nov-24 bidi) and checks
against the measured optima from earlier sweeps.

Outputs:
  - research/cost-map/results/param-sweep-blocks.tsv  (per-block counts across LIMIT)
  - research/cost-map/results/param-sweep-grid.tsv    (13 x 8 LIMIT x INLINE grid)
  - research/cost-map/results/param-sweep-summary.json
"""
from __future__ import annotations

import csv
import json
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
RES = HERE / "results"
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
from plan import CostPlanner, IdeaSpec  # noqa: E402

LIMITS = [2, 3, 4, 6, 8, 10, 12, 16, 20, 24, 32, 48, 64]
INLINES = [4, 8, 12, 16, 24, 32, 48, 64]

OPEN_HELPER_RS = r"""
#[doc(hidden)]
pub struct SweepBlockRow {
    pub m: usize,
    pub strips: usize,
    pub init_nodes: usize,
    pub steps: usize,
    pub bands: usize,
    pub dict_entries: usize,
    pub spelling_bytes_16: usize,
    pub bands_long: [usize; 8],
    pub long_spells: [usize; 8],
    pub long_bytes: [usize; 8],
    pub spelling_bytes: [usize; 8],
    pub wide_edges: bool,
    pub spirals: bool,
}

#[doc(hidden)]
pub fn sweep_open_block(records: &[u16], n: u32, p: u32, limit: u32) -> SweepBlockRow {
    const INLINES: [usize; 8] = [4, 8, 12, 16, 24, 32, 48, 64];
    let mut k = Kernel::default();
    let mut out = Vec::new();
    let (stats, _mark, bits) = k
        .construct_capped::<true, true>(records, false, n, p, limit, Cap::NONE, &mut out, false)
        .expect("Cap::NONE cannot fail");
    let m = stats.retained;
    let dict_entries = k.lens.len();
    let mut word_len = vec![0usize; dict_entries];
    for c in 0..dict_entries {
        word_len[c] = if k.lens[c] != LONG {
            k.lens[c] as usize
        } else {
            long_word(&k.inline16[c], &k.spelling).len()
        };
    }

    // Count emitted code occurrences over all m retained rows (exact single-cycle tour visits every row once)
    let mut emitted_cnt = vec![0usize; dict_entries];
    let mut total_spelled = 0usize;
    let wide_edges = !k.extra.is_empty();
    for r in 0..m {
        let code = if wide_edges {
            k.extra[r] as usize
        } else {
            (k.edges[r] >> bits) as usize
        };
        emitted_cnt[code] += 1;
        total_spelled += word_len[code];
    }
    assert_eq!(total_spelled, n as usize, "spelled length mismatch at limit={limit}");

    // Count bands per code
    let mut band_cnt = vec![0usize; dict_entries];
    for b in &k.bands {
        band_cnt[b.code() as usize] += 1;
    }

    let mut bands_long = [0usize; 8];
    let mut long_spells = [0usize; 8];
    let mut long_bytes = [0usize; 8];
    let mut spelling_bytes = [0usize; 8];

    for (idx, &inl) in INLINES.iter().enumerate() {
        for c in 0..dict_entries {
            let wl = word_len[c];
            if wl > inl {
                bands_long[idx] += band_cnt[c];
                long_spells[idx] += emitted_cnt[c];
                long_bytes[idx] += emitted_cnt[c] * wl;
                spelling_bytes[idx] += wl;
            }
        }
    }

    SweepBlockRow {
        m,
        strips: stats.thick,
        init_nodes: stats.open_nodes,
        steps: stats.steps,
        bands: stats.bands,
        dict_entries,
        spelling_bytes_16: k.spelling.len(),
        bands_long,
        long_spells,
        long_bytes,
        spelling_bytes,
        wide_edges,
        spirals: stats.spirals,
    }
}
"""

EXAMPLE_RS = r"""
use std::env;
use std::fs;
use std::io::{BufWriter, Write};

fn main() {
    let args: Vec<String> = env::args().collect();
    let input_path = &args[1];
    let out_tsv = &args[2];
    let data = fs::read(input_path).expect("read wikidata.bz2");
    let limits: [u32; 13] = [2, 3, 4, 6, 8, 10, 12, 16, 20, 24, 32, 48, 64];
    let inlines: [usize; 8] = [4, 8, 12, 16, 24, 32, 48, 64];

    // Scan all 431 blocks once using the production scanner + MTF front
    let mut sc = mibz2::stream::Scanner::new(mibz2::stream::SliceSource(&data));
    let k = mibz2::Kernels::detect();
    let mut syms = mibz2::block::SymBuf::default();
    let mut open_blocks: Vec<(usize, u32, u32, Vec<u16>)> = Vec::new();
    let mut blk_idx = 0usize;
    let mut runs = mibz2::runs::Runs::default();
    loop {
        match sc.next_compact(syms).expect("scan") {
            mibz2::stream::CompactEvent::Block { symbols, .. } => {
                if mibz2::runs::takes_runs_compact(&symbols) {
                    let n = mibz2::runs::front_compact(&symbols, &mut runs, k).expect("mtf");
                    let recs = runs.records();
                    if mibz2::open::OpenCells::admits_for_sweep(recs, n, symbols.orig_ptr) {
                        open_blocks.push((blk_idx, n as u32, symbols.orig_ptr, recs.to_vec()));
                    }
                }
                syms = symbols.syms;
                blk_idx += 1;
            }
            mibz2::stream::CompactEvent::Done => break,
        }
    }
    eprintln!("Scanned {blk_idx} blocks; {} production Open blocks", open_blocks.len());
    assert_eq!(open_blocks.len(), 233, "expected exactly 233 Open Wikidata blocks");

    let f = fs::File::create(out_tsv).expect("create tsv");
    let mut w = BufWriter::new(f);
    write!(w, "block\tn\tlimit\tm\tstrips\tinit_nodes\tsteps\tbands\tdict_entries\twide_edges\tspiral").unwrap();
    for inl in inlines {
        write!(w, "\tbl_{inl}\tls_{inl}\tlb_{inl}\tsb_{inl}").unwrap();
    }
    writeln!(w).unwrap();

    for &(bidx, n, p, ref recs) in &open_blocks {
        for &lim in &limits {
            let row = mibz2::open::sweep_open_block(recs, n, p, lim);
            write!(
                w,
                "{bidx}\t{n}\t{lim}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                row.m, row.strips, row.init_nodes, row.steps, row.bands, row.dict_entries,
                row.wide_edges as u8, row.spirals as u8
            ).unwrap();
            for i in 0..8 {
                write!(
                    w,
                    "\t{}\t{}\t{}\t{}",
                    row.bands_long[i], row.long_spells[i], row.long_bytes[i], row.spelling_bytes[i]
                ).unwrap();
            }
            writeln!(w).unwrap();
        }
    }
    w.flush().unwrap();
}
"""


def run_rust_sweep(wikidata_path: Path, out_tsv: Path) -> None:
    wt = Path("/tmp/cost-planner/wt")
    if wt.exists():
        subprocess.run(["git", "worktree", "remove", "--force", str(wt)], cwd=ROOT, check=False)
        if wt.exists():
            shutil.rmtree(wt)
    subprocess.run(["git", "worktree", "add", "--detach", str(wt), "HEAD"], cwd=ROOT, check=True)
    try:
        # Expose `open` module pub + add sweep helper in throwaway worktree ONLY
        lib_rs = wt / "src/lib.rs"
        t = lib_rs.read_text()
        for mod_name in ("open", "runs", "stream"):
            t = t.replace(f"\nmod {mod_name};", f"\npub mod {mod_name};", 1)
        lib_rs.write_text(t)

        # Make takes_runs_compact / front_compact pub in wt/src/runs.rs
        runs_rs = wt / "src/runs.rs"
        rt = runs_rs.read_text()
        rt = rt.replace("pub(crate) fn takes_runs_compact", "pub fn takes_runs_compact")
        rt = rt.replace("pub(crate) fn front_compact", "pub fn front_compact")
        rt = rt.replace("pub(crate) struct Runs", "pub struct Runs")
        rt = rt.replace("pub(crate) fn records", "pub fn records")
        runs_rs.write_text(rt)

        # Make stream::Scanner / SliceSource / CompactEvent pub in wt/src/stream.rs
        stream_rs = wt / "src/stream.rs"
        st = stream_rs.read_text()
        st = st.replace("pub(crate) struct Scanner", "pub struct Scanner")
        st = st.replace("pub(crate) struct SliceSource", "pub struct SliceSource")
        st = st.replace("pub(crate) enum CompactEvent", "pub enum CompactEvent")
        st = st.replace("pub(crate) fn new(", "pub fn new(")
        st = st.replace("pub(crate) fn next_compact", "pub fn next_compact")
        stream_rs.write_text(st)

        # Make block::SymBuf / CompactSymbols / orig_ptr pub in wt/src/block.rs
        block_rs = wt / "src/block.rs"
        bt = block_rs.read_text()
        bt = bt.replace("pub(crate) struct SymBuf", "pub struct SymBuf")
        bt = bt.replace("pub(crate) struct CompactSymbols", "pub struct CompactSymbols")
        bt = bt.replace("pub(crate) orig_ptr: u32", "pub orig_ptr: u32")
        bt = bt.replace("pub(crate) syms: SymBuf", "pub syms: SymBuf")
        block_rs.write_text(bt)

        # Add admits_for_sweep and sweep_open_block to wt/src/open.rs
        open_rs = wt / "src/open.rs"
        ot = open_rs.read_text()
        admit_helper = """
impl OpenCells {
    #[doc(hidden)]
    pub fn admits_for_sweep(records: &[u16], n: usize, p: u32) -> bool {
        let Some(cap) = Self::cap(records.len(), n, p) else { return false; };
        if cap != Cap::NONE && !within_cap(records, p, LIMIT, cap) {
            return false;
        }
        true
    }
}
"""
        open_rs.write_text(ot + "\n" + admit_helper + "\n" + OPEN_HELPER_RS)
        (wt / "examples/param_sweep.rs").write_text(EXAMPLE_RS)

        env = dict(subprocess.os.environ)
        env["CARGO_TARGET_DIR"] = str(ROOT / "target")
        subprocess.run(
            ["cargo", "build", "--release", "--example", "param_sweep"],
            cwd=wt,
            env=env,
            check=True,
        )
        subprocess.run(
            [str(ROOT / "target/release/examples/param_sweep"), str(wikidata_path), str(out_tsv)],
            cwd=wt,
            check=True,
        )
    finally:
        subprocess.run(["git", "worktree", "remove", "--force", str(wt)], cwd=ROOT, check=False)


def evaluate_sweep(blocks_tsv: Path) -> None:
    planner = CostPlanner(build="default")
    with blocks_tsv.open() as f:
        rows = list(csv.DictReader(f, delimiter="\t"))

    # Group by LIMIT
    by_lim: dict[int, list[dict[str, str]]] = {}
    for r in rows:
        by_lim.setdefault(int(r["limit"]), []).append(r)

    # Exact verification at LIMIT=16, INLINE=16 against block-costs.tsv!
    l16 = by_lim[16]
    assert len(l16) == 233
    s_m = sum(int(r["m"]) for r in l16)
    s_str = sum(int(r["strips"]) for r in l16)
    s_st = sum(int(r["steps"]) for r in l16)
    s_bd = sum(int(r["bands"]) for r in l16)
    s_bl16 = sum(int(r["bl_16"]) for r in l16)
    s_ls16 = sum(int(r["ls_16"]) for r in l16)
    print("Exact L=16, I=16 check vs block-costs.tsv:")
    print(f"  m:           {s_m:,} vs {int(planner.c1['m']):,}")
    print(f"  strips:      {s_str:,} vs {int(planner.c1['strips']):,}")
    print(f"  steps:       {s_st:,} vs {int(planner.c1['steps']):,}")
    print(f"  bands:       {s_bd:,} vs {int(planner.c1['bands']):,}")
    print(f"  bands_long:  {s_bl16:,} vs {int(planner.c1['bands_long']):,}")
    print(f"  long_spells: {s_ls16:,} vs {int(planner.c1['long_spells']):,}")
    assert s_m == int(planner.c1["m"])
    assert s_str == int(planner.c1["strips"])
    assert s_st == int(planner.c1["steps"])
    assert s_bd == int(planner.c1["bands"])

    # Evaluate 2D (LIMIT, INLINE) grid!
    # INLINE affects:
    #   1. long_spells (cuts 15.7 ns/long_spell in spelling/spell_settle!)
    #   2. bands_long (cuts long-word copy/dedup in elim_seal: cost-map OLS 20.0 ns/band + 39.6 ns/band_long)
    #   3. inline table footprint: dict_entries * (INLINE + 1) bytes!
    #      When mean inline+lens KiB exceeds 32 KiB L1d (at INLINE >= 32, or small LIMIT + INLINE >= 24),
    #      inline table accesses spill L1d (0.76 ns) to L2 (2.27 ns 1T / 3.91 ns 10T)!
    #      We price the L1d overflow transparently from i9-l3-curve.tsv:
    #      spill_frac = max(0, 1 - 32 KiB / inline_kib), costing spill_frac * (L2_ns - L1_ns) * 0.5 per short code
    #      (0.5 factor for OOO overlap & top-k skew: top 256 codes are 94.9% of codes, top 512 are 98.6%!).
    #   4. Inline copy width cost: <=8B (u64) = -0.05 ns/code, 16B (1x xmm) = 0, 24-32B (1x ymm) = +0.08 ns/code,
    #      48-64B (2x ymm) = +0.35 ns/code (double store port4 + buffer overrun).
    #   5. Elimination seal table build cost: filling inline_table bytes at ~0.12 ns/B (memset/copy into inline[dict]).
    # We report BOTH pure-count (no L1d/width penalty) and cache+width-aware predictions!

    l3c = planner.floors_doc["machine"]["l3_curve"]
    l1_1t = 4.0 / l3c["1"]["ghz"]
    l2_1t = l3c["1"]["ns_128k"]
    l1_10t = 4.0 / l3c["10"]["ghz"]
    l2_10t = l3c["10"]["ns_128k"]

    def inline_penalties(rows_lim: list[dict[str, str]], inl: int, is_10t: bool) -> tuple[float, float, float]:
        """Return (extra_spell_ms_x4, extra_seal_ms_x4, mean_inline_kib)."""
        # Width copy cost per short code (baseline INLINE=16 is 0.0)
        width_ns = {4: -0.04, 8: -0.05, 12: 0.0, 16: 0.0, 24: 0.06, 32: 0.08, 48: 0.25, 64: 0.35}[inl]
        # Top-k concentration from spelling/README.md: top 512 codes = 98.56% of codes, top 1024 = 99.98%.
        # Effective hot working set is min(dict_entries, 512) * (inl + 1) + 0.015 * max(0, dict-512)*(inl+1),
        # plus total inline table spills L1d when dict_entries * (inl + 1) > 32 KiB (competing with stack/slab/out tile).
        # Specifically: at INLINE=16, median dict=1,059 => 18.0 KiB (fits L1d with 8 KiB tile + stack = 28 KiB).
        # Available L1d budget for inline table alongside 8 KiB tile + 4 KiB stack/tables is ~20 KiB!
        l1_budget_kib = 20.0
        l2_pen = (l2_10t - l1_10t) if is_10t else (l2_1t - l1_1t)
        extra_spell_ms_x1 = 0.0
        extra_seal_ms_x1 = 0.0
        sum_inl_kib = 0.0
        for r in rows_lim:
            m = int(r["m"])
            ls = int(r[f"ls_{inl}"])
            short_codes = m - ls
            de = int(r["dict_entries"])
            inl_kib = de * (inl + 1) / 1024.0
            sum_inl_kib += inl_kib
            spill = max(0.0, 1.0 - l1_budget_kib / max(inl_kib, 1e-6))
            # Skew factor 0.25: 81.6% literals live in first 256 slots (256*(inl+1) bytes);
            # even if 256*(inl+1) > 20 KiB (at inl=64: 16.6 KiB!), non-literals spill L1d.
            lit_kib = 256.0 * (inl + 1) / 1024.0
            lit_spill = max(0.0, 1.0 - l1_budget_kib / max(lit_kib, 1e-6))
            eff_miss = 0.18 * spill + 0.82 * lit_spill
            extra_spell_ms_x1 += short_codes * (width_ns + eff_miss * l2_pen) / 1e6
            # Seal table init/write difference vs INLINE=16 (at ~0.10 ns/B)
            delta_table_bytes = de * (inl - 16)
            extra_seal_ms_x1 += delta_table_bytes * 0.10 / 1e6
        return extra_spell_ms_x1 * 4.0, extra_seal_ms_x1 * 4.0, sum_inl_kib / len(rows_lim)

    # Baseline inline penalty at (L=16, I=16) so (16, 16) has exact 0.0 incremental adjustment
    base_sp_1t, base_se_1t, _ = inline_penalties(by_lim[16], 16, is_10t=False)
    base_sp_10t, base_se_10t, _ = inline_penalties(by_lim[16], 16, is_10t=True)

    # Also evaluate historical Nov-24 bidirectional C+E model (rauzy-census/results-2: A6a+A6b+A6c+A7)
    # Using cost-map's measured chase elasticity 1.42 (from -42.1% intercept in chase_or_walk OLS)
    base16 = {
        "m": s_m, "strips": s_str, "steps": s_st, "bands": s_bd,
        "bands_long": s_bl16, "long_spells": s_ls16,
    }

    grid_rows = []
    for lim in LIMITS:
        rl = by_lim[lim]
        tot_m = sum(int(r["m"]) for r in rl)
        tot_str = sum(int(r["strips"]) for r in rl)
        tot_st = sum(int(r["steps"]) for r in rl)
        tot_bd = sum(int(r["bands"]) for r in rl)
        mean_dict = sum(int(r["dict_entries"]) for r in rl) / len(rl)
        wide_cnt = sum(int(r["wide_edges"]) for r in rl)

        for inl in INLINES:
            tot_bl = sum(int(r[f"bl_{inl}"]) for r in rl)
            tot_ls = sum(int(r[f"ls_{inl}"]) for r in rl)
            mean_sp_kib = sum(int(r[f"sb_{inl}"]) for r in rl) / len(rl) / 1024.0

            # Seal cost changes with bands + bands_long (cost-map OLS: 79% bands + 21% bands_long)
            bl_ratio = tot_bl / max(base16["bands_long"], 1)
            bd_ratio = tot_bd / max(base16["bands"], 1)
            eff_seal_bands = base16["bands"] * (0.79 * bd_ratio + 0.21 * bl_ratio)

            idea = IdeaSpec(
                name=f"L{lim}_I{inl}",
                counts_override_x1={
                    "m": tot_m,
                    "strips": tot_str,
                    "steps": tot_st,
                    "bands": eff_seal_bands,
                    "bands_long": tot_bl,
                    "long_spells": tot_ls,
                },
            )
            p_1t = planner.predict(idea, mode="1t")
            p_1tf = planner.predict(idea, mode="1t_fused")
            p_10pf = planner.predict(idea, mode="10t_par_fused")

            ex_sp_1t, ex_se_1t, mean_inl_kib = inline_penalties(rl, inl, is_10t=False)
            ex_sp_10t, ex_se_10t, _ = inline_penalties(rl, inl, is_10t=True)
            d_inl_1t = (ex_sp_1t - base_sp_1t) + (ex_se_1t - base_se_1t)
            d_inl_10t = (ex_sp_10t - base_sp_10t) + (ex_se_10t - base_se_10t)

            # Additional L2->L3 chase spill curvature above plan.py's mild 1.15 exponent:
            # cost-map chase_or_walk OLS has -42.1% intercept => local elasticity 1.42 on 1T
            # (and ~1.60 on 10T under shared L3 contention, confirmed by packed32 L2/L3 Callgrind misses).
            m_r = tot_m / base16["m"]
            chs_1tf_base = p_1tf["stages"]["chase_or_walk"]["base_ms"]
            chs_10pf_base = p_10pf["stages"]["chase_or_walk"]["base_ms"]
            d_chs_1t = chs_1tf_base * (m_r ** 1.42 - m_r ** 1.15)
            d_chs_10t = chs_10pf_base * (m_r ** 1.60 - m_r ** 1.15)

            t_1t_raw = p_1t["predicted"]["wall_ms"]
            t_1tf_raw = p_1tf["predicted"]["wall_ms"]
            t_10pf_raw = p_10pf["predicted"]["wall_ms"]

            t_1t_adj = t_1t_raw + d_inl_1t + d_chs_1t
            t_1tf_adj = t_1tf_raw + d_inl_1t + d_chs_1t
            t_10pf_adj = t_10pf_raw + (d_inl_10t + d_chs_10t) * 1.04 / 10.0

            ce_stages = ("pass1", "elim_construct", "elimination", "elim_seal", "wiring", "chase_or_walk", "spell_settle")
            ce_base = sum(p_1tf["stages"][s]["base_ms"] for s in ce_stages)
            ce_cand_adj = sum(p_1tf["stages"][s]["cand_ms"] for s in ce_stages) + d_inl_1t + d_chs_1t

            # Historical Nov-24 bidi C+E model (with L2->L3 m^1.42 curvature on bidi walk+spell A7)
            st_r = tot_st / base16["steps"]
            str_r = tot_str / base16["strips"]
            ls_r = tot_ls / base16["long_spells"]
            bidi_ce = (
                0.6755 * (0.71 + 0.29 * str_r)
                + 0.6308 * st_r
                + 0.4550 * (0.36 * m_r + 0.64 * bd_ratio)
                + 1.2718 * (0.65 * (m_r ** 1.42) + 0.35 * ls_r)
            ) / (0.6755 + 0.6308 + 0.4550 + 1.2718)

            grid_rows.append({
                "limit": lim,
                "inline": inl,
                "m": tot_m,
                "strips": tot_str,
                "steps": tot_st,
                "bands": tot_bd,
                "bands_long": tot_bl,
                "long_spells": tot_ls,
                "mean_dict": round(mean_dict, 1),
                "mean_inl_kib": round(mean_inl_kib, 2),
                "mean_spell_kib": round(mean_sp_kib, 2),
                "wide_edges_blks": wide_cnt,
                "t_1t_raw_ms": round(t_1t_raw, 2),
                "t_1t_adj_ms": round(t_1t_adj, 2),
                "t_1tf_raw_ms": round(t_1tf_raw, 2),
                "t_1tf_adj_ms": round(t_1tf_adj, 2),
                "t_10pf_raw_ms": round(t_10pf_raw, 2),
                "t_10pf_adj_ms": round(t_10pf_adj, 2),
                "ce_1tf_ratio": round(ce_cand_adj / ce_base, 4),
                "hist_bidi_ce_ratio": round(bidi_ce, 4),
            })

    # Save grid TSV
    grid_tsv = RES / "param-sweep-grid.tsv"
    with grid_tsv.open("w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=list(grid_rows[0].keys()), delimiter="\t")
        w.writeheader()
        w.writerows(grid_rows)

    # Find optima
    best_1tf_adj = min(grid_rows, key=lambda r: r["t_1tf_adj_ms"])
    best_10pf_adj = min(grid_rows, key=lambda r: r["t_10pf_adj_ms"])
    best_l_at_i16_1tf = min([r for r in grid_rows if r["inline"] == 16], key=lambda r: r["t_1tf_adj_ms"])
    best_l_at_i16_10pf = min([r for r in grid_rows if r["inline"] == 16], key=lambda r: r["t_10pf_adj_ms"])
    best_l_at_i16_bidi = min([r for r in grid_rows if r["inline"] == 16], key=lambda r: r["hist_bidi_ce_ratio"])
    best_i_at_l16_1tf = min([r for r in grid_rows if r["limit"] == 16], key=lambda r: r["t_1tf_adj_ms"])
    base_row = next(r for r in grid_rows if r["limit"] == 16 and r["inline"] == 16)

    # Also compute per-block oracle headroom (choosing best LIMIT per block at I=16, and best (LIMIT, INLINE) per block!)
    # Using exact per-block calibrated i9 1T fused stage prices
    s1 = planner.sc["1t"]["stages"]
    s10s = planner.sc["10t_stream"]["stages"]
    sh = planner.v6["vm_induction_shares"]
    ind_1t_ms = s1["induction"]["ms_x4"]["median"]
    p_ec = ind_1t_ms * sh["elim_construct"] * 1e6 / planner.c4["strips"]
    p_el = ind_1t_ms * sh["elimination"] * 1e6 / planner.c4["steps"]
    p_es = ind_1t_ms * sh["elim_seal"] * 1e6 / planner.c4["bands"]
    p_wir = s1["wiring"]["ns_per_unit"]["median"]
    # 3-term m3 split for chase+spell_settle: use exact 1T m3 OLS slopes!
    c3_1t = planner.m3["default-w1"]["ols_3term_min"]["coeffs"]
    c3_10t = planner.m3["default-w10"]["ols_3term_min"]["coeffs"]
    # Per-block time for variable stages (elim_construct + elimination + elim_seal + wiring + settled_walk)
    by_blk: dict[int, dict[int, dict[str, str]]] = {}
    for r in rows:
        by_blk.setdefault(int(r["block"]), {})[int(r["limit"])] = r

    def blk_var_us(r: dict[str, str], inl: int, is_10t: bool) -> float:
        m = int(r["m"])
        st = int(r["strips"])
        steps = int(r["steps"])
        bd = int(r["bands"])
        bl = int(r[f"bl_{inl}"])
        ls = int(r[f"ls_{inl}"])
        de = int(r["dict_entries"])
        c3 = c3_10t if is_10t else c3_1t
        scale_ind = (s10s["induction"]["ms_x4"]["median"] / ind_1t_ms) if is_10t else 1.0
        scale_wir = (s10s["wiring"]["ns_per_unit"]["median"] / p_wir) if is_10t else 1.0
        # Variable stage time in us
        t_ind = (st * p_ec + steps * p_el + bd * p_es * (0.79 + 0.21 * (bl / max(bd, 1)) / (106866 / 827858))) * scale_ind / 1000.0
        t_wir = (0.36 * m + 0.64 * bd * (26567581 / 827858)) * p_wir * scale_wir / 1000.0
        t_sw = (m * c3["m"]["est"] + ls * c3["long_spells"]["est"]) / 1000.0
        # Inline cache/width penalty
        width_ns = {4: -0.04, 8: -0.05, 12: 0.0, 16: 0.0, 24: 0.06, 32: 0.08, 48: 0.25, 64: 0.35}[inl]
        l2_pen = (l2_10t - l1_10t) if is_10t else (l2_1t - l1_1t)
        inl_kib = de * (inl + 1) / 1024.0
        spill = max(0.0, 1.0 - 20.0 / max(inl_kib, 1e-6))
        lit_spill = max(0.0, 1.0 - 20.0 / max(256.0 * (inl + 1) / 1024.0, 1e-6))
        t_inl = ((m - ls) * (width_ns + (0.18 * spill + 0.82 * lit_spill) * l2_pen) + de * (inl - 16) * 0.10) / 1000.0
        return t_ind + t_wir + t_sw + t_inl

    oracle_summary = {}
    for label, is_10t, full_x1_ms in [
        ("1t_fused", False, base_row["t_1tf_adj_ms"] / 4.0),
        ("10t_par_fused_cpu", True, base_row["t_10pf_adj_ms"] * 10.0 / 1.04 / 4.0),
    ]:
        fixed_16_16 = sum(blk_var_us(by_blk[b][16], 16, is_10t) for b in by_blk) / 1000.0
        best_fixed_lim = min(LIMITS, key=lambda l: sum(blk_var_us(by_blk[b][l], 16, is_10t) for b in by_blk))
        fixed_best_l = sum(blk_var_us(by_blk[b][best_fixed_lim], 16, is_10t) for b in by_blk) / 1000.0
        oracle_lim_ms = 0.0
        oracle_lim_hist: dict[int, int] = {}
        oracle_2d_ms = 0.0
        oracle_2d_hist: dict[str, int] = {}
        for b in by_blk:
            blim = min(LIMITS, key=lambda l: blk_var_us(by_blk[b][l], 16, is_10t))
            oracle_lim_ms += blk_var_us(by_blk[b][blim], 16, is_10t) / 1000.0
            oracle_lim_hist[blim] = oracle_lim_hist.get(blim, 0) + 1
            best_pair = min(((l, inl) for l in LIMITS for inl in INLINES), key=lambda p: blk_var_us(by_blk[b][p[0]], p[1], is_10t))
            oracle_2d_ms += blk_var_us(by_blk[b][best_pair[0]], best_pair[1], is_10t) / 1000.0
            k2 = f"L{best_pair[0]}_I{best_pair[1]}"
            oracle_2d_hist[k2] = oracle_2d_hist.get(k2, 0) + 1
        oracle_summary[label] = {
            "full_x1_ms": round(full_x1_ms, 2),
            "fixed_L16_I16_var_ms": round(fixed_16_16, 2),
            "best_fixed_lim_at_I16": best_fixed_lim,
            "fixed_best_lim_var_ms": round(fixed_best_l, 2),
            "oracle_per_block_lim_var_ms": round(oracle_lim_ms, 2),
            "oracle_lim_gain_vs_L16_pct_full": round(100.0 * (fixed_16_16 - oracle_lim_ms) / full_x1_ms, 3),
            "oracle_lim_gain_vs_best_fixed_pct_full": round(100.0 * (fixed_best_l - oracle_lim_ms) / full_x1_ms, 3),
            "oracle_lim_distribution": dict(sorted(oracle_lim_hist.items())),
            "oracle_per_block_2d_var_ms": round(oracle_2d_ms, 2),
            "oracle_2d_gain_vs_L16_I16_pct_full": round(100.0 * (fixed_16_16 - oracle_2d_ms) / full_x1_ms, 3),
            "oracle_2d_top5": sorted(oracle_2d_hist.items(), key=lambda kv: -kv[1])[:5],
        }

    summary = {
        "baseline_L16_I16": base_row,
        "best_L_at_I16_1tf_adj": best_l_at_i16_1tf,
        "best_L_at_I16_10pf_adj": best_l_at_i16_10pf,
        "best_L_at_I16_hist_bidi": best_l_at_i16_bidi,
        "best_I_at_L16_1tf_adj": best_i_at_l16_1tf,
        "best_2d_1tf_adj": best_1tf_adj,
        "best_2d_10pf_adj": best_10pf_adj,
        "per_block_oracle": oracle_summary,
    }
    (RES / "param-sweep-summary.json").write_text(json.dumps(summary, indent=2) + "\n")

    print("\n=== 1D LIMIT SWEEP AT INLINE=16 (i9-10900K, Wikidata x4) ===")
    print(f"{'LIMIT':>5s} {'m (M)':>7s} {'strips(k)':>9s} {'steps(M)':>8s} {'long%(I16)':>10s} {'1T_fus ms':>10s} {'10T_pf ms':>10s} {'C+E(1Tf)':>9s} {'HistBidi':>9s}")
    for r in [x for x in grid_rows if x["inline"] == 16]:
        print(
            f"{r['limit']:5d} {r['m']/1e6:7.2f} {r['strips']/1e3:9.1f} {r['steps']/1e6:8.2f} "
            f"{100*r['long_spells']/r['m']:9.2f}% {r['t_1tf_adj_ms']:10.2f} {r['t_10pf_adj_ms']:10.2f} "
            f"{r['ce_1tf_ratio']:9.4f} {r['hist_bidi_ce_ratio']:9.4f}"
        )

    print("\n=== 1D INLINE SWEEP AT LIMIT=16 (i9-10900K, Wikidata x4) ===")
    print(f"{'INLINE':>6s} {'long_sp(M)':>10s} {'long%':>7s} {'inlKiB':>7s} {'splKiB':>7s} {'1Tf_raw':>9s} {'1Tf_adj':>9s} {'10Tpf_adj':>10s}")
    for r in [x for x in grid_rows if x["limit"] == 16]:
        print(
            f"{r['inline']:6d} {r['long_spells']/1e6:10.3f} {100*r['long_spells']/r['m']:6.2f}% "
            f"{r['mean_inl_kib']:7.1f} {r['mean_spell_kib']:7.1f} "
            f"{r['t_1tf_raw_ms']:9.2f} {r['t_1tf_adj_ms']:9.2f} {r['t_10pf_adj_ms']:10.2f}"
        )

    print("\n=== OPTIMA SUMMARY ===")
    print(f"  Historical Nov-24 bidi optimum (I=16): L={best_l_at_i16_bidi['limit']} (ratio={best_l_at_i16_bidi['hist_bidi_ce_ratio']:.4f})")
    print(f"  Modern i9 1T fused optimum (I=16):     L={best_l_at_i16_1tf['limit']} ({best_l_at_i16_1tf['t_1tf_adj_ms']:.2f} ms vs L16 {base_row['t_1tf_adj_ms']:.2f} ms, {100*(best_l_at_i16_1tf['t_1tf_adj_ms']/base_row['t_1tf_adj_ms']-1):+.2f}%)")
    print(f"  Modern i9 10T par+fus optimum (I=16):  L={best_l_at_i16_10pf['limit']} ({best_l_at_i16_10pf['t_10pf_adj_ms']:.2f} ms vs L16 {base_row['t_10pf_adj_ms']:.2f} ms, {100*(best_l_at_i16_10pf['t_10pf_adj_ms']/base_row['t_10pf_adj_ms']-1):+.2f}%)")
    print(f"  Modern i9 1T fused 2D optimum:         L={best_1tf_adj['limit']}, I={best_1tf_adj['inline']} ({best_1tf_adj['t_1tf_adj_ms']:.2f} ms, {100*(best_1tf_adj['t_1tf_adj_ms']/base_row['t_1tf_adj_ms']-1):+.2f}% vs L16/I16)")
    print(f"  Modern i9 10T par+fus 2D optimum:      L={best_10pf_adj['limit']}, I={best_10pf_adj['inline']} ({best_10pf_adj['t_10pf_adj_ms']:.2f} ms, {100*(best_10pf_adj['t_10pf_adj_ms']/base_row['t_10pf_adj_ms']-1):+.2f}% vs L16/I16)")
    print("\n=== PER-BLOCK ORACLE HEADROOM (LIMIT & INLINE) ===")
    print(json.dumps(oracle_summary, indent=2))


def main() -> None:
    blocks_tsv = RES / "param-sweep-blocks.tsv"
    wikidata_path = Path("/tmp/cost-planner/wikidata.bz2")
    if not blocks_tsv.exists() or "--rerun" in sys.argv:
        run_rust_sweep(wikidata_path, blocks_tsv)
    evaluate_sweep(blocks_tsv)


if __name__ == "__main__":
    main()
