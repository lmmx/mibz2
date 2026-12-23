mod types;
mod variants;
mod verbatim;

use std::hint::black_box;
use std::path::Path;
use std::time::Instant;
use types::*;
use verbatim::*;

fn verify_construct_equiv(cap: &Capture, label: &str) {
    let mut a_ret = vec![0u32; 4 * 65536];
    let mut img_ret = vec![0u32; 2 * 65536];
    let mut a_cls = vec![0u32; 4 * 65536];
    let mut meta = RleMeta::default();

    for (bi, s) in cap.setups.iter().enumerate() {
        let most = 3 * s.ns + 3;
        a_ret[..4 * most].fill(0xDEAD_BEEF);
        img_ret[..2 * s.ns].fill(0xDEAD_BEEF);
        a_cls[..4 * most].fill(0xDEAD_BEEF);
        meta.first = s.first;
        meta.ret_start = [0; 257];

        let (rn, rw) = rank_nodes_from_edges_verbatim(
            s.ns, s.n, s.m, &s.thin, &s.thick, &s.strips_raw,
            &mut img_ret[..2 * s.ns], &mut a_ret[..4 * most], s.tape_limit,
        );
        let (cn, cw) = construct_classic_verbatim::<true>(
            s.ns, s.n, &s.strips_classic, &s.image_order,
            &mut a_cls[..4 * most], s.tape_limit, &mut meta,
        );
        assert_eq!((rn, rw), (cn, cw), "{label} block {bi}: nodes/widest mismatch");
        for side in 0..2 {
            let (mut ir, mut ic) = (0u32, 0u32);
            let mut steps = 0usize;
            loop {
                ir = Narrow::next(&a_ret, ir, side);
                ic = Narrow::next(&a_cls, ic, side);
                assert_eq!(a_ret[ir as usize * 4 + 2], a_cls[ic as usize * 4 + 2], "{label} block {bi} side {side} step {steps}: width");
                assert_eq!(a_ret[ir as usize * 4 + 3], a_cls[ic as usize * 4 + 3], "{label} block {bi} side {side} step {steps}: word");
                if ir == 0 {
                    assert_eq!(ic, 0);
                    break;
                }
                steps += 1;
            }
        }
    }
    println!("verify_construct_equiv({label}): {}/{} blocks IDENTICAL labelled arenas", cap.setups.len(), cap.setups.len());
}

fn census(cap: &Capture, label: &str) {
    let mut tot_strips = 0usize;
    let mut tot_dom_gaps = 0usize;
    let mut tot_nodes = 0usize;
    let mut tot_surv = 0usize;
    let mut tot_bands = 0usize;
    let mut tot_w0 = 0usize;
    let mut tot_inline = 0usize;
    let mut tot_long = 0usize;
    let mut tot_long_bytes = 0usize;
    let mut tot_suff = 0usize;
    let mut tot_int = 0usize;
    let mut tot_n = 0u64;
    let mut tot_m = 0u64;

    let mut a_ret = vec![0u32; 4 * 65536];
    let mut img_ret = vec![0u32; 2 * 65536];
    for s in &cap.setups {
        tot_n += s.n as u64;
        tot_m += s.m as u64;
        tot_strips += s.ns;
        let mut x = 0u32;
        for sw in s.strips_raw.chunks_exact(3) {
            if x < sw[0] { tot_dom_gaps += 1; }
            x = sw[0] + (sw[2] >> 8);
        }
        if x < s.n { tot_dom_gaps += 1; }
        let most = 3 * s.ns + 3;
        let (nodes, _) = rank_nodes_from_edges_verbatim(
            s.ns, s.n, s.m, &s.thin, &s.thick, &s.strips_raw,
            &mut img_ret[..2 * s.ns], &mut a_ret[..4 * most], s.tape_limit,
        );
        tot_nodes += (nodes - 1) as usize;
    }
    let tot_img_gaps = tot_nodes - tot_strips - tot_dom_gaps;

    for ab in &cap.assigns {
        let mut id = Narrow::next(&ab.a, 0, 1);
        while id != 0 {
            tot_surv += 1;
            id = Narrow::next(&ab.a, id, 1);
        }
    }

    let mut header = vec![0u32; LONG_TABLE];
    let mut out = SealOut::new();
    for sb in &cap.seals {
        out.reset();
        let tape = FlatSlice { v: &sb.tape_v, limit: sb.tape_limit, stop: sb.tape_stop };
        let live = &sb.a[..4 * sb.nodes as usize];
        elim_seal_verbatim::<true>(sb.n, &sb.thin, live, &tape, &mut header, &mut out);
        tot_bands += out.bands.len();
        tot_suff += out.rle_meta.suffix_bands.len();
        tot_int += out.rle_meta.interior_bands.len();
        let mut unique_long = 0usize;
        for &b in &out.bands {
            let code = (b.0 >> 40) as usize;
            let l = out.lens[code];
            if code < 256 { tot_w0 += 1; }
            else if l < INLINE as u8 { tot_inline += 1; }
            else { tot_long += 1; }
        }
        for &l in &out.lens[256..] {
            if l == LONG { unique_long += 1; }
        }
        let _ = unique_long;
        tot_long_bytes += out.spelling.len();
    }
    // Count node splits (bands > surviving nodes)
    let tot_splits = tot_bands.saturating_sub(tot_surv);
    // Count unique long properly
    let mut tot_unique_long = 0usize;
    for sb in &cap.seals {
        out.reset();
        let tape = FlatSlice { v: &sb.tape_v, limit: sb.tape_limit, stop: sb.tape_stop };
        elim_seal_verbatim::<false>(sb.n, &sb.thin, &sb.a[..4 * sb.nodes as usize], &tape, &mut header, &mut out);
        for &l in &out.lens[256..] { if l == LONG { tot_unique_long += 1; } }
    }

    let nb = cap.setups.len();
    println!("=== CENSUS {label} ({nb} Open blocks, n={tot_n}, m={tot_m}) ===");
    println!("  strips:       {tot_strips:9} ({:.1}/block)", tot_strips as f64 / nb as f64);
    println!("  domain_gaps:  {tot_dom_gaps:9} ({:.1}/block)", tot_dom_gaps as f64 / nb as f64);
    println!("  image_gaps:   {tot_img_gaps:9} ({:.1}/block)", tot_img_gaps as f64 / nb as f64);
    println!("  init_nodes:   {tot_nodes:9} ({:.1}/block, {:.3}/strip)", tot_nodes as f64 / nb as f64, tot_nodes as f64 / tot_strips as f64);
    println!("  surv_nodes:   {tot_surv:9} ({:.1}/block)", tot_surv as f64 / nb as f64);
    println!("  bands:        {tot_bands:9} ({:.1}/block, splits={tot_splits})", tot_bands as f64 / nb as f64);
    println!("    wlen==0:    {tot_w0:9} ({:.1}%)", 100.0 * tot_w0 as f64 / tot_bands as f64);
    println!("    inline1-15: {tot_inline:9} ({:.1}%)", 100.0 * tot_inline as f64 / tot_bands as f64);
    println!("    long>=16:   {tot_long:9} ({:.1}%, unique={tot_unique_long}, dict_bytes={tot_long_bytes})", 100.0 * tot_long as f64 / tot_bands as f64);
    println!("    rle_meta:   suffix={tot_suff} interior={tot_int}");
}

fn baseline_time(cap: &Capture, label: &str, rounds: usize) {
    let mut a_buf = vec![0u32; 4 * 65536];
    let mut img_buf = vec![0u32; 2 * 65536];
    let mut header = vec![0u32; LONG_TABLE];
    let mut out = SealOut::new();
    let mut meta = RleMeta::default();

    let mut t_ret = Vec::with_capacity(rounds);
    let mut t_cls_f = Vec::with_capacity(rounds);
    let mut t_cls_t = Vec::with_capacity(rounds);
    let mut t_assign = Vec::with_capacity(rounds);
    let mut t_seal_f = Vec::with_capacity(rounds);
    let mut t_seal_t = Vec::with_capacity(rounds);

    // Warmup
    for s in &cap.setups {
        let most = 3 * s.ns + 3;
        black_box(rank_nodes_from_edges_verbatim(s.ns, s.n, s.m, &s.thin, &s.thick, &s.strips_raw, &mut img_buf[..2 * s.ns], &mut a_buf[..4 * most], s.tape_limit));
    }

    for _ in 0..rounds {
        let t0 = Instant::now();
        for s in &cap.setups {
            let most = 3 * s.ns + 3;
            black_box(rank_nodes_from_edges_verbatim(s.ns, s.n, s.m, &s.thin, &s.thick, &s.strips_raw, &mut img_buf[..2 * s.ns], &mut a_buf[..4 * most], s.tape_limit));
        }
        t_ret.push(t0.elapsed().as_secs_f64() * 1e3);

        let t0 = Instant::now();
        for s in &cap.setups {
            let most = 3 * s.ns + 3;
            black_box(construct_classic_verbatim::<false>(s.ns, s.n, &s.strips_classic, &s.image_order, &mut a_buf[..4 * most], s.tape_limit, &mut meta));
        }
        t_cls_f.push(t0.elapsed().as_secs_f64() * 1e3);

        let t0 = Instant::now();
        for s in &cap.setups {
            let most = 3 * s.ns + 3;
            meta.first = s.first;
            black_box(construct_classic_verbatim::<true>(s.ns, s.n, &s.strips_classic, &s.image_order, &mut a_buf[..4 * most], s.tape_limit, &mut meta));
        }
        t_cls_t.push(t0.elapsed().as_secs_f64() * 1e3);

        // Copy assign arenas out-of-line? Time copy+assign? No, clone into reusable scratch first!
        let mut a_work: Vec<Vec<u32>> = cap.assigns.iter().map(|ab| ab.a.clone()).collect();
        let t0 = Instant::now();
        for (ab, aw) in cap.assigns.iter().zip(&mut a_work) {
            assign_bottom_verbatim(aw, ab.retained);
            black_box(aw[0]);
        }
        t_assign.push(t0.elapsed().as_secs_f64() * 1e3);

        let t0 = Instant::now();
        for sb in &cap.seals {
            out.reset();
            let tape = FlatSlice { v: &sb.tape_v, limit: sb.tape_limit, stop: sb.tape_stop };
            elim_seal_verbatim::<false>(sb.n, &sb.thin, &sb.a[..4 * sb.nodes as usize], &tape, &mut header, &mut out);
            black_box(out.bands.len());
        }
        t_seal_f.push(t0.elapsed().as_secs_f64() * 1e3);

        let t0 = Instant::now();
        for sb in &cap.seals {
            out.reset();
            let tape = FlatSlice { v: &sb.tape_v, limit: sb.tape_limit, stop: sb.tape_stop };
            elim_seal_verbatim::<true>(sb.n, &sb.thin, &sb.a[..4 * sb.nodes as usize], &tape, &mut header, &mut out);
            black_box(out.bands.len());
        }
        t_seal_t.push(t0.elapsed().as_secs_f64() * 1e3);
    }

    let med = |v: &mut Vec<f64>| { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); v[v.len() / 2] };
    println!("=== BASELINE TIMINGS {label} (median of {rounds} rounds, ms) ===");
    println!("  construct_retained:     {:7.3} ms", med(&mut t_ret));
    println!("  construct_classic<F>:   {:7.3} ms", med(&mut t_cls_f));
    println!("  construct_classic<T>:   {:7.3} ms", med(&mut t_cls_t));
    println!("  assign_bottom:          {:7.3} ms", med(&mut t_assign));
    println!("  elim_seal<F>:           {:7.3} ms", med(&mut t_seal_f));
    println!("  elim_seal<T>:           {:7.3} ms", med(&mut t_seal_t));
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(|s| s.as_str()).unwrap_or("baseline");
    let dir = args.get(2).map(|s| s.as_str()).unwrap_or("/tmp/mibz2-wikidata-185de0-2/capture");
    for name in ["wikidata", "c00", "c07"] {
        let path = Path::new(dir).join(format!("{name}.bin"));
        if !path.exists() { continue; }
        let cap = load_capture(&path);
        verify_construct_equiv(&cap, name);
        census(&cap, name);
        if mode == "baseline" {
            baseline_time(&cap, name, 15);
        }
    }
}
