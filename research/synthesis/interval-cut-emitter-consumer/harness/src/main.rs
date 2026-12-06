//! One arm per process: `open` (Open's own prebuilt tables) or `residual` (the census-chosen
//! interval cut's residual as an Open-format table), both replayed through the shipped walk.
//! See ../README.md for the frozen registration. Research only.
#![forbid(unsafe_code)]

use mibz2::ideal::{construction, Mode};
use mibz2::BzReader;
use std::io::{self, Read, Write};
use std::process::{Command, Stdio};
use std::time::Instant;

const INLINE: usize = 16;
const LONG: u8 = u8::MAX;

/// Expand capped run records `(byte << 8) | width` into the column.
fn column(records: &[u16]) -> Vec<u8> {
    let mut l = Vec::new();
    for &r in records {
        l.extend(std::iter::repeat((r >> 8) as u8).take(usize::from(r & 255)));
    }
    l
}

/// The census grid point k/16 snapped to the nearest F-bucket boundary (ties to the lower).
fn snapped(counts: &[u32; 256], n: usize, k: usize) -> usize {
    let target = (k * n / 16) as i64;
    let mut best = 0i64;
    let mut acc = 0i64;
    for &c in counts {
        if c > 0 {
            acc += i64::from(c);
            if (acc - target).abs() < (best - target).abs() {
                best = acc;
            }
        }
    }
    best as usize
}

struct Group {
    first: usize,
    width: usize,
    exit: usize,
    /// Forward spelling (offset, len) in the token pool; a literal group is its byte.
    spell: (usize, usize),
    literal: Option<u8>,
}

/// Build the residual Open-format table, or `None` to keep Open's own.
fn residual(records: &[u16], n: u32, p: u32) -> Option<construction::Substitute> {
    let l = column(records);
    let n = n as usize;
    let p = p as usize;
    if l.len() != n || p >= n {
        return None;
    }
    let mut counts = [0u32; 256];
    for &b in &l {
        counts[usize::from(b)] += 1;
    }
    let mut base = [0usize; 256];
    let mut acc = 0usize;
    for c in 0..256 {
        base[c] = acc;
        acc += counts[c] as usize;
    }
    let mut next = base;
    let lf: Vec<usize> = l
        .iter()
        .map(|&b| {
            let t = next[usize::from(b)];
            next[usize::from(b)] += 1;
            t
        })
        .collect();
    let (lo, hi) = (snapped(&counts, n, 1), snapped(&counts, n, 4));
    if lo >= hi {
        return None;
    }
    let inside = |x: usize| lo <= x && x < hi;
    // Mark transport: first LF-iterate of p in I, and the forward offset d back to p.
    let (mut mk, mut d) = (p, 0usize);
    while !inside(mk) {
        mk = lf[mk];
        d += 1;
        if d > n {
            return None;
        }
    }
    let mut run_end = vec![n; n];
    for x in (0..n).rev() {
        run_end[x] = if x + 1 < n && l[x + 1] == l[x] {
            run_end[x + 1]
        } else {
            x + 1
        };
    }
    // Level 1: bundle induction on I (as cut_census.cpp::induce).
    let mut first = [usize::MAX; 256];
    let mut stop = [0usize; 256];
    for i in lo..hi {
        let c = usize::from(l[i]);
        if first[c] == usize::MAX {
            first[c] = lf[i];
        }
        stop[c] = lf[i] + 1;
    }
    let mut groups: Vec<Group> = Vec::new();
    let mut pool: Vec<u8> = Vec::new();
    let mut group_begin = [0usize; 257];
    for c in 0..256 {
        group_begin[c] = groups.len();
        if first[c] == usize::MAX {
            continue;
        }
        let mut x0 = first[c];
        while x0 < stop[c] {
            let mut x = x0;
            let mut width;
            let start = pool.len();
            let literal;
            if inside(x0) {
                width = stop[c].min(hi) - x0;
                literal = Some(c as u8);
            } else {
                width = if x0 < lo { stop[c].min(lo) } else { stop[c] } - x0;
                while !inside(x) {
                    let e = if x < lo {
                        run_end[x].min(lo)
                    } else {
                        run_end[x]
                    };
                    width = width.min(e - x);
                    pool.push(l[x]);
                    x = lf[x];
                }
                width = width.min(hi - x);
                literal = None;
            }
            // Backward bytes after c are in pool[start..]; forward = reversed, then c.
            pool[start..].reverse();
            pool.push(c as u8);
            groups.push(Group {
                first: x0,
                width,
                exit: if literal.is_some() { x0 } else { x },
                spell: (start, pool.len() - start),
                literal,
            });
            x0 += width;
        }
    }
    group_begin[256] = groups.len();
    let k = hi - lo;
    let mut tok = vec![0u32; k];
    let mut lfd = vec![0usize; k];
    let mut cursor = group_begin;
    for i in lo..hi {
        let c = usize::from(l[i]);
        let t = lf[i];
        while t >= groups[cursor[c]].first + groups[cursor[c]].width {
            cursor[c] += 1;
        }
        let g = &groups[cursor[c]];
        tok[i - lo] = cursor[c] as u32;
        lfd[i - lo] = g.exit + (t - g.first) - lo;
    }
    let mkd = mk - lo;
    // Level 2: Open's construction on D (kept = D-runs of width <= 16, plus the mark).
    let mut kept = vec![false; k];
    let mut x = 0;
    while x < k {
        let mut e = x + 1;
        while e < k && tok[e] == tok[x] {
            e += 1;
        }
        for j in x..e {
            kept[j] = e - x <= 16 || j == mkd;
        }
        x = e;
    }
    let mut rank = vec![u32::MAX; k];
    let mut m = 0u32;
    for j in 0..k {
        if kept[j] {
            rank[j] = m;
            m += 1;
        }
    }
    let (mut kept_end, mut strip_end) = (vec![k; k], vec![k; k]);
    for x in (0..k).rev() {
        kept_end[x] = if x + 1 < k && kept[x] && kept[x + 1] {
            kept_end[x + 1]
        } else {
            x + 1
        };
        strip_end[x] = if x + 1 < k && !kept[x] && !kept[x + 1] && tok[x] == tok[x + 1] {
            strip_end[x + 1]
        } else {
            x + 1
        };
    }
    let spell = |t: u32| {
        let (o, len) = groups[t as usize].spell;
        &pool[o..o + len]
    };
    // Dictionary: 256 literal slots, then token and bundle words.
    let mut inline16: Vec<[u8; INLINE]> = (0..=255u8)
        .map(|c| {
            let mut v = [0; INLINE];
            v[0] = c;
            v
        })
        .collect();
    let mut lens = vec![1u8; 256];
    let mut spelling: Vec<u8> = Vec::new();
    let mut words: Vec<Vec<u8>> = Vec::new(); // code - 256 -> word (for the mark split)
    let add_word = |w: Vec<u8>,
                    inline16: &mut Vec<[u8; INLINE]>,
                    lens: &mut Vec<u8>,
                    spelling: &mut Vec<u8>,
                    words: &mut Vec<Vec<u8>>|
     -> u32 {
        let mut v = [0u8; INLINE];
        if w.len() <= INLINE {
            v[..w.len()].copy_from_slice(&w);
            lens.push(w.len() as u8);
        } else {
            let s = spelling.len() as u32;
            spelling.extend_from_slice(&w);
            v[..4].copy_from_slice(&s.to_le_bytes());
            v[4..8].copy_from_slice(&(spelling.len() as u32).to_le_bytes());
            lens.push(LONG);
        }
        inline16.push(v);
        words.push(w);
        (inline16.len() - 1) as u32
    };
    let mut token_code = vec![u32::MAX; groups.len()];
    // Per token: kept D-rows in row order give increasing LF_D targets.
    let mut by_token: Vec<Vec<(usize, usize)>> = vec![Vec::new(); groups.len()];
    for i in 0..k {
        if kept[i] {
            by_token[tok[i] as usize].push((lfd[i], i));
        }
    }
    let mut next_code: Vec<(u32, u32)> = vec![(u32::MAX, 0); m as usize]; // rank -> (next rank, code)
    for (t, list) in by_token.iter().enumerate() {
        let mut j = 0;
        while j < list.len() {
            let mut e = j + 1;
            while e < list.len() && list[e].0 == list[e - 1].0 + 1 {
                e += 1;
            }
            let mut a = j;
            while a < e {
                let (x0, mut width) = (list[a].0, e - a);
                let mut y = x0;
                let mut path: Vec<u32> = Vec::new();
                while !kept[y] {
                    width = width.min(strip_end[y] - y);
                    path.push(tok[y]);
                    y = lfd[y];
                }
                width = width.min(kept_end[y] - y);
                let code = if path.is_empty() {
                    match groups[t].literal {
                        Some(c) => u32::from(c),
                        None => {
                            if token_code[t] == u32::MAX {
                                token_code[t] = add_word(
                                    spell(t as u32).to_vec(),
                                    &mut inline16,
                                    &mut lens,
                                    &mut spelling,
                                    &mut words,
                                );
                            }
                            token_code[t]
                        }
                    }
                } else {
                    let mut w = Vec::new();
                    for &s in path.iter().rev() {
                        w.extend_from_slice(spell(s));
                    }
                    w.extend_from_slice(spell(t as u32));
                    add_word(w, &mut inline16, &mut lens, &mut spelling, &mut words)
                };
                for lane in 0..width {
                    let src = list[a + lane].1;
                    let z = y + lane;
                    debug_assert!(kept[z]);
                    next_code[rank[z] as usize] = (rank[src], code);
                }
                a += width;
            }
            j = e;
        }
    }
    if next_code.iter().any(|&(nx, _)| nx == u32::MAX) {
        return None;
    }
    // Mark: the walk must begin exactly at p, d forward bytes after the D-mark.
    let word_of = |code: u32, words: &Vec<Vec<u8>>| -> Vec<u8> {
        if code < 256 {
            vec![code as u8]
        } else {
            words[(code - 256) as usize].clone()
        }
    };
    let mut mark = rank[mkd];
    if d > 0 {
        let (mut at, mut j) = (0usize, mark);
        loop {
            let (nx, code) = next_code[j as usize];
            let w = word_of(code, &words);
            if at + w.len() > d {
                let o = d - at;
                if o == 0 {
                    mark = j;
                } else {
                    let v = m;
                    let c1 = add_word(
                        w[..o].to_vec(),
                        &mut inline16,
                        &mut lens,
                        &mut spelling,
                        &mut words,
                    );
                    let c2 = add_word(
                        w[o..].to_vec(),
                        &mut inline16,
                        &mut lens,
                        &mut spelling,
                        &mut words,
                    );
                    next_code[j as usize] = (v, c1);
                    next_code.push((nx, c2));
                    m += 1;
                    mark = v;
                }
                break;
            }
            at += w.len();
            j = nx;
            if at > n {
                return None;
            }
        }
    }
    let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
    if m < 256 || inline16.len() - 1 > (((u32::MAX >> 1) >> bits) as usize) {
        return None;
    }
    let edges = next_code
        .iter()
        .map(|&(nx, code)| nx | (code << bits))
        .collect();
    Some(construction::Substitute {
        m,
        mark,
        bits,
        edges,
        spelling,
        inline16,
        lens,
    })
}

fn decode(data: &'static [u8], threads: usize, sink: &mut impl Write) -> io::Result<u64> {
    let mut reader = BzReader::parallel(data, threads);
    let mut bytes = 0;
    let mut buf = vec![0; 256 * 1024];
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(k) => {
                sink.write_all(&buf[..k])?;
                bytes += k as u64;
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(bytes)
}

fn hashed(data: &'static [u8], threads: usize) -> io::Result<String> {
    let mut child = Command::new("sha256sum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let r = decode(data, threads, &mut child.stdin.take().unwrap());
    let out = child.wait_with_output()?;
    r?;
    Ok(String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_string())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    if a.len() != 6 {
        eprintln!("usage: interval-cut-emitter-consumer ARM(open|residual) CORPUS THREADS REPS EXPECTED_SHA256");
        std::process::exit(2);
    }
    let (arm, threads, reps, expected) = (
        a[1].as_str(),
        a[3].parse()?,
        a[4].parse::<usize>()?,
        a[5].clone(),
    );
    let data: &'static [u8] = std::fs::read(&a[2])?.leak();
    match arm {
        "open" => construction::set_substitute(None),
        "residual" => construction::set_substitute(Some(residual)),
        _ => return Err("arm must be open or residual".into()),
    }
    construction::clear_store();
    construction::set_mode(Mode::Record);
    let _ = construction::take_substituted();
    assert_eq!(
        hashed(data, threads)?,
        expected,
        "record output differs from reference"
    );
    let substituted = construction::take_substituted();
    let rec = construction::take_phase_stats();
    construction::set_substitute(None);
    construction::set_mode(Mode::Replay);
    assert_eq!(
        hashed(data, threads)?,
        expected,
        "replayed output differs from reference"
    );
    let check = construction::take_phase_stats();
    for rep in 0..reps {
        construction::reset_phase_stats();
        let t = Instant::now();
        decode(data, threads, &mut io::sink())?;
        let wall = t.elapsed().as_nanos();
        let s = construction::take_phase_stats();
        println!(
            "{{\"arm\":\"{arm}\",\"rep\":{rep},\"threads\":{threads},\"wall_ns\":{wall},\"replay_walk_ns\":{},\"replay_edge_copy_ns\":{},\"replay_edge_copy_bytes\":{},\"replay_lanes\":{},\"replay_fallback\":{},\"substituted\":{substituted},\"record_admitted\":{},\"record_construct_admitted_ns\":{},\"record_walk_ns\":{},\"check_replay_lanes\":{},\"check_replay_fallback\":{}}}",
            s.replay_walk_ns, s.replay_edge_copy_ns, s.replay_edge_copy_bytes, s.replay_lanes, s.replay_fallback,
            rec.construct_admitted, rec.construct_admitted_ns, rec.walk_ns, check.replay_lanes, check.replay_fallback
        );
    }
    Ok(())
}
