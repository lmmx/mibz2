
/// Reviewer's addition: each block on a fresh `Runs`, so `lit`/`one` hold exactly the
/// `m / 64 + 3` words the front reserves (no capacity left from an earlier block), with
/// `m` across 64-symbol word edges; the front's two zero slack words and `count!`'s 8-byte
/// unaligned read are then at the allocation's end, where Miri sees any overrun
#[test]
fn miri_b5_review_fresh_runs_exact_capacity() {
    let mut seen = Seen::default();
    for m in [255usize, 256, 257, 300, 319, 320, 321, 383, 384, 385] {
        for tail_run in [0u32, 1, 3, 20] {
            let mut syms: Vec<u16> = (0..m).map(|i| 2 + (i * 7 % 50) as u16).collect();
            let cut = syms.len() - 1 - tail_run.min(m as u32 - 2) as usize;
            syms.truncate(cut);
            run_syms(tail_run.max(1), &mut syms);
            syms.push(257);
            let b = Symbols {
                crc: 0,
                orig_ptr: 0,
                seq_to_unseq: std::array::from_fn(|i| i as u8),
                syms,
                eob: 257,
                max_len: 900_000,
            };
            let mut r = Runs::default();
            check_block(&b, &mut r, &mut seen, &format!("fresh m {m} tail {tail_run}"));
        }
    }
}
