//! Structural census and stage-timing driver for OpenCells on pinned Wikidata.
use mibz2::{
    bwt::OpenCells,
    decode_block,
    open_census::{reset_census, take_census},
    stream::{Event, Scanner, SliceSource},
    Kernels, Scratch,
};
use std::fs;
use std::time::Instant;

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let bz2 = fs::read(&args[1]).expect("read bz2");
    let raw = fs::read(&args[2]).expect("read raw");
    let rounds: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(5);
    let k = Kernels::detect();

    // Pass 1: exact byte verification + structural census (single copy)
    reset_census();
    let mut scan = Scanner::new(SliceSource(&bz2));
    let mut worker = Scratch::<OpenCells>::default();
    let mut syms = Vec::new();
    let mut out = Vec::new();
    let mut decoded = Vec::with_capacity(raw.len());
    let mut blocks = 0usize;
    while let Event::Block { symbols, .. } = scan.next(syms).unwrap() {
        out.clear();
        decode_block(&symbols, k, &mut worker, &mut out).unwrap();
        decoded.extend_from_slice(&out);
        blocks += 1;
        syms = symbols.syms;
    }
    assert_eq!(decoded.len(), raw.len(), "decoded length mismatch");
    assert_eq!(decoded, raw, "decoded byte mismatch");
    let c = take_census();
    println!("=== STRUCTURAL CENSUS (x1, {blocks} blocks, {} bytes, BYTE-EXACT) ===", decoded.len());
    println!("open_blocks              = {}", c.open_blocks);
    println!("lanes_blocks             = {}", c.lanes_blocks);
    println!("total_n                  = {}", c.total_n);
    println!("total_m (retained rows)  = {}", c.total_m);
    println!("total_bands              = {}", c.total_bands);
    println!("  literal_bands          = {}", c.literal_bands);
    println!("  short_bands (len<=16)  = {}", c.short_bands);
    println!("  long_bands  (len>=17)  = {}", c.long_bands);
    println!("dict_pair_hits_short     = {}", c.pair_hits_short);
    println!("dict_pair_hits_long      = {}", c.pair_hits_long);
    println!("dict_content_lookups_sh  = {}", c.content_lookups_short);
    println!("dict_content_hits_short  = {}", c.content_hits_short);
    println!("dict_content_lookups_lg  = {}", c.content_lookups_long);
    println!("dict_content_hits_long   = {}", c.content_hits_long);
    println!("dict_inserts_short       = {}", c.inserts_short);
    println!("dict_inserts_long        = {}", c.inserts_long);
    println!("long_rules_created       = {}", c.long_rules_created);
    println!("long_append_calls        = {}", c.long_append_calls);
    println!("long_append_already_memo = {}", c.long_append_already_memo);
    println!("long_append_memo_bytes   = {}", c.long_append_memo_bytes);
    println!("long_append_inner_copies = {}", c.long_append_inner_copies);
    println!("long_append_inner_bytes  = {}", c.long_append_inner_bytes);
    println!("spelling_bytes_sum       = {}", c.spelling_bytes_sum);
    println!("spelling_bytes_max       = {}", c.spelling_bytes_max);
    println!("spelling_trunc_bytes     = {}", c.spelling_trunc_bytes);
    println!("walk_steps_total         = {}", c.walk_steps_total);
    println!("walk_short_visits        = {}", c.walk_short_visits);
    println!("walk_short_bytes         = {}", c.walk_short_bytes);
    println!("walk_long_visits         = {}", c.walk_long_visits);
    println!("walk_long_bytes          = {}", c.walk_long_bytes);
    println!("walk_long_first_visits   = {}", c.walk_long_first_visits);
    println!("walk_long_repeat_visits  = {}", c.walk_long_repeat_visits);
    println!("walk_long_repeat_bytes   = {}", c.walk_long_repeat_bytes);
    println!("walk_long_postflush_hits = {}", c.walk_long_postflush_hits);
    println!("walk_long_postflush_byts = {}", c.walk_long_postflush_bytes);
    println!("walk_long_inslab_repeats = {}", c.walk_long_inslab_repeats);
    println!("walk_long_cross_first    = {}", c.walk_long_cross_first);
    println!("walk_spill_short         = {}", c.walk_spill_short);
    println!("walk_spill_long          = {}", c.walk_spill_long);
    println!("walk_full_chunks         = {}", c.walk_full_chunks);
    println!("walk_chunks_moved        = {}", c.walk_chunks_moved);
    println!("walk_tail_bytes          = {}", c.walk_tail_bytes);
    println!("walk_shift_bytes         = {}", c.walk_shift_bytes);

    // Pass 2: stage timings (median of `rounds` timed runs)
    let mut totals = Vec::new();
    let mut stages = Vec::new();
    for r in 0..=rounds {
        reset_census();
        let t0 = Instant::now();
        let mut scan = Scanner::new(SliceSource(&bz2));
        let mut worker = Scratch::<OpenCells>::default();
        let mut syms = Vec::new();
        let mut out = Vec::new();
        let mut bytes = 0usize;
        while let Event::Block { symbols, .. } = scan.next(syms).unwrap() {
            out.clear();
            decode_block(&symbols, k, &mut worker, &mut out).unwrap();
            bytes += out.len();
            syms = symbols.syms;
        }
        let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(bytes, raw.len());
        let st = take_census();
        if r > 0 {
            totals.push(wall_ms);
            stages.push(st);
        }
    }
    totals.sort_by(|a, b| a.total_cmp(b));
    let med = |f: fn(&mibz2::open_census::Census) -> u64| -> f64 {
        let mut v: Vec<u64> = stages.iter().map(f).collect();
        v.sort_unstable();
        v[v.len() / 2] as f64 / 1e6
    };
    println!("\n=== STAGE TIMINGS (x1, median of {rounds} rounds, ms) ===");
    println!("total_decode_wall_ms     = {:.2}", totals[totals.len() / 2]);
    println!("  open_pass1_ms          = {:.2}", med(|s| s.ns_pass1));
    println!("  open_elim_setup_ms     = {:.2}", med(|s| s.ns_elim_setup));
    println!("  open_elim_loop_ms      = {:.2}", med(|s| s.ns_elim_loop));
    println!("  open_dict_bands_ms     = {:.2}", med(|s| s.ns_dict_bands));
    println!("  open_wire_ms           = {:.2}", med(|s| s.ns_wire));
    println!("  lanes_walk_loop_ms     = {:.2}", med(|s| s.ns_lanes_walk));
    println!("  lanes_permute_ms       = {:.2}", med(|s| s.ns_lanes_permute));
    println!("  lanes_tail_shift_ms    = {:.2}", med(|s| s.ns_lanes_shift));
}
