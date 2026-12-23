// Appended to the crate root (src/lib.rs) at the pinned commit by run.sh and compiled as a
// binary: it reaches the crate-private compact symbols, `runs::front_compact` and
// `mtf::mtf_compact` exactly as `decode_block_compact` dispatches them.
//   census FILE...            one line per block
//   time FILE ROUNDS          per round: front-pass ns (all blocks), the bound-B oracle's ns
//                             (records-route AVX2 blocks; column blocks run production) and
//                             whole decode ns
fn dense_blocks(data: &[u8]) -> Vec<block::CompactSymbols> {
    let mut sc = stream::Scanner::new(stream::SliceSource(data));
    let mut v = Vec::new();
    while let stream::CompactEvent::Block { symbols, .. } =
        sc.next_compact(Default::default()).unwrap()
    {
        v.push(symbols);
    }
    v
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let k = Kernels::detect();
    match args[1].as_str() {
        "census" => {
            println!(
                "file\tblock\troute\tprefer\tsyms\truns\tlits\tr1_16\tr17_31\tr32_254\tr255\tn"
            );
            for path in &args[2..] {
                let data = std::fs::read(path).unwrap();
                let name = std::path::Path::new(path)
                    .file_name()
                    .unwrap()
                    .to_str()
                    .unwrap();
                let mut r = runs::Runs::default();
                let mut ll = Vec::new();
                let mut counts = [0u32; 256];
                for (i, b) in dense_blocks(&data).iter().enumerate() {
                    let bytes = &b.syms.bytes;
                    let route = runs::takes_runs_compact(b);
                    let prefer = bytes.len() >= 8192
                        && bytes[..256].iter().filter(|&&x| x >= 33).count() >= 128;
                    let mut h = [0u64; 4];
                    let mut nruns = 0u64;
                    for &s in bytes.iter() {
                        match s {
                            0 | 1 => nruns += 1,
                            2..=17 => h[0] += 1,
                            18..=32 => h[1] += 1,
                            _ => h[2] += 1,
                        }
                    }
                    let p = b.syms.pos256.len() as u64;
                    h[2] -= p;
                    h[3] = p;
                    let n = if route {
                        runs::front_compact(b, &mut r, k).unwrap()
                    } else {
                        mtf::mtf_compact(b, &mut ll, &mut counts, k).unwrap()
                    };
                    let lits = h.iter().sum::<u64>();
                    println!(
                        "{name}\t{i}\t{}\t{}\t{}\t{nruns}\t{lits}\t{}\t{}\t{}\t{}\t{n}",
                        if route { "records" } else { "column" },
                        prefer as u8,
                        bytes.len(),
                        h[0],
                        h[1],
                        h[2],
                        h[3]
                    );
                }
            }
        }
        "time" => {
            let data = std::fs::read(&args[2]).unwrap();
            let rounds: usize = args[3].parse().unwrap();
            let blocks = dense_blocks(&data);
            let mut r = runs::Runs::default();
            let mut ll = Vec::new();
            let mut counts = [0u32; 256];
            let expect = decode(&data).unwrap();
            // the literals' bytes, by libbzip2's list, for the oracle
            let pre: Vec<Vec<u8>> = blocks
                .iter()
                .map(|b| {
                    let mut list = b.seq_to_unseq;
                    let mut v = Vec::new();
                    for &s in &b.syms.bytes {
                        if s >= 2 {
                            let i = s as usize - 1;
                            let c = list[i];
                            list.copy_within(0..i, 1);
                            list[0] = c;
                            v.push(c);
                        }
                    }
                    v
                })
                .collect();
            let oracle_ok: Vec<bool> = blocks
                .iter()
                .map(|b| {
                    runs::oracle_fast(k) && b.syms.pos256.is_empty() && runs::takes_runs_compact(b)
                })
                .collect();
            let mut r2 = runs::Runs::default();
            let mut checked = 0;
            for (i, b) in blocks.iter().enumerate() {
                if oracle_ok[i] {
                    runs::front_compact(b, &mut r, k).unwrap();
                    let n = unsafe { runs::front_oracle_u8(&pre[i], b, &b.syms.bytes, &mut r2) };
                    assert!(
                        n.is_some() && runs::oracle_same(&r, &r2),
                        "oracle differs on block {i}"
                    );
                    checked += 1;
                }
            }
            eprintln!("oracle exact on {checked} of {} blocks", blocks.len());
            println!("round\tfront_ns\toracle_ns\tdecode_ns\tout_bytes");
            for round in 0..=rounds {
                let t = std::time::Instant::now();
                let mut sink = 0usize;
                for b in &blocks {
                    sink += if runs::takes_runs_compact(b) {
                        runs::front_compact(b, &mut r, k).unwrap()
                    } else {
                        mtf::mtf_compact(b, &mut ll, &mut counts, k).unwrap()
                    };
                }
                let front = t.elapsed().as_nanos();
                std::hint::black_box(sink);
                let t = std::time::Instant::now();
                for (i, b) in blocks.iter().enumerate() {
                    sink += if oracle_ok[i] {
                        unsafe { runs::front_oracle_u8(&pre[i], b, &b.syms.bytes, &mut r2) }
                            .unwrap()
                    } else if runs::takes_runs_compact(b) {
                        runs::front_compact(b, &mut r2, k).unwrap()
                    } else {
                        mtf::mtf_compact(b, &mut ll, &mut counts, k).unwrap()
                    };
                }
                let oracle = t.elapsed().as_nanos();
                std::hint::black_box(sink);
                let t = std::time::Instant::now();
                let out = decode(std::hint::black_box(&data)).unwrap();
                let dec = t.elapsed().as_nanos();
                assert!(out == expect);
                println!("{round}\t{front}\t{oracle}\t{dec}\t{}", out.len());
            }
        }
        _ => panic!("census|time"),
    }
}
