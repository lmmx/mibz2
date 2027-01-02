//! Structural C4 inverse-BWT census across all three latency levers.
#![forbid(unsafe_code)]

use mibz2::c4_census;
use mibz2::placed::contiguous::decode_direct_within;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: c4_census FILE THREADS [LABEL]");
        std::process::exit(2);
    }
    let path = &args[1];
    let threads: usize = args[2].parse().expect("threads");
    let label = args.get(3).map(String::as_str).unwrap_or(path);
    let data = std::fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    c4_census::clear();
    let (out, fell_back) =
        decode_direct_within(&data, threads, usize::MAX, usize::MAX).expect("decode failed");
    let recs = c4_census::take();
    let nb = recs.len();
    println!(
        "\n==================== C4 CENSUS: {label} (W={threads}, out={} B, fell_back={fell_back}, open_rank_blocks={nb}) ====================",
        out.len()
    );
    if nb == 0 {
        return;
    }

    let sum_m: usize = recs.iter().map(|r| r.m).sum();
    let sum_end: usize = recs.iter().map(|r| r.end).sum();
    let direct_n = recs.iter().filter(|r| r.is_direct).count();
    let pending_n = nb - direct_n;
    let mut bits_hist = [0usize; 22];
    let mut bits_m = [0usize; 22];
    for r in &recs {
        bits_hist[r.bits as usize] += 1;
        bits_m[r.bits as usize] += r.m;
    }
    let mut ms: Vec<usize> = recs.iter().map(|r| r.m).collect();
    ms.sort_unstable();
    let mut codes_v: Vec<usize> = recs.iter().map(|r| r.num_codes).collect();
    codes_v.sort_unstable();
    let mut long_v: Vec<usize> = recs.iter().map(|r| r.long_bytes).collect();
    long_v.sort_unstable();
    let free_sum: usize = recs.iter().map(|r| r.stop.saturating_sub(r.num_codes)).sum();
    let slots_bytes_sum: usize = recs.iter().map(|r| r.num_codes * 16).sum();
    let long_bytes_sum: usize = recs.iter().map(|r| r.long_bytes).sum();

    println!(
        "Blocks: {nb} (direct={direct_n} [{:.1}%], pending={pending_n} [{:.1}%])  sum_m={sum_m}  sum_end={sum_end}",
        direct_n as f64 * 100.0 / nb as f64,
        pending_n as f64 * 100.0 / nb as f64
    );
    println!(
        "m: min={} p50={} p90={} max={} avg={:.0}  (edges avg={:.1} KiB, max={:.1} KiB)",
        ms[0],
        ms[nb / 2],
        ms[nb * 9 / 10],
        ms[nb - 1],
        sum_m as f64 / nb as f64,
        (sum_m as f64 / nb as f64) * 4.0 / 1024.0,
        ms[nb - 1] as f64 * 4.0 / 1024.0,
    );
    println!(
        "dict: codes p50={} max={} avg_free={:.0}  slots_avg={:.1} KiB  long_avg={:.1} KiB (p90={:.1} KiB, max={:.1} KiB)",
        codes_v[nb / 2],
        codes_v[nb - 1],
        free_sum as f64 / nb as f64,
        slots_bytes_sum as f64 / nb as f64 / 1024.0,
        long_bytes_sum as f64 / nb as f64 / 1024.0,
        long_v[nb * 9 / 10] as f64 / 1024.0,
        long_v[nb - 1] as f64 / 1024.0,
    );
    print!("bits histogram (blocks / %m):");
    for b in 0..22 {
        if bits_hist[b] > 0 {
            print!(
                " b{}={}/({:.1}%)",
                b,
                bits_hist[b],
                bits_m[b] as f64 * 100.0 / sum_m as f64
            );
        }
    }
    println!();

    // Edge & Lever 1 summary
    let down: usize = recs.iter().map(|r| r.down_edges).sum();
    let up: usize = recs.iter().map(|r| r.up_edges).sum();
    let fixed: usize = recs.iter().map(|r| r.fixed_edges).sum();
    let lit: usize = recs.iter().map(|r| r.lit_edges).sum();
    let short: usize = recs.iter().map(|r| r.short_edges).sum();
    let long: usize = recs.iter().map(|r| r.long_edges).sum();
    let same_cl: usize = recs.iter().map(|r| r.same_cl_edges).sum();
    println!(
        "Edges: down={:.2}% up={:.2}% fixed={:.4}%  same_64B_cl={:.2}%  |  lit={:.2}% short={:.2}% long={:.2}%",
        down as f64 * 100.0 / sum_m as f64,
        up as f64 * 100.0 / sum_m as f64,
        fixed as f64 * 100.0 / sum_m as f64,
        same_cl as f64 * 100.0 / sum_m as f64,
        lit as f64 * 100.0 / sum_m as f64,
        short as f64 * 100.0 / sum_m as f64,
        long as f64 * 100.0 / sum_m as f64,
    );

    let l1_2s_unb: usize = recs.iter().map(|r| r.l1_two_sweep_unbounded).sum();
    let l1_2s_64: usize = recs.iter().map(|r| r.l1_two_sweep_64b).sum();
    let l1_1s_unb: usize = recs.iter().map(|r| r.l1_down_only_unbounded).sum();
    let l1_1s_64: usize = recs.iter().map(|r| r.l1_down_only_64b).sum();
    let l1_lit_rem: usize = recs.iter().map(|r| r.l1_down_litpair_u32_removed).sum();
    let l1_lit_dist_avg: f64 =
        recs.iter().map(|r| r.l1_down_litpair_u32_distinct).sum::<usize>() as f64 / nb as f64;
    let l1_sh_rem: usize = recs.iter().map(|r| r.l1_down_shortpair_u32_removed).sum();
    let l1_sh_dist_avg: f64 =
        recs.iter().map(|r| r.l1_down_shortpair_u32_distinct).sum::<usize>() as f64 / nb as f64;
    let l1_sh_cap: usize = recs.iter().map(|r| r.l1_down_shortpair_capped_removed).sum();
    let blks_lt64k_orig = recs.iter().filter(|r| r.m <= 65536).count();
    let blks_lt64k_2s64 = recs.iter().filter(|r| r.l1_two_sweep_64b <= 65536).count();
    let blks_lt64k_1s64 = recs.iter().filter(|r| r.l1_down_only_64b <= 65536).count();

    println!("--- LEVER 1 (Step Compression) ---");
    println!(
        "  Two-sweep unbounded : visits={} (removed {:.2}%)  m'<=64K: {}/{}",
        l1_2s_unb,
        (sum_m - l1_2s_unb) as f64 * 100.0 / sum_m as f64,
        recs.iter().filter(|r| r.l1_two_sweep_unbounded <= 65536).count(),
        nb
    );
    println!(
        "  Two-sweep 64b pkt   : visits={} (removed {:.2}%)  m'<=64K: {}/{} (orig {}/{})",
        l1_2s_64,
        (sum_m - l1_2s_64) as f64 * 100.0 / sum_m as f64,
        blks_lt64k_2s64,
        nb,
        blks_lt64k_orig,
        nb
    );
    println!(
        "  1-sweep down-only unb: visits={} (removed {:.2}%)",
        l1_1s_unb,
        (sum_m - l1_1s_unb) as f64 * 100.0 / sum_m as f64,
    );
    println!(
        "  1-sweep down-only 64b: visits={} (removed {:.2}%)  m'<=64K: {}/{}",
        l1_1s_64,
        (sum_m - l1_1s_64) as f64 * 100.0 / sum_m as f64,
        blks_lt64k_1s64,
        nb
    );
    println!(
        "  1-hop down u32 lit-lit  : removed={} ({:.2}%) avg_distinct_pairs={:.0}",
        l1_lit_rem,
        l1_lit_rem as f64 * 100.0 / sum_m as f64,
        l1_lit_dist_avg
    );
    println!(
        "  1-hop down u32 short<=16: removed={} ({:.2}%) avg_distinct_pairs={:.0}  capped_by_free_slots={:.2}%",
        l1_sh_rem,
        l1_sh_rem as f64 * 100.0 / sum_m as f64,
        l1_sh_dist_avg,
        l1_sh_cap as f64 * 100.0 / sum_m as f64,
    );

    // Lever 2 summary
    println!("--- LEVER 2 (Interleaved Chains MLP & Tail Waste) ---");
    let n_cfgs = recs.iter().map(|r| r.chase_sims.len()).min().unwrap_or(0);
    println!(
        "  {:>4} {:>2} {:>2} | {:>11} {:>11} {:>8} {:>8} {:>8} | {:>8} {:>8} {:>8}",
        "N", "L", "Q", "total_steps", "ideal_steps", "waste%", "drain%", "ovsh%", "pg256KB", "pg512KB", "pg1024KB"
    );
    let mut base_steps = 0u64;
    for ci in 0..n_cfgs {
        let s0 = &recs[0].chase_sims[ci];
        let tot: u64 = recs.iter().map(|r| r.chase_sims[ci].total_steps).sum();
        let ideal: f64 = recs.iter().map(|r| r.chase_sims[ci].ideal_steps).sum();
        let drain: u64 = recs.iter().map(|r| r.chase_sims[ci].drain_steps).sum();
        let ovsh: u64 = recs.iter().map(|r| r.chase_sims[ci].overshoot_codes).sum();
        let p256: u64 = recs.iter().map(|r| r.chase_sims[ci].pages_256).sum();
        let p512: u64 = recs.iter().map(|r| r.chase_sims[ci].pages_512).sum();
        let p1024: u64 = recs.iter().map(|r| r.chase_sims[ci].pages_1024).sum();
        if ci == 0 {
            base_steps = tot;
        }
        let ratio = tot as f64 / base_steps as f64;
        println!(
            "  {:4} {:2} {:2} | {:11} {:11.0} {:7.2}% {:7.2}% {:7.2}% | {:7.1}K {:7.1}K {:7.1}K  (vs 96/12/32: {:.4}x)",
            s0.n_anchors,
            s0.lanes,
            s0.quantum,
            tot,
            ideal,
            (tot as f64 - ideal) * 100.0 / tot as f64,
            drain as f64 * 100.0 / tot as f64,
            ovsh as f64 * 100.0 / sum_m as f64,
            (p256 as f64 / nb as f64) * 0.5,
            (p512 as f64 / nb as f64) * 1.0,
            (p1024 as f64 / nb as f64) * 2.0,
            ratio,
        );
    }
    let g96: u64 = recs.iter().map(|r| r.golden96_steps).sum();
    let g256: u64 = recs.iter().map(|r| r.golden256_steps).sum();
    println!(
        "  Golden-ratio seeds: N=96/L=12/Q=32 steps={} ({:.4}x vs uniform) | N=256/L=12/Q=16 steps={} ({:.4}x vs uniform96)",
        g96,
        g96 as f64 / base_steps as f64,
        g256,
        g256 as f64 / base_steps as f64,
    );
}
