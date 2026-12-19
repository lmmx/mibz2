//! Driver for collecting per-block abstract costs (`count`) and per-block VM stage timings (`time`)
//! on Wikidata (`corpora/wikidata.bz2`, 431 blocks, 233 Open).

use std::io::Write;
use std::path::Path;

use mibz2::cost_probe;

fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let rem = data.len() % 64;
    let pad_len = if rem < 56 { 56 - rem } else { 120 - rem };
    let total_chunks = (data.len() + pad_len + 8) / 64;
    let mut tail = [0u8; 128];
    let full = data.len() - rem;
    tail[..rem].copy_from_slice(&data[full..]);
    tail[rem] = 0x80;
    let tail_len = rem + pad_len + 8;
    tail[tail_len - 8..tail_len].copy_from_slice(&bit_len.to_be_bytes());
    let mut compress = |chunk: &[u8]| {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g; g = f; f = e; e = d.wrapping_add(t1);
            d = c; c = b; b = a; a = t1.wrapping_add(t2);
        }
        let delta = [a, b, c, d, e, f, g, hh];
        for i in 0..8 {
            h[i] = h[i].wrapping_add(delta[i]);
        }
    };
    for i in 0..full / 64 {
        compress(&data[i * 64..(i + 1) * 64]);
    }
    for i in 0..(total_chunks - full / 64) {
        compress(&tail[i * 64..(i + 1) * 64]);
    }
    h.iter().map(|v| format!("{v:08x}")).collect()
}

fn percentile_u32(sorted: &[u32], num: usize, den: usize) -> u32 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = ((sorted.len() - 1) * num) / den;
    sorted[idx]
}

fn median_u64(vals: &mut [u64]) -> u64 {
    vals.sort_unstable();
    vals[vals.len() / 2]
}

fn run_count(data: &[u8], out_path: &str) {
    cost_probe::reset();
    let out = mibz2::decode(data).expect("decode failed");
    let sha = sha256_hex(&out);
    eprintln!("count decode: {} bytes, sha256={sha}", out.len());
    assert!(sha.starts_with("3f075e30"), "unexpected output sha256: {sha}");
    let counts = cost_probe::take_counts();
    let open_cnt = counts.iter().filter(|c| c.is_open).count();
    eprintln!("total blocks={}, open blocks={open_cnt}", counts.len());
    assert_eq!(counts.len(), 431);
    assert_eq!(open_cnt, 233);

    let mut f = std::fs::File::create(out_path).expect("create block-costs.tsv");
    writeln!(
        f,
        "block\tis_open\tn\tout_bytes\thuff_syms\tmtf_runs\tm\tstrips\tinit_nodes\tfinal_nodes\t\
         steps\tself_close\tbot_wins\ttop_wins\tequal\tremoved_sum\tremoved_mean\tremoved_med\tremoved_p90\tremoved_max\t\
         zorich_batches\tputs\tput_bytes\tbands\tbands_short\tbands_long\t\
         tour_len\tspelled_len\tlong_spells\tnum_pages\tevac_codes\trle1_runs\trle1_extra_bytes"
    )
    .unwrap();
    for mut c in counts {
        if c.is_open {
            // Verify Lean Cost.lean structural identities on every single Open block!
            assert_eq!(c.steps, c.self_close + c.bot_wins + c.top_wins + c.equal);
            assert_eq!(c.removed_sum, u64::from(c.n));
            assert_eq!(c.self_close + c.equal, (c.init_nodes - c.final_nodes) as u64);
            assert_eq!(c.tour_len, u64::from(c.m));
            assert_eq!(c.spelled_len, u64::from(c.n));
            assert!(c.zorich_batches <= c.steps);
            assert!(c.zorich_batches >= c.self_close + c.equal);
        }
        c.removed_per_step.sort_unstable();
        let rmean = if c.steps > 0 {
            c.removed_sum as f64 / c.steps as f64
        } else {
            0.0
        };
        let rmed = percentile_u32(&c.removed_per_step, 1, 2);
        let rp90 = percentile_u32(&c.removed_per_step, 9, 10);
        let rmax = c.removed_per_step.last().copied().unwrap_or(0);
        writeln!(
            f,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.4}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            c.block,
            u8::from(c.is_open),
            c.n,
            c.out_bytes,
            c.huff_syms,
            c.mtf_runs,
            c.m,
            c.strips,
            c.init_nodes,
            c.final_nodes,
            c.steps,
            c.self_close,
            c.bot_wins,
            c.top_wins,
            c.equal,
            c.removed_sum,
            rmean,
            rmed,
            rp90,
            rmax,
            c.zorich_batches,
            c.puts,
            c.put_bytes,
            c.bands,
            c.bands_short,
            c.bands_long,
            c.tour_len,
            c.spelled_len,
            c.long_spells,
            c.num_pages,
            c.evac_codes,
            c.rle1_runs,
            c.rle1_extra_bytes,
        )
        .unwrap();
    }
    eprintln!("wrote {out_path} (all Lean identities verified on 233/233 Open blocks!)");
}

fn run_time(data: &[u8], out_path: &str, rounds: usize) {
    // Warmup
    cost_probe::reset();
    let warm = mibz2::decode(data).expect("warmup decode failed");
    let sha = sha256_hex(&warm);
    assert!(sha.starts_with("3f075e30"), "unexpected output sha256: {sha}");
    let _ = cost_probe::take_times();

    let mut all_rounds: Vec<Vec<cost_probe::BlockTime>> = Vec::with_capacity(rounds);
    for r in 0..rounds {
        cost_probe::reset();
        let out = mibz2::decode(data).expect("decode failed");
        std::hint::black_box(out.len());
        let ts = cost_probe::take_times();
        assert_eq!(ts.len(), 431);
        all_rounds.push(ts);
        if r == 0 || r + 1 == rounds {
            eprintln!("direct round {}/{rounds} done", r + 1);
        }
    }

    // Also time the settled walk (`decode_owned` / `try_walk_direct_settle`) on 1 worker via StreamDecoder::new(1, ...)
    let mut settle_rounds: Vec<Vec<cost_probe::BlockTime>> = Vec::with_capacity(rounds);
    for r in 0..rounds {
        cost_probe::reset();
        let dec = mibz2::StreamDecoder::new(1, 4, mibz2::Kernels::detect());
        let mut out_len = 0usize;
        std::thread::scope(|s| {
            s.spawn(|| {
                for c in data.chunks(4 << 20) {
                    let mut chunk = dec.spare();
                    chunk.clear();
                    chunk.extend_from_slice(c);
                    if dec.write(chunk).is_err() {
                        return;
                    }
                }
                dec.close();
            });
            let mut spent = Vec::new();
            while let Some(block) = dec.read_block(spent).transpose() {
                let block = block.expect("stream decode failed");
                out_len += block.len();
                spent = block;
            }
        });
        drop(dec);
        assert_eq!(out_len, warm.len());
        let ts = cost_probe::take_times();
        if r == 0 {
            eprintln!("stream 1w captured {} block timings", ts.len());
        }
        settle_rounds.push(ts);
    }

    let mut f = std::fs::File::create(out_path).expect("create stage-times-vm.tsv");
    writeln!(
        f,
        "block\tis_open\t\
         huffman_scan_med_us\tmtf_rle2_med_us\tpass1_med_us\telim_construct_med_us\telimination_med_us\telim_seal_med_us\tinduction_med_us\twiring_med_us\tchase_or_walk_med_us\tspelling_med_us\trle1_med_us\tcrc_med_us\t\
         huffman_scan_min_us\tmtf_rle2_min_us\tpass1_min_us\telim_construct_min_us\telimination_min_us\telim_seal_min_us\tinduction_min_us\twiring_min_us\tchase_or_walk_min_us\tspelling_min_us\trle1_min_us\tcrc_min_us\t\
         spell_settle_med_us\tspell_settle_min_us\tstream_chase_med_us\tstream_chase_min_us"
    )
    .unwrap();

    let nblocks = all_rounds[0].len();
    let have_stream = settle_rounds.iter().all(|v| v.len() == nblocks);
    for b in 0..nblocks {
        let block = all_rounds[0][b].block;
        let is_open = all_rounds[0][b].is_open;
        let get = |f_ns: fn(&cost_probe::BlockTime) -> u64| -> (f64, f64) {
            let mut v: Vec<u64> = all_rounds.iter().map(|r| f_ns(&r[b])).collect();
            let med = median_u64(&mut v) as f64 / 1000.0;
            let min = v[0] as f64 / 1000.0;
            (med, min)
        };
        let (huff_m, huff_n) = get(|t| t.huffman_scan_ns);
        let (mtf_m, mtf_n) = get(|t| t.mtf_rle2_ns);
        let (p1_m, p1_n) = get(|t| t.pass1_ns);
        let (ec_m, ec_n) = get(|t| t.elim_construct_ns);
        let (el_m, el_n) = get(|t| t.elimination_ns);
        let (es_m, es_n) = get(|t| t.elim_seal_ns);
        let (ind_m, ind_n) = get(|t| t.induction_ns);
        let (wir_m, wir_n) = get(|t| t.wiring_ns);
        let (ch_m, ch_n) = get(|t| t.chase_or_walk_ns);
        let (sp_m, sp_n) = get(|t| t.spelling_ns);
        let (r1_m, r1_n) = get(|t| t.rle1_ns);
        let (crc_m, crc_n) = get(|t| t.crc_ns);
        let (ss_m, ss_n, sch_m, sch_n) = if have_stream {
            let mut v1: Vec<u64> = settle_rounds.iter().map(|r| r[b].spell_settle_ns).collect();
            let mut v2: Vec<u64> = settle_rounds.iter().map(|r| r[b].chase_or_walk_ns).collect();
            (
                median_u64(&mut v1) as f64 / 1000.0,
                v1[0] as f64 / 1000.0,
                median_u64(&mut v2) as f64 / 1000.0,
                v2[0] as f64 / 1000.0,
            )
        } else {
            (0.0, 0.0, 0.0, 0.0)
        };
        writeln!(
            f,
            "{block}\t{}\t{huff_m:.3}\t{mtf_m:.3}\t{p1_m:.3}\t{ec_m:.3}\t{el_m:.3}\t{es_m:.3}\t{ind_m:.3}\t{wir_m:.3}\t{ch_m:.3}\t{sp_m:.3}\t{r1_m:.3}\t{crc_m:.3}\t\
             {huff_n:.3}\t{mtf_n:.3}\t{p1_n:.3}\t{ec_n:.3}\t{el_n:.3}\t{es_n:.3}\t{ind_n:.3}\t{wir_n:.3}\t{ch_n:.3}\t{sp_n:.3}\t{r1_n:.3}\t{crc_n:.3}\t\
             {ss_m:.3}\t{ss_n:.3}\t{sch_m:.3}\t{sch_n:.3}",
            u8::from(is_open),
        )
        .unwrap();
    }
    eprintln!("wrote {out_path} ({rounds} rounds, have_stream={have_stream})");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        panic!("usage: cost_driver <count|time> <corpus.bz2> <out.tsv> [rounds]");
    }
    let mode = &args[1];
    let corpus = Path::new(&args[2]);
    let out = &args[3];
    let data = std::fs::read(corpus).expect("read corpus");
    match mode.as_str() {
        "count" => run_count(&data, out),
        "time" => {
            let rounds: usize = args.get(4).map(|s| s.parse().unwrap()).unwrap_or(15);
            run_time(&data, out, rounds);
        }
        other => panic!("unknown mode: {other}"),
    }
}
