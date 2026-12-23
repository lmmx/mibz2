mod types;
mod variants;
mod verbatim;

use std::hint::black_box;
use std::path::Path;
use std::time::Instant;
use types::*;
use variants::*;
use verbatim::*;

fn verify_all(cap: &Capture, label: &str) {
    let mut a_ref = vec![0u32; 4 * 65536];
    let mut img_ref = vec![0u32; 2 * 65536];
    let mut a_got = vec![0u32; 4 * 65536];
    let mut img_got = vec![0u32; 2 * 65536];
    let mut meta_ref = RleMeta::default();
    let mut meta_got = RleMeta::default();

    // 1. rank_nodes_from_edges: R1, R2, R3, R4
    for (bi, s) in cap.setups.iter().enumerate() {
        let most = 3 * s.ns + 3;
        a_ref[..4 * most].fill(0xDEAD_BEEF);
        img_ref[..2 * s.ns].fill(0xDEAD_BEEF);
        let (rn, rw) = rank_nodes_from_edges_verbatim(
            s.ns, s.n, s.m, &s.thin, &s.thick, &s.strips_raw,
            &mut img_ref[..2 * s.ns], &mut a_ref[..4 * most], s.tape_limit,
        );
        for (name, f) in [
            ("R1_safe", rank_nodes_r1_safe as fn(usize, u32, u32, &[u32; 256], &[u32; 256], &[u32], &mut [u32], &mut [u32], usize) -> (u32, u32)),
            ("R2_raw", rank_nodes_raw::<false, true>),
            ("R3_raw_u64", rank_nodes_raw::<true, true>),
            ("R4_raw_unchecked", rank_nodes_raw::<true, false>),
        ] {
            a_got[..4 * most].fill(0xCAFE_BABE);
            img_got[..2 * s.ns].fill(0xCAFE_BABE);
            let (gn, gw) = f(
                s.ns, s.n, s.m, &s.thin, &s.thick, &s.strips_raw,
                &mut img_got[..2 * s.ns], &mut a_got[..4 * most], s.tape_limit,
            );
            assert_eq!((gn, gw), (rn, rw), "{label} {name} block {bi}: nodes/widest");
            assert_eq!(&a_got[..4 * rn as usize], &a_ref[..4 * rn as usize], "{label} {name} block {bi}: arena");
            assert_eq!(&img_got[..2 * s.ns], &img_ref[..2 * s.ns], "{label} {name} block {bi}: image");
        }
        // C1 classic<T>
        a_ref[..4 * most].fill(0xDEAD_BEEF);
        a_got[..4 * most].fill(0xCAFE_BABE);
        meta_ref.first = s.first;
        meta_ref.ret_start = [0; 257];
        meta_got.first = s.first;
        meta_got.ret_start = [0; 257];
        let (cn, cw) = construct_classic_verbatim::<true>(
            s.ns, s.n, &s.strips_classic, &s.image_order, &mut a_ref[..4 * most], s.tape_limit, &mut meta_ref,
        );
        let (gn, gw) = construct_classic_c1_direct::<true>(
            s.ns, s.n, &s.strips_classic, &s.image_order, &mut a_got[..4 * most], s.tape_limit, &mut meta_got,
        );
        assert_eq!((gn, gw), (cn, cw), "{label} C1 block {bi}: nodes/widest");
        assert_eq!(&a_got[..4 * cn as usize], &a_ref[..4 * cn as usize], "{label} C1 block {bi}: arena");
        assert_eq!(meta_got.ret_start, meta_ref.ret_start, "{label} C1 block {bi}: ret_start");
    }

    // 2. assign_bottom: B1, B2
    for (bi, ab) in cap.assigns.iter().enumerate() {
        let mut r = ab.a.clone();
        assign_bottom_verbatim(&mut r, ab.retained);
        for (name, f) in [
            ("B1_unchecked", assign_bottom_b1_unchecked as fn(&mut [u32], u32)),
            ("B2_single", assign_bottom_b2_single),
        ] {
            let mut g = ab.a.clone();
            f(&mut g, ab.retained);
            assert_eq!(g, r, "{label} {name} block {bi}");
        }
    }

    // 3. elim_seal<false> and <true>
    let mut header_ref = vec![0u32; LONG_TABLE];
    let mut header_got = vec![0u32; LONG_TABLE];
    let mut out_ref = SealOut::new();
    let mut out_got = SealOut::new();
    for (bi, sb) in cap.seals.iter().enumerate() {
        let tape = FlatSlice { v: &sb.tape_v, limit: sb.tape_limit, stop: sb.tape_stop };
        let live = &sb.a[..4 * sb.nodes as usize];

        out_ref.reset();
        elim_seal_verbatim::<false>(sb.n, &sb.thin, live, &tape, &mut header_ref, &mut out_ref);
        for (name, f) in [
            ("S1_safe", elim_seal_s1_safe::<false> as fn(u32, &[u32; 256], &[u32], &FlatSlice<'_>, &mut [u32], &mut SealOut)),
            ("S2_raw", elim_seal_raw::<false, false, false, false>),
            ("S3_raw_dedup", elim_seal_raw::<false, true, false, false>),
            ("S4_raw_nogot", elim_seal_raw::<false, true, true, false>),
            ("S5_raw_unsplit", elim_seal_raw::<false, true, true, true>),
            ("S7_ctx", elim_seal_s7_ctx::<false, false>),
            ("S8_ctx_unsplit", elim_seal_s7_ctx::<false, true>),
        ] {
            out_got.reset();
            f(sb.n, &sb.thin, live, &tape, &mut header_got, &mut out_got);
            assert_eq!(out_got.cursors, out_ref.cursors, "{label} {name}<F> block {bi}: cursors");
            assert_eq!(out_got.bands, out_ref.bands, "{label} {name}<F> block {bi}: bands");
            assert_eq!(out_got.inline16, out_ref.inline16, "{label} {name}<F> block {bi}: inline16");
            assert_eq!(out_got.lens, out_ref.lens, "{label} {name}<F> block {bi}: lens");
            assert_eq!(out_got.spelling, out_ref.spelling, "{label} {name}<F> block {bi}: spelling");
        }

        out_ref.reset();
        elim_seal_verbatim::<true>(sb.n, &sb.thin, live, &tape, &mut header_ref, &mut out_ref);
        for (name, f) in [
            ("S1_safe", elim_seal_s1_safe::<true> as fn(u32, &[u32; 256], &[u32], &FlatSlice<'_>, &mut [u32], &mut SealOut)),
            ("S4_raw_nogot", elim_seal_raw::<true, true, true, false>),
            ("S5_raw_unsplit", elim_seal_raw::<true, true, true, true>),
            ("S7_ctx", elim_seal_s7_ctx::<true, false>),
            ("S8_ctx_unsplit", elim_seal_s7_ctx::<true, true>),
        ] {
            out_got.reset();
            f(sb.n, &sb.thin, live, &tape, &mut header_got, &mut out_got);
            assert_eq!(out_got.cursors, out_ref.cursors, "{label} {name}<T> block {bi}: cursors");
            assert_eq!(out_got.bands, out_ref.bands, "{label} {name}<T> block {bi}: bands");
            assert_eq!(out_got.inline16, out_ref.inline16, "{label} {name}<T> block {bi}: inline16");
            assert_eq!(out_got.lens, out_ref.lens, "{label} {name}<T> block {bi}: lens");
            assert_eq!(out_got.spelling, out_ref.spelling, "{label} {name}<T> block {bi}: spelling");
            assert_eq!(out_got.rle_meta.raw_mass, out_ref.rle_meta.raw_mass, "{label} {name}<T> block {bi}: raw_mass");
            assert_eq!(out_got.rle_meta.suffix_bands, out_ref.rle_meta.suffix_bands, "{label} {name}<T> block {bi}: suffix");
            assert_eq!(out_got.rle_meta.interior_bands, out_ref.rle_meta.interior_bands, "{label} {name}<T> block {bi}: interior");
            assert_eq!(out_got.rle_meta.valid, out_ref.rle_meta.valid, "{label} {name}<T> block {bi}: valid");
        }
    }
    println!("verify_all({label}): EXACT on {}/{} blocks across all arms", cap.setups.len(), cap.setups.len());
}

fn stats(ratios: &[f64]) -> (f64, f64, f64) {
    let mut v = ratios.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    (v[v.len() / 2], v[0], v[v.len() - 1])
}

fn median(vals: &[f64]) -> f64 {
    let mut v = vals.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn bench_group<F: FnMut(usize)>(label: &str, group: &str, names: &[&str], rounds: usize, mut run: F) {
    let k = names.len();
    // 1 warmup round
    for i in 0..k { run(i); }
    let mut times = vec![vec![0.0f64; rounds]; k];
    for r in 0..rounds {
        for j in 0..k {
            let idx = (j + r) % k;
            let t0 = Instant::now();
            run(idx);
            times[idx][r] = t0.elapsed().as_secs_f64() * 1e3;
        }
    }
    println!("--- {label} / {group} ({rounds} interleaved rotated rounds) ---");
    let base_med = median(&times[0]);
    for i in 0..k {
        let m = median(&times[i]);
        let ratios: Vec<f64> = (0..rounds).map(|r| times[i][r] / times[0][r]).collect();
        let (pm, lo, hi) = stats(&ratios);
        println!("  {name:<18}  med={m:7.3} ms  paired={pm:.4}  [{lo:.4}, {hi:.4}]  (med_ratio={mr:.4})",
            name = names[i], mr = m / base_med);
    }
}

fn screen_corpus(cap: &Capture, label: &str, rounds: usize) {
    let mut a_buf = vec![0u32; 4 * 65536];
    let mut img_buf = vec![0u32; 2 * 65536];
    let mut header = vec![0u32; LONG_TABLE];
    let mut out = SealOut::new();
    let mut meta = RleMeta::default();

    // 1. rank_nodes_from_edges
    let r_names = ["A_verbatim", "R1_safe", "R2_raw", "R3_raw_u64", "R4_raw_unchecked"];
    bench_group(label, "construct_retained", &r_names, rounds, |i| {
        for s in &cap.setups {
            let most = 3 * s.ns + 3;
            let res = match i {
                0 => rank_nodes_from_edges_verbatim(s.ns, s.n, s.m, &s.thin, &s.thick, &s.strips_raw, &mut img_buf[..2 * s.ns], &mut a_buf[..4 * most], s.tape_limit),
                1 => rank_nodes_r1_safe(s.ns, s.n, s.m, &s.thin, &s.thick, &s.strips_raw, &mut img_buf[..2 * s.ns], &mut a_buf[..4 * most], s.tape_limit),
                2 => rank_nodes_raw::<false, true>(s.ns, s.n, s.m, &s.thin, &s.thick, &s.strips_raw, &mut img_buf[..2 * s.ns], &mut a_buf[..4 * most], s.tape_limit),
                3 => rank_nodes_raw::<true, true>(s.ns, s.n, s.m, &s.thin, &s.thick, &s.strips_raw, &mut img_buf[..2 * s.ns], &mut a_buf[..4 * most], s.tape_limit),
                _ => rank_nodes_raw::<true, false>(s.ns, s.n, s.m, &s.thin, &s.thick, &s.strips_raw, &mut img_buf[..2 * s.ns], &mut a_buf[..4 * most], s.tape_limit),
            };
            black_box(res);
        }
    });

    // 2. construct_classic<T>
    let c_names = ["A_verbatim", "C1_direct"];
    bench_group(label, "construct_classic<T>", &c_names, rounds, |i| {
        for s in &cap.setups {
            let most = 3 * s.ns + 3;
            meta.first = s.first;
            let res = match i {
                0 => construct_classic_verbatim::<true>(s.ns, s.n, &s.strips_classic, &s.image_order, &mut a_buf[..4 * most], s.tape_limit, &mut meta),
                _ => construct_classic_c1_direct::<true>(s.ns, s.n, &s.strips_classic, &s.image_order, &mut a_buf[..4 * most], s.tape_limit, &mut meta),
            };
            black_box(res);
        }
    });

    let mut a_work: Vec<Vec<u32>> = cap.assigns.iter().map(|ab| ab.a.clone()).collect();
    let b_names = ["A_verbatim", "B1_unchecked", "B2_single"];

    // Proper assign_bottom L3-cold and L2-warm benchmarks (restores arenas outside timer!)
    let mut run_assign = |group: &str, warm_l2: bool| {
        let k = b_names.len();
        let mut times = vec![vec![0.0f64; rounds]; k];
        let mut single = vec![0u32; 4 * 65536];
        for r in 0..rounds {
            for j in 0..k {
                let idx = (j + r) % k;
                if !warm_l2 {
                    for (ab, aw) in cap.assigns.iter().zip(&mut a_work) {
                        aw.copy_from_slice(&ab.a);
                    }
                    let t0 = Instant::now();
                    for (ab, aw) in cap.assigns.iter().zip(&mut a_work) {
                        match idx {
                            0 => assign_bottom_verbatim(aw, ab.retained),
                            1 => assign_bottom_b1_unchecked(aw, ab.retained),
                            _ => assign_bottom_b2_single(aw, ab.retained),
                        }
                        black_box(aw[4]);
                    }
                    times[idx][r] = t0.elapsed().as_secs_f64() * 1e3;
                } else {
                    let mut sum = 0.0f64;
                    for ab in &cap.assigns {
                        let len = ab.a.len();
                        single[..len].copy_from_slice(&ab.a);
                        let t0 = Instant::now();
                        match idx {
                            0 => assign_bottom_verbatim(&mut single[..len], ab.retained),
                            1 => assign_bottom_b1_unchecked(&mut single[..len], ab.retained),
                            _ => assign_bottom_b2_single(&mut single[..len], ab.retained),
                        }
                        sum += t0.elapsed().as_secs_f64() * 1e3;
                        black_box(single[4]);
                    }
                    times[idx][r] = sum;
                }
            }
        }
        println!("--- {label} / {group} ({rounds} interleaved rotated rounds) ---");
        let base_med = median(&times[0]);
        for i in 0..k {
            let m = median(&times[i]);
            let ratios: Vec<f64> = (0..rounds).map(|r| times[i][r] / times[0][r]).collect();
            let (pm, lo, hi) = stats(&ratios);
            println!("  {name:<18}  med={m:7.3} ms  paired={pm:.4}  [{lo:.4}, {hi:.4}]  (med_ratio={mr:.4})",
                name = b_names[i], mr = m / base_med);
        }
    };
    run_assign("assign_bottom_L3_cold", false);
    run_assign("assign_bottom_L2_warm", true);

    // 4. elim_seal<false>
    let sf_names = ["A_verbatim", "S1_safe", "S3_raw_dedup", "S5_raw_unsplit", "S7_ctx", "S8_ctx_unsplit"];
    bench_group(label, "elim_seal<F>", &sf_names, rounds, |i| {
        for sb in &cap.seals {
            out.reset();
            let tape = FlatSlice { v: &sb.tape_v, limit: sb.tape_limit, stop: sb.tape_stop };
            let live = &sb.a[..4 * sb.nodes as usize];
            match i {
                0 => elim_seal_verbatim::<false>(sb.n, &sb.thin, live, &tape, &mut header, &mut out),
                1 => elim_seal_s1_safe::<false>(sb.n, &sb.thin, live, &tape, &mut header, &mut out),
                2 => elim_seal_raw::<false, true, false, false>(sb.n, &sb.thin, live, &tape, &mut header, &mut out),
                3 => elim_seal_raw::<false, true, true, true>(sb.n, &sb.thin, live, &tape, &mut header, &mut out),
                4 => elim_seal_s7_ctx::<false, false>(sb.n, &sb.thin, live, &tape, &mut header, &mut out),
                _ => elim_seal_s7_ctx::<false, true>(sb.n, &sb.thin, live, &tape, &mut header, &mut out),
            }
            black_box(out.bands.len());
        }
    });

    // 5. elim_seal<true> (0.5.35 decode_parallel Program route)
    let st_names = ["A_verbatim", "S1_safe", "S4_raw_nogot", "S7_ctx", "S8_ctx_unsplit"];
    bench_group(label, "elim_seal<T>", &st_names, rounds, |i| {
        for sb in &cap.seals {
            out.reset();
            let tape = FlatSlice { v: &sb.tape_v, limit: sb.tape_limit, stop: sb.tape_stop };
            let live = &sb.a[..4 * sb.nodes as usize];
            match i {
                0 => elim_seal_verbatim::<true>(sb.n, &sb.thin, live, &tape, &mut header, &mut out),
                1 => elim_seal_s1_safe::<true>(sb.n, &sb.thin, live, &tape, &mut header, &mut out),
                2 => elim_seal_raw::<true, true, true, false>(sb.n, &sb.thin, live, &tape, &mut header, &mut out),
                3 => elim_seal_s7_ctx::<true, false>(sb.n, &sb.thin, live, &tape, &mut header, &mut out),
                _ => elim_seal_s7_ctx::<true, true>(sb.n, &sb.thin, live, &tape, &mut header, &mut out),
            }
            black_box(out.bands.len());
        }
    });
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = args.get(1).map(|s| s.as_str()).unwrap_or("/tmp/mibz2-wikidata-185de0-2/capture");
    let rounds: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(15);
    for name in ["wikidata", "c00", "c07"] {
        let path = Path::new(dir).join(format!("{name}.bin"));
        if !path.exists() { continue; }
        let cap = load_capture(&path);
        verify_all(&cap, name);
        screen_corpus(&cap, name, rounds);
    }
}
