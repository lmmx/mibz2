//! CLI driver for verifying and pricing the one-turn winner-phase 3-ary tag-chain
//! prototype against scalar `induce_cells` + `write_owned` and shipped `mibz2::bwt::ForcedCells`
//! on real Wikidata blocks (`origin/bench-data` windows) and synthetic/exhaustive suites.

use cells_phase_tag_chain_writer::bands::{extract_bands, InitialBands};
use cells_phase_tag_chain_writer::phase_tag::{run_phase_tag, PhaseStats, TagMode};
use cells_phase_tag_chain_writer::scalar::{run_scalar, ScalarStats};
use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use mibz2::bwt::{ForcedCells, InverseBwt};
use mibz2::runs::{self, Runs};
use mibz2::Kernels;
use std::path::{Path, PathBuf};
use std::time::Instant;

struct WikiBlock {
    win_name: String,
    index: usize,
    n: usize,
    p: u32,
    runs: Runs,
    bands: InitialBands,
}

fn load_wikidata_blocks(dir_or_file: &Path, min_rows: usize) -> Vec<WikiBlock> {
    let mut paths: Vec<PathBuf> = if dir_or_file.is_file() {
        vec![dir_or_file.to_path_buf()]
    } else {
        std::fs::read_dir(dir_or_file)
            .expect("read windows dir")
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("bin"))
            .collect()
    };
    paths.sort();

    let kernels = Kernels::detect();
    let mut blocks = Vec::new();
    let mut global_idx = 0usize;

    for path in paths {
        let data = std::fs::read(&path).expect("read window");
        let win_name = path
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .to_string();
        let first = (0..data.len() as u64 * 8 - 48).find(|&b| {
            let mut br = Bits::at(&data, b);
            ((br.bits(24) as u64) << 24 | br.bits(24) as u64) == BLOCK_MAGIC
        });
        let Some(mut bit) = first else {
            continue;
        };
        let mut level = 9u32;
        let mut syms = Vec::new();
        loop {
            let mut br = Bits::at(&data, bit);
            let item = read_item(&mut br, level, syms);
            if br.overran() {
                break;
            }
            let end = br.bit_pos();
            match item {
                Ok(Item::Block(b)) => {
                    let mut r = Runs::default();
                    let n = runs::front(&b, &mut r, kernels).expect("runs::front");
                    if n >= min_rows {
                        let bands = extract_bands(r.records(), n, b.orig_ptr)
                            .expect("extract_bands");
                        blocks.push(WikiBlock {
                            win_name: win_name.clone(),
                            index: global_idx,
                            n,
                            p: b.orig_ptr,
                            runs: r,
                            bands,
                        });
                        global_idx += 1;
                    }
                    syms = b.syms;
                    bit = end;
                }
                Ok(Item::End(_)) => {
                    let at = end.div_ceil(8) as usize;
                    match data.get(at..at + 4) {
                        Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => {
                            level = (l - b'0') as u32;
                            bit = (at as u64 + 4) * 8;
                            syms = Vec::new();
                        }
                        _ => break,
                    }
                }
                Err(_) => break,
            }
        }
    }
    blocks
}

fn run_wikidata_benchmark(dir: &Path, min_rows: usize, csv_out: Option<&Path>) {
    let blocks = load_wikidata_blocks(dir, min_rows);
    eprintln!(
        "Loaded {} Wikidata blocks (min_rows={}) from {}",
        blocks.len(),
        min_rows,
        dir.display()
    );

    let kernels = Kernels::detect();
    let mut shipped = ForcedCells::default();

    let mut shipped_total_ns = 0u64;
    let mut scalar_agg = ScalarStats::default();
    let mut mode_aggs = [
        (TagMode::TernaryW16, PhaseStats::default()),
        (TagMode::TernaryNoW16, PhaseStats::default()),
        (TagMode::BinaryW16, PhaseStats::default()),
        (TagMode::NaryPhaseRecord, PhaseStats::default()),
    ];

    let mut csv_lines = Vec::new();
    csv_lines.push(
        "block,win,n,rr,cuts,shipped_ns,scalar_build_ns,scalar_induce_ns,scalar_write_ns,scalar_rules,scalar_arena_w,scalar_wcmds,t3w16_build_ns,t3w16_induce_ns,t3w16_write_ns,t3w16_phases,t3w16_kge2_cuts,t3w16_max_k,t3w16_bin_nodes,t3w16_tern_nodes,t3w16_tag_concats,t3w16_arena_w,t3w16_wcmds,t3w16_copied_bytes,t3w16_bdesc_reads,t3w16_loc_visits,t3w16_tag_apps,t3w16_pushes,t3now16_nodes,t3now16_wcmds,t3now16_total_ns,binw16_nodes,binw16_wcmds,binw16_total_ns,nary_recs,nary_losers,nary_total_ns"
            .to_string(),
    );

    let mut out_shipped = Vec::new();
    let mut out_scalar = Vec::new();
    let mut out_mode = Vec::new();

    for blk in &blocks {
        // 1. Shipped mibz2 ForcedCells (unsafe induce_cells + write_owned).
        out_shipped.clear();
        let ts0 = Instant::now();
        let ok = shipped.invert_runs(&blk.runs, blk.n, blk.p, &mut out_shipped, kernels);
        let ts1 = Instant::now();
        assert!(ok, "shipped ForcedCells failed on block {}", blk.index);
        let s_ns = (ts1 - ts0).as_nanos() as u64;
        shipped_total_ns += s_ns;

        // 2. Safe scalar comparator (induce_cells + write_owned).
        let sc = run_scalar(&blk.bands, blk.n, &mut out_scalar, None)
            .unwrap_or_else(|e| panic!("scalar failed on block {}: {e}", blk.index));
        assert_eq!(
            out_scalar, out_shipped,
            "scalar vs shipped byte mismatch on block {}",
            blk.index
        );
        add_scalar(&mut scalar_agg, &sc.stats);

        // 3. All 4 phase-tag modes.
        let mut per_mode = [PhaseStats::default(); 4];
        for (mi, (mode, agg)) in mode_aggs.iter_mut().enumerate() {
            let pr = run_phase_tag(&blk.bands, blk.n, *mode, &mut out_mode, false)
                .unwrap_or_else(|e| panic!("{:?} failed on block {}: {e}", mode, blk.index));
            assert_eq!(
                out_mode, out_shipped,
                "{:?} vs shipped byte mismatch on block {}",
                mode, blk.index
            );
            assert_eq!(
                pr.stats.cuts, sc.stats.cuts,
                "{:?} logical cuts mismatch on block {}",
                mode, blk.index
            );
            assert_eq!(
                pr.stats.period, sc.stats.period,
                "{:?} period mismatch on block {}",
                mode, blk.index
            );
            add_phase(agg, &pr.stats);
            per_mode[mi] = pr.stats;
        }

        let t3 = per_mode[0];
        let t3n = per_mode[1];
        let bw = per_mode[2];
        let na = per_mode[3];
        csv_lines.push(format!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            blk.index,
            blk.win_name,
            blk.n,
            blk.bands.rr,
            sc.stats.cuts,
            s_ns,
            sc.stats.build_ns,
            sc.stats.induce_ns,
            sc.stats.write_ns,
            sc.stats.rules,
            sc.stats.arena_words,
            sc.stats.writer_commands,
            t3.build_ns,
            t3.induce_ns,
            t3.write_ns,
            t3.phases_total,
            t3.cuts_in_kge2_phases,
            t3.max_phase_k,
            t3.dag_binary_nodes,
            t3.dag_ternary_nodes,
            t3.dag_tag_concat_nodes,
            t3.arena_words,
            t3.writer_commands,
            t3.writer_copied_bytes,
            t3.top_loc.boundary_node_reads + t3.bot_loc.boundary_node_reads,
            t3.top_loc.node_visits + t3.bot_loc.node_visits,
            t3.top_loc.tag_applications + t3.bot_loc.tag_applications,
            t3.top_loc.pushes + t3.bot_loc.pushes,
            t3n.dag_binary_nodes + t3n.dag_ternary_nodes,
            t3n.writer_commands,
            t3n.build_ns + t3n.induce_ns + t3n.write_ns,
            bw.dag_binary_nodes + bw.dag_ternary_nodes,
            bw.writer_commands,
            bw.build_ns + bw.induce_ns + bw.write_ns,
            na.nary_phase_records,
            na.nary_loser_entries,
            na.build_ns + na.induce_ns + na.write_ns,
        ));
    }

    if let Some(p) = csv_out {
        std::fs::write(p, csv_lines.join("\n") + "\n").expect("write csv");
        eprintln!("Wrote per-block CSV to {}", p.display());
    }

    // Print aggregate summary report.
    let rr = scalar_agg.rr as f64;
    let cuts = scalar_agg.cuts as f64;
    println!("=== AGGREGATE OVER {} WIKIDATA BLOCKS (100% BYTE-EXACT) ===", blocks.len());
    println!(
        "Total runs rr = {}, total logical cuts S = {} ({:.3} r)",
        scalar_agg.rr,
        scalar_agg.cuts,
        cuts / rr
    );
    println!(
        "Shipped mibz2 ForcedCells (unsafe): total = {:.2} ms",
        shipped_total_ns as f64 / 1e6
    );
    println!(
        "Scalar safe comparator: build = {:.2} ms, induce = {:.2} ms, write = {:.2} ms, total = {:.2} ms | loser_width_reads = {}, loser_slot_writes = {}, rules = {} ({:.3} r), arena_words = {} ({:.3} r), writer_cmds = {} ({:.3} r), copied_bytes = {}",
        scalar_agg.build_ns as f64 / 1e6,
        scalar_agg.induce_ns as f64 / 1e6,
        scalar_agg.write_ns as f64 / 1e6,
        (scalar_agg.build_ns + scalar_agg.induce_ns + scalar_agg.write_ns) as f64 / 1e6,
        scalar_agg.loser_width_reads,
        scalar_agg.loser_slot_writes,
        scalar_agg.rules,
        scalar_agg.rules as f64 / rr,
        scalar_agg.arena_words,
        scalar_agg.arena_words as f64 / rr,
        scalar_agg.writer_commands,
        scalar_agg.writer_commands as f64 / rr,
        scalar_agg.writer_copied_bytes,
    );
    for (mode, agg) in &mode_aggs {
        let nodes = agg.dag_binary_nodes + agg.dag_ternary_nodes;
        let loc_reads = agg.top_loc.boundary_node_reads + agg.bot_loc.boundary_node_reads;
        let loc_visits = agg.top_loc.node_visits + agg.bot_loc.node_visits;
        let loc_splits = agg.top_loc.splits + agg.bot_loc.splits;
        let loc_joins = agg.top_loc.joins + agg.bot_loc.joins;
        let loc_pushes = agg.top_loc.pushes + agg.bot_loc.pushes;
        let loc_tag_apps = agg.top_loc.tag_applications + agg.bot_loc.tag_applications;
        let loc_tag_comps = agg.top_loc.tag_compositions + agg.bot_loc.tag_compositions;
        println!("\n--- Mode: {} ---", mode.name());
        println!(
            "  Time: build = {:.2} ms, induce = {:.2} ms, write = {:.2} ms, total = {:.2} ms ({:.2}x scalar, {:.2}x shipped)",
            agg.build_ns as f64 / 1e6,
            agg.induce_ns as f64 / 1e6,
            agg.write_ns as f64 / 1e6,
            (agg.build_ns + agg.induce_ns + agg.write_ns) as f64 / 1e6,
            (agg.build_ns + agg.induce_ns + agg.write_ns) as f64
                / (scalar_agg.build_ns + scalar_agg.induce_ns + scalar_agg.write_ns) as f64,
            (agg.build_ns + agg.induce_ns + agg.write_ns) as f64 / shipped_total_ns as f64,
        );
        println!(
            "  Phases: total = {} (k=1: {}, k>=2: {}, k>=8: {}, k>=64: {}, max_k = {}), cuts in k>=2 = {} ({:.1}% S), ties = {}, mark_cuts = {}",
            agg.phases_total,
            agg.phases_k1,
            agg.phases_kge2,
            agg.phases_kge8,
            agg.phases_kge64,
            agg.max_phase_k,
            agg.cuts_in_kge2_phases,
            100.0 * agg.cuts_in_kge2_phases as f64 / cuts,
            agg.ties,
            agg.mark_scalar_cuts,
        );
        println!(
            "  DAG: total_nodes = {} ({:.3} r) [binary = {}, ternary = {}, tag_concats = {}], arena_words = {} ({:.3} r, {} bytes), front_mat = (none={}, 1side={}, 2side={})",
            nodes,
            nodes as f64 / rr,
            agg.dag_binary_nodes,
            agg.dag_ternary_nodes,
            agg.dag_tag_concat_nodes,
            agg.arena_words,
            agg.arena_words as f64 / rr,
            agg.arena_bytes,
            agg.front_mat_none,
            agg.front_mat_one_side,
            agg.front_mat_both_sides,
        );
        println!(
            "  Locator: boundary_node_reads = {} ({:.2}/phase), total_node_visits = {} ({:.2}/cut), splits = {}, joins = {}, tag_apps = {}, tag_comps = {}, pushes = {}",
            loc_reads,
            loc_reads as f64 / agg.phases_total.max(1) as f64,
            loc_visits,
            loc_visits as f64 / cuts,
            loc_splits,
            loc_joins,
            loc_tag_apps,
            loc_tag_comps,
            loc_pushes,
        );
        println!(
            "  Writer: visited_nodes = {} ({:.3} r), arena_writes = {}, commands = {} ({:.3} r), copied_bytes = {}",
            agg.writer_visited_nodes,
            agg.writer_visited_nodes as f64 / rr,
            agg.writer_arena_writes,
            agg.writer_commands,
            agg.writer_commands as f64 / rr,
            agg.writer_copied_bytes,
        );
        if *mode == TagMode::NaryPhaseRecord {
            println!(
                "  N-ary records: phase_headers = {}, loser_entries = {} (8 B/entry vs 16 B binary rule)",
                agg.nary_phase_records, agg.nary_loser_entries
            );
        }
    }
}

fn run_single_arm_for_cachegrind(dir: &Path, block_indices: &[usize], arm: &str) {
    let blocks = load_wikidata_blocks(dir, 65536);
    let kernels = Kernels::detect();
    let mut shipped = ForcedCells::default();
    let mut out = Vec::new();
    let mut checksum = 0u64;
    if arm == "noop" {
        println!("arm=noop blocks={block_indices:?} loaded={}", blocks.len());
        return;
    }
    for &idx in block_indices {
        let blk = &blocks[idx];
        match arm {
            "shipped" => {
                out.clear();
                assert!(shipped.invert_runs(&blk.runs, blk.n, blk.p, &mut out, kernels));
            }
            "scalar" => {
                run_scalar(&blk.bands, blk.n, &mut out, None).unwrap();
            }
            "ternary_w16" => {
                run_phase_tag(&blk.bands, blk.n, TagMode::TernaryW16, &mut out, false).unwrap();
            }
            "ternary_now16" => {
                run_phase_tag(&blk.bands, blk.n, TagMode::TernaryNoW16, &mut out, false).unwrap();
            }
            "binary_w16" => {
                run_phase_tag(&blk.bands, blk.n, TagMode::BinaryW16, &mut out, false).unwrap();
            }
            "nary_record" => {
                run_phase_tag(&blk.bands, blk.n, TagMode::NaryPhaseRecord, &mut out, false)
                    .unwrap();
            }
            other => panic!("unknown arm {other}"),
        }
        checksum = checksum.wrapping_add(out.iter().fold(0u64, |a, &b| a.wrapping_add(b as u64)));
    }
    println!("arm={arm} blocks={block_indices:?} checksum={checksum}");
}

fn add_scalar(a: &mut ScalarStats, b: &ScalarStats) {
    a.rr += b.rr;
    a.cuts += b.cuts;
    a.period += b.period;
    a.self_closures += b.self_closures;
    a.ties += b.ties;
    a.top_wins += b.top_wins;
    a.bot_wins += b.bot_wins;
    a.loser_width_reads += b.loser_width_reads;
    a.loser_slot_writes += b.loser_slot_writes;
    a.arena_words += b.arena_words;
    a.arena_bytes += b.arena_bytes;
    a.rules += b.rules;
    a.writer_arena_writes += b.writer_arena_writes;
    a.writer_commands += b.writer_commands;
    a.writer_copied_bytes += b.writer_copied_bytes;
    a.build_ns += b.build_ns;
    a.induce_ns += b.induce_ns;
    a.write_ns += b.write_ns;
}

fn add_loc(
    a: &mut cells_phase_tag_chain_writer::treap::LocatorStats,
    b: &cells_phase_tag_chain_writer::treap::LocatorStats,
) {
    a.node_visits += b.node_visits;
    a.splits += b.splits;
    a.joins += b.joins;
    a.pushes += b.pushes;
    a.pulls += b.pulls;
    a.boundary_descents += b.boundary_descents;
    a.boundary_node_reads += b.boundary_node_reads;
    a.tag_applications += b.tag_applications;
    a.tag_compositions += b.tag_compositions;
    a.path_pushes += b.path_pushes;
}

fn add_phase(a: &mut PhaseStats, b: &PhaseStats) {
    a.rr += b.rr;
    a.cuts += b.cuts;
    a.period += b.period;
    a.phases_total += b.phases_total;
    a.phases_k1 += b.phases_k1;
    a.phases_kge2 += b.phases_kge2;
    a.phases_kge8 += b.phases_kge8;
    a.phases_kge64 += b.phases_kge64;
    if b.max_phase_k > a.max_phase_k {
        a.max_phase_k = b.max_phase_k;
    }
    a.cuts_in_kge2_phases += b.cuts_in_kge2_phases;
    a.mark_scalar_cuts += b.mark_scalar_cuts;
    a.ties += b.ties;
    a.self_closures += b.self_closures;
    a.top_phases += b.top_phases;
    a.bot_phases += b.bot_phases;
    a.dag_binary_nodes += b.dag_binary_nodes;
    a.dag_ternary_nodes += b.dag_ternary_nodes;
    a.dag_tag_concat_nodes += b.dag_tag_concat_nodes;
    a.front_mat_none += b.front_mat_none;
    a.front_mat_one_side += b.front_mat_one_side;
    a.front_mat_both_sides += b.front_mat_both_sides;
    a.arena_words += b.arena_words;
    a.arena_bytes += b.arena_bytes;
    a.nary_phase_records += b.nary_phase_records;
    a.nary_loser_entries += b.nary_loser_entries;
    a.writer_visited_nodes += b.writer_visited_nodes;
    a.writer_arena_writes += b.writer_arena_writes;
    a.writer_commands += b.writer_commands;
    a.writer_copied_bytes += b.writer_copied_bytes;
    add_loc(&mut a.top_loc, &b.top_loc);
    add_loc(&mut a.bot_loc, &b.bot_loc);
    a.build_ns += b.build_ns;
    a.induce_ns += b.induce_ns;
    a.write_ns += b.write_ns;
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("wikidata") => {
            let dir = Path::new(&args[2]);
            let min_rows: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(65536);
            let csv = args.get(4).map(Path::new);
            run_wikidata_benchmark(dir, min_rows, csv);
        }
        Some("cachegrind") => {
            let dir = Path::new(&args[2]);
            let arm = &args[3];
            let indices: Vec<usize> = args[4..]
                .iter()
                .map(|s| s.parse().expect("block idx"))
                .collect();
            run_single_arm_for_cachegrind(dir, &indices, arm);
        }
        _ => {
            eprintln!("Usage:");
            eprintln!("  wikidata <windows_dir> [min_rows=65536] [out.csv]");
            eprintln!("  cachegrind <windows_dir> <arm> <block_idx>...");
            std::process::exit(2);
        }
    }
}
