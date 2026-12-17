//! Investigation A benchmark & corpus builder:
//! Comparing caller-supplied output buffer reuse vs reusable parallel decoder (threads +
//! scratch + recycled buffers) on:
//!   1. One large multi-block file (1x wikidata.bz2: 11.85 MiB -> 209.7 MB, 431 blocks, 12 streams)
//!   2. Many small files (128 mixed .bz2 files: tiny/medium 1-block, 2-4 block, multi-stream, empty)
//! Separating cold first call (including construction) from warm repeat calls, measuring
//! wall time, user/sys CPU time, minor page faults (`ru_minflt`), and peak RSS (`ru_maxrss`).

use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use mibz2::reusable::{decode_direct_fresh, decode_into_slice_fresh};
use mibz2::reusable_safe::SafeParallelDecoder;
use mibz2::{decode_block, Kernels, OutputBuf, ParallelDecoder, Scratch};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Timeval {
    tv_sec: i64,
    tv_usec: i64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rusage {
    ru_utime: Timeval,
    ru_stime: Timeval,
    ru_maxrss: i64,
    ru_ixrss: i64,
    ru_idrss: i64,
    ru_isrss: i64,
    ru_minflt: i64,
    ru_majflt: i64,
    ru_nswap: i64,
    ru_inblock: i64,
    ru_oublock: i64,
    ru_msgsnd: i64,
    ru_msgrcv: i64,
    ru_nsignals: i64,
    ru_nvcsw: i64,
    ru_nivcsw: i64,
}

extern "C" {
    fn getrusage(who: i32, usage: *mut Rusage) -> i32;
}

const RUSAGE_SELF: i32 = 0;

#[derive(Clone, Copy)]
struct Snap {
    t: Instant,
    utime_us: i64,
    stime_us: i64,
    minflt: i64,
    maxrss_kb: i64,
}

impl Snap {
    fn now() -> Self {
        let mut r = Rusage::default();
        let rc = unsafe { getrusage(RUSAGE_SELF, &mut r) };
        assert_eq!(rc, 0, "getrusage failed");
        Self {
            t: Instant::now(),
            utime_us: r.ru_utime.tv_sec * 1_000_000 + r.ru_utime.tv_usec,
            stime_us: r.ru_stime.tv_sec * 1_000_000 + r.ru_stime.tv_usec,
            minflt: r.ru_minflt,
            maxrss_kb: r.ru_maxrss,
        }
    }

    fn delta(self, end: Snap) -> Delta {
        Delta {
            wall_us: end.t.duration_since(self.t).as_micros() as u64,
            utime_us: (end.utime_us - self.utime_us).max(0) as u64,
            stime_us: (end.stime_us - self.stime_us).max(0) as u64,
            minflt: (end.minflt - self.minflt).max(0) as u64,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Delta {
    wall_us: u64,
    utime_us: u64,
    stime_us: u64,
    minflt: u64,
}

fn vmhwm_kb() -> u64 {
    let Ok(s) = std::fs::read_to_string("/proc/self/status") else {
        return 0;
    };
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            if let Some(num) = rest.split_whitespace().next() {
                if let Ok(v) = num.parse::<u64>() {
                    return v;
                }
            }
        }
    }
    0
}

fn fnv64(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x1000_0000_01b3);
    }
    h
}

fn fnv64_combine(acc: u64, bytes: &[u8]) -> u64 {
    let mut h = acc;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x1000_0000_01b3);
    }
    h ^= bytes.len() as u64;
    h.wrapping_mul(0x1000_0000_01b3)
}

#[derive(Default)]
struct BitWriter {
    out: Vec<u8>,
    buf: u64,
    n: u32,
}

impl BitWriter {
    fn put(&mut self, bits: u64, width: u32) {
        self.buf = (self.buf << width) | (bits & ((1u64 << width) - 1));
        self.n += width;
        while self.n >= 8 {
            self.n -= 8;
            self.out.push((self.buf >> self.n) as u8);
        }
    }
    fn finish(mut self) -> Vec<u8> {
        if self.n > 0 {
            self.out.push((self.buf << (8 - self.n)) as u8);
        }
        self.out
    }
}

fn build_wikidata(windows_dir: &Path, out_path: &Path) {
    let mut all_stream = Vec::new();
    let mut total_blocks = 0usize;
    let mut total_bytes = 0usize;
    for i in 0..12 {
        let path = windows_dir.join(format!("w{i:02}.bin"));
        let data = std::fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let first = (0..data.len() as u64 * 8 - 48)
            .find(|&b| {
                let mut br = Bits::at(&data, b);
                (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
            })
            .expect("find first block magic");
        let mut bit = first;
        let mut level = 9u32;
        let mut blocks = Vec::new();
        let mut want = Vec::new();
        let mut scratch: Scratch = Scratch::default();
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
                    let crc = decode_block(&b, Kernels::detect(), &mut scratch, &mut want)
                        .expect("decode window block");
                    blocks.push((bit, end, crc));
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
                Err((k, _)) => panic!("window w{i:02}: {k}"),
            }
        }
        let mut w = BitWriter::default();
        for &c in b"BZh9" {
            w.put(c as u64, 8);
        }
        for &(s, e, _) in &blocks {
            let mut br = Bits::at(&data, s);
            let mut left = e - s;
            while left > 0 {
                let n = left.min(32) as u32;
                w.put(br.bits(n) as u64, n);
                left -= n as u64;
            }
        }
        w.put(0x1772_4538_5090, 48);
        w.put(mibz2::combine(blocks.iter().map(|b| b.2)) as u64, 32);
        let stream = w.finish();
        total_blocks += blocks.len();
        total_bytes += want.len();
        all_stream.extend_from_slice(&stream);
    }
    if let Some(p) = out_path.parent() {
        std::fs::create_dir_all(p).unwrap();
    }
    std::fs::write(out_path, &all_stream).unwrap();
    eprintln!(
        "built {}: {} compressed bytes, {} decoded bytes, {} blocks",
        out_path.display(),
        all_stream.len(),
        total_bytes,
        total_blocks
    );
}

fn bzip2_compress(raw: &[u8], level: &str) -> Vec<u8> {
    let mut child = Command::new("bzip2")
        .args([level, "-c"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn bzip2");
    child.stdin.take().unwrap().write_all(raw).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "bzip2 failed");
    out.stdout
}

fn build_small_corpus(wikidata_bz2: &Path, small_dir: &Path) {
    std::fs::create_dir_all(small_dir).unwrap();
    let wd_bz = std::fs::read(wikidata_bz2).expect("read wikidata.bz2");
    let wd_raw = mibz2::decode_parallel(&wd_bz, 4).expect("decode wikidata.bz2");

    let mut seed = 0x51a7_9b3c_1f0e_4d2au64;
    fn next_u64(seed: &mut u64) -> u64 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        *seed
    }

    fn make_prose(seed: &mut u64, len: usize) -> Vec<u8> {
        let words = [
            b"memory ".as_slice(),
            b"reuse ",
            b"between ",
            b"parallel ",
            b"decodes ",
            b"avoids ",
            b"page ",
            b"faults ",
            b"and ",
            b"thread ",
            b"spawn ",
            b"overhead.\n",
        ];
        let mut out = Vec::with_capacity(len);
        while out.len() < len {
            let idx = (next_u64(seed) as usize) % words.len();
            out.extend_from_slice(words[idx]);
        }
        out.truncate(len);
        out
    }

    fn make_random(seed: &mut u64, len: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(len);
        for _ in 0..len {
            out.push(next_u64(seed) as u8);
        }
        out
    }

    fn make_runs(seed: &mut u64, len: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(len);
        while out.len() < len {
            let b = (next_u64(seed) % 26) as u8 + b'A';
            let r = ((next_u64(seed) % 220) as usize + 5).min(len - out.len());
            out.resize(out.len() + r, b);
        }
        out
    }

    let mut files: Vec<(String, Vec<u8>, usize)> = Vec::new();
    let mut wd_off = 0usize;
    let mut next_wd = |len: usize| -> Vec<u8> {
        let start = wd_off % (wd_raw.len() - len);
        wd_off += len + 13_337;
        wd_raw[start..start + len].to_vec()
    };

    // 1. 32 tiny 1-block files (1 KiB .. 32 KiB)
    for i in 0..32 {
        let len = 1024 + (i * 997);
        let raw = match i % 3 {
            0 => next_wd(len),
            1 => make_prose(&mut seed, len),
            _ => make_random(&mut seed, len),
        };
        let bz = bzip2_compress(&raw, "-9");
        files.push((format!("tiny_{i:02}"), bz, raw.len()));
    }
    // 2. 48 medium 1-block files (64 KiB .. 450 KiB)
    for i in 0..48 {
        let len = 65_536 + (i * 8_000);
        let raw = match i % 4 {
            0 => next_wd(len),
            1 => make_prose(&mut seed, len),
            2 => make_runs(&mut seed, len),
            _ => make_random(&mut seed, len.min(180_000)),
        };
        let bz = bzip2_compress(&raw, "-9");
        files.push((format!("med1b_{i:02}"), bz, raw.len()));
    }
    // 3. 32 small multi-block files (2..4 blocks: 220 KiB .. 420 KiB at -1, and 1.1..1.6 MiB at -9)
    for i in 0..32 {
        let (raw, lvl) = if i < 24 {
            let len = 220_000 + (i * 8_500);
            let raw = if i % 2 == 0 {
                next_wd(len)
            } else {
                make_prose(&mut seed, len)
            };
            (raw, "-1")
        } else {
            let len = 1_100_000 + ((i - 24) * 65_000);
            (next_wd(len), "-9")
        };
        let bz = bzip2_compress(&raw, lvl);
        files.push((format!("multi_{i:02}"), bz, raw.len()));
    }
    // 4. 8 multi-stream small files (2..3 concatenated streams)
    for i in 0..8 {
        let a = next_wd(48_000 + i * 4_000);
        let b = make_prose(&mut seed, 36_000 + i * 3_000);
        let c = make_runs(&mut seed, 24_000 + i * 2_000);
        let mut bz = bzip2_compress(&a, "-1");
        bz.extend_from_slice(&bzip2_compress(&b, "-5"));
        if i % 2 == 0 {
            bz.extend_from_slice(&bzip2_compress(&c, "-9"));
        }
        let raw_len = a.len() + b.len() + if i % 2 == 0 { c.len() } else { 0 };
        files.push((format!("mstream_{i:02}"), bz, raw_len));
    }
    // 5. 8 empty valid streams
    for i in 0..8 {
        let lvl = format!("-{}", (i % 9) + 1);
        let bz = bzip2_compress(&[], &lvl);
        files.push((format!("empty_{i:02}"), bz, 0));
    }

    assert_eq!(files.len(), 128);
    let mut total_comp = 0usize;
    let mut total_raw = 0usize;
    let mut max_raw = 0usize;
    let mut total_blocks = 0usize;
    for (idx, (label, bz, raw_len)) in files.iter().enumerate() {
        let p = small_dir.join(format!("{idx:03}_{label}.bz2"));
        std::fs::write(&p, bz).unwrap();
        total_comp += bz.len();
        total_raw += *raw_len;
        max_raw = max_raw.max(*raw_len);
        // Count blocks via mibz2::scan
        let blks = mibz2::scan(bz).count();
        total_blocks += blks;
    }
    eprintln!(
        "built 128 small files in {}: comp={} B, raw={} B, max_file_raw={} B, total_blocks={}",
        small_dir.display(),
        total_comp,
        total_raw,
        max_raw,
        total_blocks
    );
}

fn bench_large(arm: &str, path: &Path, threads: usize, repeats: usize) {
    let data = std::fs::read(path).expect("read large bz2");
    // Exact upper bound for pre-sized caller slice arms (e.g. 220 MiB > 209.7 MiB wikidata).
    let slice_cap = 220 << 20;

    let mut out_bytes = 0usize;
    let mut out_hash = 0u64;

    let s0 = Snap::now();
    // Construct arm state (charged explicitly!)
    let mut par_dec: Option<ParallelDecoder> = None;
    let mut safe_dec: Option<SafeParallelDecoder> = None;
    let mut caller_slice: Vec<u8> = Vec::new();
    let mut caller_vec: Vec<u8> = Vec::new();
    let mut caller_obuf = OutputBuf::new();

    match arm {
        "B0_baseline_par" | "B1_fresh_direct" => {}
        "O_caller_slice" => {
            caller_slice = vec![0u8; slice_cap];
        }
        "D_reusable_vec" => {
            par_dec = Some(ParallelDecoder::new(threads));
        }
        "DO_slice" => {
            par_dec = Some(ParallelDecoder::new(threads));
            caller_slice = vec![0u8; slice_cap];
        }
        "DO_buf" => {
            par_dec = Some(ParallelDecoder::new(threads));
        }
        "DO_vec_resize" => {
            par_dec = Some(ParallelDecoder::new(threads));
        }
        "DO_vec_copy" => {
            safe_dec = Some(SafeParallelDecoder::new(threads));
        }
        "DO_slice_safe" => {
            safe_dec = Some(SafeParallelDecoder::new(threads));
            caller_slice = vec![0u8; slice_cap];
        }
        other => panic!("unknown arm {other}"),
    }
    let s_after_ctor = Snap::now();
    let ctor_d = s0.delta(s_after_ctor);

    let mut iter_deltas: Vec<Delta> = Vec::with_capacity(repeats + 1);
    for iter in 0..=repeats {
        let t0 = Snap::now();
        let (len, h) = match arm {
            "B0_baseline_par" => {
                let v = mibz2::decode_parallel(&data, threads).unwrap();
                (v.len(), fnv64(&v))
            }
            "B1_fresh_direct" => {
                let v = decode_direct_fresh(&data, threads).unwrap();
                (v.len(), fnv64(&v))
            }
            "O_caller_slice" => {
                let n = decode_into_slice_fresh(&data, &mut caller_slice, threads).unwrap();
                (n, fnv64(&caller_slice[..n]))
            }
            "D_reusable_vec" => {
                let v = par_dec.as_mut().unwrap().decode(&data).unwrap();
                (v.len(), fnv64(&v))
            }
            "DO_slice" => {
                let n = par_dec
                    .as_mut()
                    .unwrap()
                    .decode_into_slice(&data, &mut caller_slice)
                    .unwrap();
                (n, fnv64(&caller_slice[..n]))
            }
            "DO_buf" => {
                let n = par_dec
                    .as_mut()
                    .unwrap()
                    .decode_into_buf(&data, &mut caller_obuf)
                    .unwrap();
                (n, fnv64(caller_obuf.as_slice()))
            }
            "DO_vec_resize" => {
                caller_vec.clear();
                let n = par_dec
                    .as_mut()
                    .unwrap()
                    .decode_into(&data, &mut caller_vec)
                    .unwrap();
                (n, fnv64(&caller_vec[..n]))
            }
            "DO_vec_copy" => {
                caller_vec.clear();
                let n = safe_dec
                    .as_mut()
                    .unwrap()
                    .decode_into(&data, &mut caller_vec)
                    .unwrap();
                (n, fnv64(&caller_vec[..n]))
            }
            "DO_slice_safe" => {
                let n = safe_dec
                    .as_mut()
                    .unwrap()
                    .decode_into_slice(&data, &mut caller_slice)
                    .unwrap();
                (n, fnv64(&caller_slice[..n]))
            }
            _ => unreachable!(),
        };
        let t1 = Snap::now();
        if iter == 0 {
            out_bytes = len;
            out_hash = h;
        } else {
            assert_eq!(len, out_bytes, "len mismatch on iter {iter}");
            assert_eq!(h, out_hash, "hash mismatch on iter {iter}");
        }
        iter_deltas.push(t0.delta(t1));
    }

    let end = Snap::now();
    let first = iter_deltas[0];
    let mut rep_json = String::from("[");
    for (idx, d) in iter_deltas[1..].iter().enumerate() {
        if idx > 0 {
            rep_json.push(',');
        }
        rep_json.push_str(&format!(
            "{{\"iter\":{},\"wall_us\":{},\"utime_us\":{},\"stime_us\":{},\"minflt\":{}}}",
            idx + 1,
            d.wall_us,
            d.utime_us,
            d.stime_us,
            d.minflt
        ));
    }
    rep_json.push(']');

    println!(
        "{{\"workload\":\"large\",\"arm\":\"{arm}\",\"threads\":{threads},\"out_bytes\":{out_bytes},\"hash\":\"{out_hash:016x}\",\"construct_us\":{},\"construct_utime_us\":{},\"construct_stime_us\":{},\"construct_minflt\":{},\"first_us\":{},\"first_utime_us\":{},\"first_stime_us\":{},\"first_minflt\":{},\"first_total_us\":{},\"repeats\":{rep_json},\"ru_maxrss_kb\":{},\"vmhwm_kb\":{}}}",
        ctor_d.wall_us,
        ctor_d.utime_us,
        ctor_d.stime_us,
        ctor_d.minflt,
        first.wall_us,
        first.utime_us,
        first.stime_us,
        first.minflt,
        ctor_d.wall_us + first.wall_us,
        end.maxrss_kb,
        vmhwm_kb()
    );
}

fn bench_small(arm: &str, small_dir: &Path, threads: usize, repeat_passes: usize) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(small_dir)
        .expect("read small dir")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("bz2"))
        .collect();
    entries.sort();
    assert!(!entries.is_empty(), "no bz2 files in small_dir");
    let inputs: Vec<Vec<u8>> = entries
        .iter()
        .map(|p| std::fs::read(p).expect("read small bz2"))
        .collect();

    // Pre-sized caller slice ceiling for small files (4 MiB > largest 1.6 MiB file).
    let slice_cap = 4 << 20;

    let s0 = Snap::now();
    let mut par_dec: Option<ParallelDecoder> = None;
    let mut safe_dec: Option<SafeParallelDecoder> = None;
    let mut caller_slice: Vec<u8> = Vec::new();
    let mut caller_vec: Vec<u8> = Vec::new();
    let mut caller_obuf = OutputBuf::new();

    match arm {
        "B0_baseline_par" | "B0_baseline_seq" | "B1_fresh_direct" => {}
        "O_caller_slice" => {
            caller_slice = vec![0u8; slice_cap];
        }
        "D_reusable_vec" => {
            par_dec = Some(ParallelDecoder::new(threads));
        }
        "DO_slice" => {
            par_dec = Some(ParallelDecoder::new(threads));
            caller_slice = vec![0u8; slice_cap];
        }
        "DO_buf" => {
            par_dec = Some(ParallelDecoder::new(threads));
        }
        "DO_vec_resize" => {
            par_dec = Some(ParallelDecoder::new(threads));
        }
        "DO_vec_copy" => {
            safe_dec = Some(SafeParallelDecoder::new(threads));
        }
        "DO_slice_safe" => {
            safe_dec = Some(SafeParallelDecoder::new(threads));
            caller_slice = vec![0u8; slice_cap];
        }
        other => panic!("unknown arm {other}"),
    }
    let s_after_ctor = Snap::now();
    let ctor_d = s0.delta(s_after_ctor);

    let mut pass_deltas = Vec::with_capacity(repeat_passes + 1);
    let mut file0_d = Delta::default();
    let mut total_out_bytes = 0usize;
    let mut ref_hash = 0u64;

    for pass in 0..=repeat_passes {
        let p0 = Snap::now();
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mut pass_bytes = 0usize;
        for (idx, data) in inputs.iter().enumerate() {
            let f0 = if pass == 0 && idx == 0 {
                Some(Snap::now())
            } else {
                None
            };
            match arm {
                "B0_baseline_par" => {
                    let v = mibz2::decode_parallel(data, threads).unwrap();
                    pass_bytes += v.len();
                    h = fnv64_combine(h, &v);
                }
                "B0_baseline_seq" => {
                    let v = mibz2::decode(data).unwrap();
                    pass_bytes += v.len();
                    h = fnv64_combine(h, &v);
                }
                "B1_fresh_direct" => {
                    let v = decode_direct_fresh(data, threads).unwrap();
                    pass_bytes += v.len();
                    h = fnv64_combine(h, &v);
                }
                "O_caller_slice" => {
                    let n = decode_into_slice_fresh(data, &mut caller_slice, threads).unwrap();
                    pass_bytes += n;
                    h = fnv64_combine(h, &caller_slice[..n]);
                }
                "D_reusable_vec" => {
                    let v = par_dec.as_mut().unwrap().decode(data).unwrap();
                    pass_bytes += v.len();
                    h = fnv64_combine(h, &v);
                }
                "DO_slice" => {
                    let n = par_dec
                        .as_mut()
                        .unwrap()
                        .decode_into_slice(data, &mut caller_slice)
                        .unwrap();
                    pass_bytes += n;
                    h = fnv64_combine(h, &caller_slice[..n]);
                }
                "DO_buf" => {
                    let n = par_dec
                        .as_mut()
                        .unwrap()
                        .decode_into_buf(data, &mut caller_obuf)
                        .unwrap();
                    pass_bytes += n;
                    h = fnv64_combine(h, caller_obuf.as_slice());
                }
                "DO_vec_resize" => {
                    caller_vec.clear();
                    let n = par_dec
                        .as_mut()
                        .unwrap()
                        .decode_into(data, &mut caller_vec)
                        .unwrap();
                    pass_bytes += n;
                    h = fnv64_combine(h, &caller_vec[..n]);
                }
                "DO_vec_copy" => {
                    caller_vec.clear();
                    let n = safe_dec
                        .as_mut()
                        .unwrap()
                        .decode_into(data, &mut caller_vec)
                        .unwrap();
                    pass_bytes += n;
                    h = fnv64_combine(h, &caller_vec[..n]);
                }
                "DO_slice_safe" => {
                    let n = safe_dec
                        .as_mut()
                        .unwrap()
                        .decode_into_slice(data, &mut caller_slice)
                        .unwrap();
                    pass_bytes += n;
                    h = fnv64_combine(h, &caller_slice[..n]);
                }
                _ => unreachable!(),
            }
            if let Some(fs) = f0 {
                file0_d = fs.delta(Snap::now());
            }
        }
        let p1 = Snap::now();
        if pass == 0 {
            total_out_bytes = pass_bytes;
            ref_hash = h;
        } else {
            assert_eq!(pass_bytes, total_out_bytes);
            assert_eq!(h, ref_hash);
        }
        pass_deltas.push(p0.delta(p1));
    }

    let end = Snap::now();
    let pass0 = pass_deltas[0];
    let mut rep_json = String::from("[");
    for (idx, d) in pass_deltas[1..].iter().enumerate() {
        if idx > 0 {
            rep_json.push(',');
        }
        rep_json.push_str(&format!(
            "{{\"pass\":{},\"wall_us\":{},\"utime_us\":{},\"stime_us\":{},\"minflt\":{}}}",
            idx + 1,
            d.wall_us,
            d.utime_us,
            d.stime_us,
            d.minflt
        ));
    }
    rep_json.push(']');

    println!(
        "{{\"workload\":\"small\",\"files\":{},\"arm\":\"{arm}\",\"threads\":{threads},\"out_bytes\":{total_out_bytes},\"hash\":\"{ref_hash:016x}\",\"construct_us\":{},\"construct_minflt\":{},\"file0_us\":{},\"file0_minflt\":{},\"pass0_us\":{},\"pass0_utime_us\":{},\"pass0_stime_us\":{},\"pass0_minflt\":{},\"pass0_total_us\":{},\"repeats\":{rep_json},\"ru_maxrss_kb\":{},\"vmhwm_kb\":{}}}",
        inputs.len(),
        ctor_d.wall_us,
        ctor_d.minflt,
        file0_d.wall_us,
        file0_d.minflt,
        pass0.wall_us,
        pass0.utime_us,
        pass0.stime_us,
        pass0.minflt,
        ctor_d.wall_us + pass0.wall_us,
        end.maxrss_kb,
        vmhwm_kb()
    );
}

/// Measure uncached per-CPU sysfs reads vs cached `Plan::for_threads` and `StreamDecoder::new`.
fn bench_sysfs(iters: usize) {
    fn uncached_physical_cores() -> Option<usize> {
        let status = std::fs::read_to_string("/proc/self/status").ok()?;
        let allowed = status
            .lines()
            .find_map(|l| l.strip_prefix("Cpus_allowed_list:"))?
            .trim();
        let mut cores = std::collections::BTreeSet::new();
        for part in allowed.split(',') {
            let (a, b) = part.split_once('-').unwrap_or((part, part));
            let (a, b): (usize, usize) = (a.parse().ok()?, b.parse().ok()?);
            for c in a..=b {
                let t = format!("/sys/devices/system/cpu/cpu{c}/topology");
                let Ok(core) = std::fs::read_to_string(format!("{t}/core_id")) else {
                    continue;
                };
                let pkg = std::fs::read_to_string(format!("{t}/physical_package_id")).ok()?;
                cores.insert((pkg.trim().to_string(), core.trim().to_string()));
            }
        }
        (!cores.is_empty()).then_some(cores.len())
    }

    // 1. Cold Plan::for_threads(4) (populates FACTS)
    let t0 = Instant::now();
    let p0 = mibz2::parallel::Plan::for_threads(4);
    let cached_cold_us = t0.elapsed().as_nanos() as f64 / 1000.0;

    // 2. Warm cached Plan::for_threads(4)
    let mut cached_warm = Vec::with_capacity(iters);
    for _ in 0..iters {
        let t = Instant::now();
        let p = mibz2::parallel::Plan::for_threads(4);
        assert_eq!(p, p0);
        cached_warm.push(t.elapsed().as_nanos() as f64 / 1000.0);
    }

    // 3. Uncached physical_cores (re-opening sysfs every time)
    let mut uncached = Vec::with_capacity(iters);
    for _ in 0..iters {
        let t = Instant::now();
        let c = uncached_physical_cores().unwrap();
        assert!(c >= 1);
        uncached.push(t.elapsed().as_nanos() as f64 / 1000.0);
    }

    // 4. Warm StreamDecoder::new(4, 16, Kernels::detect()) (with cached sysfs) vs ParallelDecoder::new(4)
    let k = Kernels::detect();
    let mut sd_new = Vec::with_capacity(iters);
    for _ in 0..iters {
        let t = Instant::now();
        let dec = mibz2::StreamDecoder::new(4, 16, k);
        sd_new.push(t.elapsed().as_nanos() as f64 / 1000.0);
        drop(dec);
    }
    let mut pd_new = Vec::with_capacity(iters);
    for _ in 0..iters {
        let t = Instant::now();
        let dec = ParallelDecoder::new(4);
        pd_new.push(t.elapsed().as_nanos() as f64 / 1000.0);
        drop(dec);
    }

    let med = |v: &mut Vec<f64>| -> f64 {
        v.sort_by(|a, b| a.total_cmp(b));
        v[v.len() / 2]
    };
    println!(
        "{{\"workload\":\"sysfs\",\"iters\":{iters},\"cached_plan_cold_us\":{cached_cold_us:.2},\"cached_plan_warm_med_us\":{:.2},\"uncached_sysfs_med_us\":{:.2},\"stream_decoder_new_med_us\":{:.2},\"parallel_decoder_new_med_us\":{:.2}}}",
        med(&mut cached_warm),
        med(&mut uncached),
        med(&mut sd_new),
        med(&mut pd_new),
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("--build-wikidata") => {
            build_wikidata(Path::new(&args[2]), Path::new(&args[3]));
        }
        Some("--build-small") => {
            build_small_corpus(Path::new(&args[2]), Path::new(&args[3]));
        }
        Some("--bench-large") => {
            let arm = &args[2];
            let path = Path::new(&args[3]);
            let threads: usize = args[4].parse().unwrap();
            let repeats: usize = args[5].parse().unwrap();
            bench_large(arm, path, threads, repeats);
        }
        Some("--bench-small") => {
            let arm = &args[2];
            let dir = Path::new(&args[3]);
            let threads: usize = args[4].parse().unwrap();
            let passes: usize = args[5].parse().unwrap();
            bench_small(arm, dir, threads, passes);
        }
        Some("--bench-sysfs") => {
            let iters: usize = args[2].parse().unwrap();
            bench_sysfs(iters);
        }
        _ => {
            eprintln!("Usage:");
            eprintln!("  reuse_bench --build-wikidata WINDOWS_DIR OUT_BZ2");
            eprintln!("  reuse_bench --build-small WIKIDATA_BZ2 SMALL_DIR");
            eprintln!("  reuse_bench --bench-large ARM WIKIDATA_BZ2 THREADS REPEATS");
            eprintln!("  reuse_bench --bench-small ARM SMALL_DIR THREADS REPEAT_PASSES");
            eprintln!("  reuse_bench --bench-sysfs ITERS");
            std::process::exit(2);
        }
    }
}
