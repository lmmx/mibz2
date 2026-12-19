//! End-to-end SHA-256 exactness, malformed parity, L2 queue-residency census, and timed benchmark
//! driver comparing `par-fused + worker-kernel-stack` (`stack`) against
//! `par-fused + worker-kernel-stack + split-flatq` (`stack_sf`).

use std::env;
use std::fs;
use std::hint::black_box;
use std::io::BufRead;
#[cfg(feature = "split-flatq")]
use std::io::Write;
use std::sync::Arc;
use std::time::Instant;

// Minimal FIPS 180-4 SHA-256 (zero extra dependencies) for verified exactness parity.
struct Sha256 {
    h: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_len: u64,
}

impl Sha256 {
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

    fn new() -> Self {
        Self {
            h: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buf: [0u8; 64],
            buf_len: 0,
            total_len: 0,
        }
    }

    fn compress(h: &mut [u32; 8], block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[4 * i],
                block[4 * i + 1],
                block[4 * i + 2],
                block[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = *h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(Self::K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    fn update(&mut self, mut data: &[u8]) {
        self.total_len += data.len() as u64;
        if self.buf_len > 0 {
            let take = (64 - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let blk = self.buf;
                Self::compress(&mut self.h, &blk);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let blk: &[u8; 64] = data[..64].try_into().unwrap();
            Self::compress(&mut self.h, blk);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    fn finish_hex(mut self) -> String {
        let bit_len = self.total_len * 8;
        self.buf[self.buf_len] = 0x80;
        self.buf_len += 1;
        if self.buf_len > 56 {
            self.buf[self.buf_len..64].fill(0);
            let blk = self.buf;
            Self::compress(&mut self.h, &blk);
            self.buf_len = 0;
        }
        self.buf[self.buf_len..56].fill(0);
        self.buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let blk = self.buf;
        Self::compress(&mut self.h, &blk);
        let mut s = String::with_capacity(64);
        for word in self.h {
            use std::fmt::Write as _;
            let _ = write!(&mut s, "{:08x}", word);
        }
        s
    }
}

fn sha256_hex(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    h.finish_hex()
}

fn decode_par_fused_sha(data: &[u8], threads: usize) -> Result<(usize, String), mibz2::Error> {
    let mut total = 0usize;
    let mut h = Sha256::new();
    mibz2::pooled::par_fused::decode_into(data, threads, |chunk: &[u8]| {
        total += chunk.len();
        h.update(chunk);
    })?;
    Ok((total, h.finish_hex()))
}

fn decode_inmem_sha(data: Arc<[u8]>, threads: usize) -> Result<(usize, String), std::io::Error> {
    let mut rdr =
        mibz2::BzReader::parallel_in_memory_as(data, threads, Some(threads.saturating_sub(1)));
    let mut total = 0usize;
    let mut h = Sha256::new();
    loop {
        let buf = rdr.fill_buf()?;
        let n = buf.len();
        if n == 0 {
            break;
        }
        total += n;
        h.update(buf);
        rdr.consume(n);
    }
    Ok((total, h.finish_hex()))
}

fn decode_par_fused_fast(data: &[u8], threads: usize) -> Result<(usize, u64), mibz2::Error> {
    let mut total = 0usize;
    let mut chk = 0u64;
    mibz2::pooled::par_fused::decode_into(data, threads, |chunk: &[u8]| {
        total += chunk.len();
        if let Some(&first) = chunk.first() {
            chk = chk.wrapping_add(u64::from(first));
        }
        if let Some(&last) = chunk.last() {
            chk = chk.wrapping_add(u64::from(last));
        }
    })?;
    Ok((total, chk))
}

fn decode_inmem_fast(data: Arc<[u8]>, threads: usize) -> Result<(usize, u64), std::io::Error> {
    let mut rdr =
        mibz2::BzReader::parallel_in_memory_as(data, threads, Some(threads.saturating_sub(1)));
    let mut total = 0usize;
    let mut chk = 0u64;
    loop {
        let buf = rdr.fill_buf()?;
        let n = buf.len();
        if n == 0 {
            break;
        }
        total += n;
        chk = chk.wrapping_add(u64::from(buf[0]));
        chk = chk.wrapping_add(u64::from(buf[n - 1]));
        rdr.consume(n);
    }
    Ok((total, chk))
}

fn run_l2_residency(data: &[u8], out_tsv: Option<&str>) {
    #[cfg(not(feature = "split-flatq"))]
    {
        let _ = (data, out_tsv);
        eprintln!("l2-residency requires --features split-flatq");
        std::process::exit(2);
    }
    #[cfg(feature = "split-flatq")]
    {
        const L2_BYTES: usize = 256 * 1024;
        let rows = mibz2::split_flatq_queue_census(data).expect("split_flatq_queue_census");
        if let Some(tsv_path) = out_tsv {
            let mut f = fs::File::create(tsv_path).expect("create l2 tsv");
            writeln!(
                f,
                "block_idx\tadmitted\tn\tm\tns\tactive_bytes\tflatq_bytes\toutq_bytes\tflatq_fits_256k\toutq_fits_256k"
            )
            .unwrap();
            for r in &rows {
                writeln!(
                    f,
                    "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    r.block_idx,
                    u8::from(r.admitted),
                    r.n,
                    r.m,
                    r.ns,
                    r.active_bytes,
                    r.flatq_bytes,
                    r.outq_bytes,
                    u8::from(r.admitted && r.flatq_bytes <= L2_BYTES),
                    u8::from(r.admitted && r.outq_bytes <= L2_BYTES),
                )
                .unwrap();
            }
        }
        let admitted: Vec<_> = rows.iter().filter(|r| r.admitted).collect();
        let n_total = rows.len();
        let n_adm = admitted.len();
        let flatq_fit = admitted
            .iter()
            .filter(|r| r.flatq_bytes <= L2_BYTES)
            .count();
        let outq_fit = admitted.iter().filter(|r| r.outq_bytes <= L2_BYTES).count();
        let mut fq_sorted: Vec<usize> = admitted.iter().map(|r| r.flatq_bytes).collect();
        let mut oq_sorted: Vec<usize> = admitted.iter().map(|r| r.outq_bytes).collect();
        fq_sorted.sort_unstable();
        oq_sorted.sort_unstable();
        let mean = |v: &[usize]| -> f64 {
            if v.is_empty() {
                0.0
            } else {
                v.iter().sum::<usize>() as f64 / (v.len() as f64 * 1024.0)
            }
        };
        let pct = |v: &[usize], p: f64| -> f64 {
            if v.is_empty() {
                0.0
            } else {
                let idx = ((v.len() - 1) as f64 * p).round() as usize;
                v[idx] as f64 / 1024.0
            }
        };
        println!(
            "{{\"total_blocks\":{},\"admitted_blocks\":{},\"l2_limit_kib\":256,\"flatq_fits_256k\":{},\"outq_fits_256k\":{},\"flatq_mean_kib\":{:.2},\"flatq_med_kib\":{:.2},\"flatq_p95_kib\":{:.2},\"flatq_max_kib\":{:.2},\"outq_mean_kib\":{:.2},\"outq_med_kib\":{:.2},\"outq_p95_kib\":{:.2},\"outq_max_kib\":{:.2}}}",
            n_total,
            n_adm,
            flatq_fit,
            outq_fit,
            mean(&fq_sorted),
            pct(&fq_sorted, 0.5),
            pct(&fq_sorted, 0.95),
            pct(&fq_sorted, 1.0),
            mean(&oq_sorted),
            pct(&oq_sorted, 0.5),
            pct(&oq_sorted, 0.95),
            pct(&oq_sorted, 1.0),
        );
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        eprintln!(
            "Usage:\n  verify <path> <threads>\n  malformed <path> <threads>\n  l2-residency <path> [out_tsv]\n  bench <par_fused|par_fused_inmem> <path> <threads> <reps>\n  perf-run <par_fused|par_fused_inmem> <path> <threads> <reps>"
        );
        std::process::exit(2);
    }
    match args[1].as_str() {
        "verify" => {
            let path = &args[2];
            let threads: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(10);
            let data = fs::read(path).expect("read input");
            let ref_out = mibz2::decode(&data).expect("ref decode");
            let ref_sha = sha256_hex(&ref_out);

            let (n_pf, sha_pf) = decode_par_fused_sha(&data, threads).expect("par_fused decode");
            assert_eq!(n_pf, ref_out.len(), "par_fused len mismatch on {}", path);
            assert_eq!(sha_pf, ref_sha, "par_fused sha mismatch on {}", path);

            let (n_1t, sha_1t) = decode_par_fused_sha(&data, 1).expect("par_fused 1t decode");
            assert_eq!(n_1t, ref_out.len(), "1t len mismatch on {}", path);
            assert_eq!(sha_1t, ref_sha, "1t sha mismatch on {}", path);

            let arc: Arc<[u8]> = Arc::from(data);
            let (n_im, sha_im) = decode_inmem_sha(arc, threads).expect("inmem decode");
            assert_eq!(n_im, ref_out.len(), "inmem len mismatch on {}", path);
            assert_eq!(sha_im, ref_sha, "inmem sha mismatch on {}", path);

            println!("OK {} bytes={} sha256={}", path, n_pf, sha_pf);
        }
        "malformed" => {
            let path = &args[2];
            let threads: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(10);
            let data = fs::read(path).expect("read malformed input");
            let ref_res = mibz2::decode(&data).map(|v| (v.len(), sha256_hex(&v)));
            let pf_res = decode_par_fused_sha(&data, threads);
            match (&ref_res, &pf_res) {
                (Ok(a), Ok(b)) => {
                    assert_eq!(a, b, "ok mismatch on {}", path);
                    println!("OK_MATCH {} bytes={}", path, a.0);
                }
                (Err(ea), Err(eb)) => {
                    assert_eq!(ea, eb, "err mismatch on {}: {:?} vs {:?}", path, ea, eb);
                    let arc: Arc<[u8]> = Arc::from(data);
                    let im_res = decode_inmem_sha(arc, threads);
                    assert!(
                        im_res.is_err(),
                        "inmem succeeded on malformed {}: {:?}",
                        path,
                        im_res
                    );
                    println!("ERR_MATCH {} err={:?}", path, eb.kind);
                }
                _ => panic!(
                    "parity mismatch on {}: ref={:?} pf={:?}",
                    path, ref_res, pf_res
                ),
            }
        }
        "l2-residency" => {
            let path = &args[2];
            let out_tsv = args.get(3).map(|s| s.as_str());
            let data = fs::read(path).expect("read input");
            run_l2_residency(&data, out_tsv);
        }
        "bench" => {
            if args.len() < 6 {
                eprintln!("Usage: bench <par_fused|par_fused_inmem> <path> <threads> <reps>");
                std::process::exit(2);
            }
            let mode = args[2].as_str();
            let path = &args[3];
            let threads: usize = args[4].parse().expect("threads");
            let reps: usize = args[5].parse().expect("reps");
            let data = fs::read(path).expect("read input");
            let arc: Arc<[u8]> = Arc::from(data);
            let run_once = || match mode {
                "par_fused" => decode_par_fused_fast(&arc, threads).expect("par_fused"),
                "par_fused_inmem" => decode_inmem_fast(Arc::clone(&arc), threads).expect("inmem"),
                other => panic!("unknown mode {}", other),
            };
            let (n0, c0) = run_once();
            black_box(c0);
            let mut times = Vec::with_capacity(reps);
            for _ in 0..reps {
                let t0 = Instant::now();
                let (n, c) = run_once();
                let dt = t0.elapsed().as_secs_f64() * 1000.0;
                assert_eq!(n, n0);
                black_box(c);
                times.push(dt);
            }
            times.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let med = times[times.len() / 2];
            let min = times[0];
            println!("{:.3}\t{:.3}\t{}", med, min, n0);
        }
        "perf-run" => {
            if args.len() < 6 {
                eprintln!("Usage: perf-run <par_fused|par_fused_inmem> <path> <threads> <reps>");
                std::process::exit(2);
            }
            let mode = args[2].as_str();
            let path = &args[3];
            let threads: usize = args[4].parse().expect("threads");
            let reps: usize = args[5].parse().expect("reps");
            let data = fs::read(path).expect("read input");
            let arc: Arc<[u8]> = Arc::from(data);
            let mut total_bytes = 0usize;
            for _ in 0..reps {
                let (n, c) = match mode {
                    "par_fused" => decode_par_fused_fast(&arc, threads).expect("par_fused"),
                    "par_fused_inmem" => {
                        decode_inmem_fast(Arc::clone(&arc), threads).expect("inmem")
                    }
                    other => panic!("unknown mode {}", other),
                };
                total_bytes += n;
                black_box(c);
            }
            println!("{}", total_bytes);
        }
        other => {
            eprintln!("Unknown command: {}", other);
            std::process::exit(2);
        }
    }
}
