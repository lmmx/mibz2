//! Isolated unit prices. No graph, queue, output or decoded byte is produced.
#![forbid(unsafe_code)]
mod fixture;
use fixture::Input;
use std::hint::black_box as keep;
use std::time::Instant;

struct Scratch {
    rec: Vec<u16>,
    out: Vec<u32>,
    t: Vec<[u32; 4]>,
    labels: Vec<usize>,
    nodes: Vec<[usize; 2]>,
    payload: Vec<u32>,
}

fn permutation(n: usize) -> Vec<usize> {
    let mut p = (0..n).collect::<Vec<_>>();
    let mut seed = 777;
    for i in 1..n {
        seed = (seed * 48271u64) % 2147483647;
        p.swap(i, seed as usize % (i + 1));
    }
    p
}

fn nodes(n: usize) -> Vec<[usize; 2]> {
    let p = permutation(n);
    let mut a = vec![[0; 2]; n];
    for (&i, &j) in p.iter().zip(p.iter().cycle().skip(1)) {
        a[i][1] = j;
        a[j][0] = i;
    }
    a
}

fn scratch(x: &Input) -> Scratch {
    let n = x.thin.len();
    let nc = x.clips.len();
    Scratch {
        rec: vec![0; n],
        out: vec![0; n.max(2 * x.pairs.len()) + 2],
        t: vec![[0; 4]; nc * 3 + 4],
        labels: permutation(nc),
        nodes: nodes(8192),
        payload: (0..8192u32).map(|i| i.wrapping_mul(1234567)).collect(),
    }
}

#[inline(never)]
fn hop<const DUAL: bool>(p: &[[usize; 2]], n: usize) -> usize {
    let mut l = 0;
    let mut r = p[0][0];
    for _ in 0..n {
        l = p[l][1];
        if DUAL {
            r = p[r][0];
        }
    }
    keep((l, r)).0
}

#[inline(never)]
fn capture<const WIDE: bool>(x: &Input, s: &mut Scratch) -> u64 {
    let mut hist = [0u32; 256];
    let v = &x.thin;
    let out = &mut s.out[..v.len()];
    let short = &mut s.rec[..v.len()];
    for (j, &r) in v.iter().enumerate() {
        let a = (r >> 8) as usize;
        let w = u32::from(r & 255);
        let prev = hist[a];
        if WIDE {
            out[j] = (prev << 12) | ((w - 1) << 8) | (a as u32);
        } else {
            short[j] = r;
        }
        hist[a] = prev + w;
    }
    if WIDE {
        keep(out);
    } else {
        keep(short);
    }
    keep(hist)[0] as u64
}

#[inline(never)]
fn address<const INDEXED: bool>(x: &Input) -> u64 {
    let mut base = std::array::from_fn::<u32, 256, _>(|i| i as u32 * 2048);
    let mut sum = 0u64;
    let mut m = 0u32;
    if INDEXED {
        for &r in &x.filled {
            let p = base[(r & 255) as usize] + (r >> 12);
            sum += u64::from(p ^ m);
            m += 1 + ((r >> 8) & 15);
        }
    } else {
        for &r in &x.thin {
            let c = (r >> 8) as usize;
            let p = base[c];
            let w = u32::from(r & 255);
            sum += u64::from(p ^ m);
            base[c] = p + w;
            m += w;
        }
    }
    sum + u64::from(m)
}

// Charge only the compacted positions. No byte tape, escape consumption or histogram.
#[inline(never)]
fn compact(src: &[u16], out: &mut [u32]) -> usize {
    let mut k = 0;
    for (i, &v) in src.iter().enumerate() {
        let w = v & 255;
        out[k] = (i as u32) << 8 | (w as u32);
        k += usize::from(w != 1);
    }
    keep(out);
    k
}
#[inline(never)]
fn classify(src: &[(u64, u64)]) -> usize {
    let mut live = 0;
    for &(a, b) in src {
        let digits = !a;
        let batch = digits & (digits >> 1);
        let four = batch & (batch >> 2);
        let ones = b | (b >> 1);
        let thick = (a << 1) & four & (ones | (ones >> 2) | (digits >> 4));
        // Exclude a possible last literal even if its trailing run looks thick.
        let last = 1u64.wrapping_shl(63u32.wrapping_sub(a.leading_zeros()));
        live += usize::from((thick & last.wrapping_sub(1)) == 0);
    }
    live
}
#[inline(never)]
fn ticket<const MODE: usize>(x: &Input, s: &mut Scratch) -> usize {
    let n = x.clips.len();
    let mut tail = [0, n, 2 * n];
    let mut head = 0;
    for (j, (&w, &label)) in x.clips.iter().zip(&s.labels).enumerate() {
        let pos = match MODE {
            0 => j,
            1 => {
                let k = usize::from(w >= 4) + usize::from(w >= 8);
                let q = tail[k];
                tail[k] += 1;
                q
            }
            _ => label,
        };
        s.t[pos] = [j as u32, head, w, (j as u32) ^ w];
        head += w;
    }
    keep(&s.t);
    head as usize
}

#[inline(never)]
fn typed<const BIT: bool>(codes: &[u16], widths: &[u8], payload: &[u32]) -> u64 {
    let mut sum = 0u64;
    for &c in codes {
        let i = usize::from(c);
        if BIT {
            if i & 8192 != 0 {
                sum += u64::from(keep(payload[i & 8191]));
            } else {
                sum += u64::from(widths[i]);
            }
        } else {
            let len = widths[i];
            if len == 255 {
                sum += u64::from(keep(payload[i]));
            } else {
                sum += u64::from(len);
            }
        }
    }
    sum
}

#[inline(never)]
fn packet<const FLAT: bool>(src: &[u32], dst: &mut [u16]) -> usize {
    let mut end = 0;
    for &p in src {
        let a = p as u16;
        let b = (p >> 16) as u16;
        let one = !FLAT && p & 0xff80ff80 == 0;
        let q = if one { 32768 | (a << 7) | b } else { a };
        dst[end] = q;
        dst[end + 1] = b;
        end += 2 - usize::from(one);
    }
    keep(dst);
    end
}

#[inline(never)]
fn width_sum(v: &[u16], t: &[u32]) -> u64 {
    let mut sum = 0u64;
    for &i in v {
        sum += u64::from(t[usize::from(i)]);
    }
    sum
}

fn unit(op: &str, x: &Input, s: &mut Scratch) -> (usize, u64) {
    match op {
        "hop2" => (65536, hop::<false>(&s.nodes, 65536) as u64),
        "walk2" => (65536, hop::<true>(&s.nodes, 32768) as u64),
        "narrow" => (x.thin.len(), capture::<false>(x, s)),
        "wide" => (x.thin.len(), capture::<true>(x, s)),
        "cursor" => (x.thin.len(), address::<false>(x)),
        "indexed" => (x.thin.len(), address::<true>(x)),
        "compact" => (x.thin.len(), compact(&x.thin, &mut s.out) as u64),
        "classify" => (x.words.len(), classify(&x.words) as u64),
        "ticket" => (x.clips.len(), ticket::<0>(x, s) as u64),
        "bin" => (x.clips.len(), ticket::<1>(x, s) as u64),
        "scatter" => (x.clips.len(), ticket::<2>(x, s) as u64),
        "lookup" => (
            x.codes.len(),
            typed::<false>(&x.codes, &x.widths, &s.payload),
        ),
        "flag" => (
            x.codes.len(),
            typed::<true>(&x.marked, &x.widths, &s.payload),
        ),
        "flat" => (x.pairs.len(), packet::<true>(&x.pairs, &mut s.rec) as u64),
        "packet" => (x.pairs.len(), packet::<false>(&x.pairs, &mut s.rec) as u64),
        "width_sum" => (x.codes.len(), width_sum(&x.codes, &s.payload)),
        _ => unreachable!(),
    }
}

fn main() {
    let inputs = fixture::read();
    let order = [
        "hop1",
        "hop2",
        "walk2",
        "narrow",
        "wide",
        "cursor",
        "indexed",
        "compact",
        "classify",
        "ticket",
        "bin",
        "scatter",
        "lookup",
        "flag",
        "flat",
        "packet",
        "width_sum",
    ];
    let mut buffers = inputs.iter().map(scratch).collect::<Vec<_>>();
    let small = nodes(2048);
    for (x, s) in inputs.iter().zip(&mut buffers) {
        s.rec.resize(s.rec.len().max(2 * x.pairs.len() + 2), 0);
        assert_eq!(capture::<false>(x, s), capture::<true>(x, s));
        assert_eq!(&s.out[..x.thin.len()], x.filled.as_slice());
        assert_eq!(address::<false>(x), address::<true>(x));
        assert_eq!(
            typed::<false>(&x.codes, &x.widths, &s.payload),
            typed::<true>(&x.marked, &x.widths, &s.payload)
        );
    }
    println!("round\tunit\tcount\tns");
    for round in 0..=11 {
        let mut sums = vec![(0usize, 0u128); order.len()];
        for (j, (x, s)) in inputs.iter().zip(&mut buffers).enumerate() {
            for pos in 0..order.len() {
                let k = (j
                    + round
                    + if round % 2 == 0 {
                        pos
                    } else {
                        order.len() - pos
                    })
                    % order.len();
                let op = order[k];
                let repeat = if matches!(op, "bin" | "ticket" | "scatter" | "classify") {
                    16
                } else {
                    2
                };
                let mut cnt = 0;
                let timer = Instant::now();
                for _ in 0..repeat {
                    let (n, v) = if op == "hop1" {
                        (65536, hop::<false>(keep(&small), 65536) as u64)
                    } else {
                        unit(op, keep(x), keep(&mut *s))
                    };
                    keep(v);
                    cnt += n;
                }
                let ns = timer.elapsed().as_nanos();
                sums[k].0 += cnt;
                sums[k].1 += ns;
            }
        }
        if round == 0 {
            continue;
        }
        for (op, (count, ns)) in order.iter().zip(sums) {
            println!("{round}\t{op}\t{count}\t{ns}");
        }
    }
}
