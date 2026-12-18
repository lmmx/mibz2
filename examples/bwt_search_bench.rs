//! Research only (`bwt-search`, claim backward-search): the prototype's exactness checks and
//! timings. research/explorations/backward-search/README.md says how each result was made.
//!
//!   bwt_search_bench check FILE PATTERN...          every route and worker count against the
//!                                                   reference (production's per-block decode
//!                                                   plus an overlapping memmem): count, block
//!                                                   list and lines, byte for byte
//!   bwt_search_bench time FILE REPS W ANSWER PATTERN...  ABAB-interleaved wall times, one TSV
//!                                                   row a rep and arm (ANSWER: count | lines)
//!   bwt_search_bench error FILE                     production's error beside every route's
use mibz2::search::{self, Options};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{decode_block, Kernels, Scratch};
use std::time::Instant;

fn pat_of(s: &str) -> Vec<u8> {
    s.replace("\\n", "\n").into_bytes()
}

/// Overlapping occurrence starts
fn starts(h: &[u8], p: &[u8]) -> Vec<usize> {
    let f = memchr::memmem::Finder::new(p);
    let mut v = Vec::new();
    let mut at = 0;
    while let Some(i) = f.find(&h[at..]) {
        v.push(at + i);
        at += i + 1;
    }
    v
}

/// The lines holding an occurrence (pattern without newline), concatenated, and how many
fn ref_lines(x: &[u8], st: &[usize], out: &mut Vec<u8>) -> u64 {
    let mut n = 0;
    let mut done_to = 0usize; // lines before this offset are given out
    for &s in st {
        if s < done_to {
            continue;
        }
        let a = memchr::memrchr(b'\n', &x[..s]).map_or(0, |i| i + 1);
        let b = memchr::memchr(b'\n', &x[s..]).map_or(x.len(), |i| s + i + 1);
        out.extend_from_slice(&x[a..b]);
        n += 1;
        done_to = b;
    }
    n
}

/// Production's per-block decode: the whole output and each block's length
fn reference(data: &[u8]) -> (Vec<u8>, Vec<usize>) {
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(data));
    let mut s = Scratch::<mibz2::bwt::OpenCells>::default();
    let (mut out, mut lens, mut spent) = (Vec::new(), Vec::new(), Vec::new());
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut spent)).unwrap() {
        let before = out.len();
        decode_block(&b, k, &mut s, &mut out).unwrap();
        lens.push(out.len() - before);
        spent = b.syms;
    }
    (out, lens)
}

fn routes(w: usize) -> Vec<(String, Options)> {
    let mut v = Vec::new();
    for (name, par, all, cert) in [
        ("parallel", true, false, true),
        ("nocert", true, false, false),
        ("serial", false, false, true),
        ("verify_all", true, true, true),
    ] {
        let mut o = Options::new(w);
        o.parallel_scan = par;
        o.verify_all = all;
        o.certify = cert;
        v.push((format!("{name}/{w}"), o));
    }
    v
}

fn check(data: &[u8], pats: &[String]) {
    let (x, lens) = reference(data);
    let mut bounds = vec![0usize];
    for l in &lens {
        bounds.push(bounds.last().unwrap() + l);
    }
    println!("pattern\troute\tcount\tref_count\tblocks\tref_blocks\tlines\tref_lines\tline_bytes_equal\tcandidates\thit_blocks\tseam_decodes\tline_decodes\truns\tfell_back\tnblocks\tcertified\tverdict");
    let mut fails = 0;
    for name in pats {
        let p = pat_of(name);
        let st = starts(&x, &p);
        let mut ref_blocks: Vec<(u64, u64)> = Vec::new();
        for &s in &st {
            let b = bounds.partition_point(|&e| e <= s) - 1;
            match ref_blocks.last_mut() {
                Some((bb, c)) if *bb == b as u64 => *c += 1,
                _ => ref_blocks.push((b as u64, 1)),
            }
        }
        let has_nl = p.contains(&b'\n');
        let mut rl = Vec::new();
        let rn = if has_nl {
            0
        } else {
            ref_lines(&x, &st, &mut rl)
        };
        for w in [1, 4] {
            for (route, o) in routes(w) {
                let (c, s1) = search::count(data, &p, o).unwrap();
                let (bl, _) = search::blocks(data, &p, o).unwrap();
                let bl: Vec<(u64, u64)> = bl.iter().map(|b| (b.block, b.count)).collect();
                let (mut lout, mut ln) = (Vec::new(), 0);
                if !has_nl {
                    ln = search::lines(data, &p, o, |q| lout.extend_from_slice(q))
                        .unwrap()
                        .0;
                }
                let ok = c == st.len() as u64 && bl == ref_blocks && ln == rn && lout == rl;
                fails += usize::from(!ok);
                println!(
                    "{name}\t{route}\t{c}\t{}\t{}\t{}\t{ln}\t{rn}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    st.len(),
                    bl.len(),
                    ref_blocks.len(),
                    lout == rl,
                    s1.candidates,
                    s1.hit_blocks,
                    s1.seam_decodes,
                    s1.line_decodes,
                    s1.runts,
                    s1.fell_back,
                    s1.blocks,
                    s1.certified,
                    if ok { "EXACT" } else { "MISMATCH" }
                );
            }
        }
    }
    eprintln!("{fails} mismatches");
    if fails > 0 {
        std::process::exit(1);
    }
}

fn baseline(data: &[u8], w: usize, p: &[u8], lines: bool, sink: &mut Vec<u8>) -> u64 {
    let x = mibz2::decode_parallel(data, w).unwrap();
    let st = starts(&x, p);
    if lines {
        ref_lines(&x, &st, sink)
    } else {
        st.len() as u64
    }
}

/// The shipped in-memory parallel reader (`BzReader::parallel_in_memory`), its blocks searched
/// as they are lent, nothing materialised: occurrences across chunks by a |P| - 1 carry, lines
/// across chunks by the open line's bytes
fn stream(data: &std::sync::Arc<[u8]>, w: usize, p: &[u8], lines: bool, sink: &mut Vec<u8>) -> u64 {
    use std::io::BufRead;
    let mut r = mibz2::BzReader::parallel_in_memory(data.clone(), w);
    let f = memchr::memmem::Finder::new(p);
    let m = p.len() - 1;
    let (mut n, mut carry, mut partial) = (0u64, Vec::new(), Vec::new());
    loop {
        let chunk = r.fill_buf().unwrap();
        if chunk.is_empty() {
            break;
        }
        let len = chunk.len();
        if !lines {
            // occurrences starting in the carry and ending in this chunk, then inside it
            let mut seam = carry.clone();
            seam.extend_from_slice(&chunk[..m.min(len)]);
            n += starts(&seam, p)
                .iter()
                .filter(|&&s| s < carry.len() && s + p.len() > carry.len())
                .count() as u64;
            let mut at = 0;
            while let Some(i) = f.find(&chunk[at..]) {
                n += 1;
                at += i + 1;
            }
            carry.extend_from_slice(&chunk[len - m.min(len)..]);
            if carry.len() > m {
                carry.drain(..carry.len() - m);
            }
        } else {
            let mut rest: &[u8] = chunk;
            if !partial.is_empty() {
                match memchr::memchr(b'\n', rest) {
                    Some(i) => {
                        partial.extend_from_slice(&rest[..=i]);
                        if f.find(&partial).is_some() {
                            sink.extend_from_slice(&partial);
                            n += 1;
                        }
                        partial.clear();
                        rest = &rest[i + 1..];
                    }
                    None => {
                        partial.extend_from_slice(rest);
                        rest = &[];
                    }
                }
            }
            if let Some(last) = memchr::memrchr(b'\n', rest) {
                let st = starts(&rest[..=last], p);
                n += ref_lines(&rest[..=last], &st, sink);
                partial.extend_from_slice(&rest[last + 1..]);
            } else {
                partial.extend_from_slice(rest);
            }
        }
        r.consume(len);
    }
    if lines && !partial.is_empty() && f.find(&partial).is_some() {
        sink.extend_from_slice(&partial);
        n += 1;
    }
    n
}

fn time(data: &[u8], reps: usize, w: usize, answer: &str, pats: &[String]) {
    let lines = answer == "lines";
    let shared: std::sync::Arc<[u8]> = data.into();
    println!("pattern\tw\tanswer\trep\tarm\tms\tresult\tcandidates\tblocks\tcertified\tdecoded");
    for name in pats {
        let p = pat_of(name);
        for rep in 0..reps {
            let mut arms: Vec<&str> = std::env::var("ARMS")
                .map(|a| {
                    a.split(',')
                        .map(|x| &*Box::leak(x.to_string().into_boxed_str()))
                        .collect()
                })
                .unwrap_or_else(|_| vec!["baseline", "stream", "parallel", "serial"]);
            if rep % 2 == 1 {
                arms.reverse();
            }
            for arm in arms {
                let mut sink = Vec::new();
                let t = Instant::now();
                let (res, st) = match arm {
                    "baseline" => (
                        baseline(data, w, &p, lines, &mut sink),
                        search::Stats::default(),
                    ),
                    "stream" => (
                        stream(&shared, w, &p, lines, &mut sink),
                        search::Stats::default(),
                    ),
                    _ => {
                        let mut o = Options::new(w);
                        o.parallel_scan = arm != "serial";
                        o.certify = arm != "nocert";
                        if lines {
                            search::lines(data, &p, o, |q| sink.extend_from_slice(q)).unwrap()
                        } else {
                            search::count(data, &p, o).unwrap()
                        }
                    }
                };
                let ms = t.elapsed().as_secs_f64() * 1e3;
                std::hint::black_box(&sink);
                println!(
                    "{name}\t{w}\t{answer}\t{rep}\t{arm}\t{ms:.2}\t{res}\t{}\t{}\t{}\t{}",
                    st.candidates,
                    st.blocks,
                    st.certified,
                    st.blocks - st.crc_unchecked
                );
            }
        }
    }
}

fn error(data: &[u8], pat: &[u8]) {
    let prod = mibz2::decode(data).err();
    let par = mibz2::decode_parallel(data, 4).err();
    println!("decode\t{prod:?}");
    println!("decode_parallel\t{par:?}");
    for w in [1, 4] {
        for (route, o) in routes(w) {
            let r = search::count(data, pat, o).err();
            let l = search::lines(data, pat, o, |_| {}).err();
            println!("{route}\tcount {r:?}\tlines {l:?}");
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[2]).unwrap();
    match a[1].as_str() {
        "check" => check(&data, &a[3..]),
        "time" => time(
            &data,
            a[3].parse().unwrap(),
            a[4].parse().unwrap(),
            &a[5],
            &a[6..],
        ),
        "error" => error(&data, &pat_of(&a[3])),
        "bits" => {
            let mut sc = Scanner::new(SliceSource(&data));
            let mut spent = Vec::new();
            while let Ok(Event::Block {
                index,
                bit,
                end,
                symbols: b,
                ..
            }) = sc.next(std::mem::take(&mut spent))
            {
                println!("{index}\t{bit}\t{end}\t{}", b.syms.len());
                spent = b.syms;
            }
        }
        "dump" => {
            use std::io::Write;
            std::io::stdout()
                .write_all(&mibz2::decode(&data).unwrap())
                .unwrap();
        }
        m => panic!("mode {m}"),
    }
}
