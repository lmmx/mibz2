//! Integer event census. This file is compiled both as a small-input checker
//! and as a module of the trace collector. It never changes the decoder.
use std::collections::BTreeSet;

pub const SCHEMA: [&str; 14] = [
    "selector_runs seams transitions",
    "signature same1 same10",
    "fast multiple near_pairs",
    "symbols literals words64 sign_words certified_words certified_moves packets unit_packets",
    "thin m inserted epochs bisected units streaks exceptions",
    "buckets carry8 carry16",
    "top bottom steps strict_a strict_b tag_a tag_b contacts contact_rows puts tail_hits tail_bytes adjacent adjacent_bytes ext",
    "bands rows clips small medium large stores rounded_stores pad_rows clips8 cuts4096 half_cuts translations",
    "low cross misses coloured",
    "pages codes raw ascii_pairs taggable tagged_long longs long_bytes long64 old_moves new_moves slack",
    "long_bands dictionary_bytes tickets interior64",
    "tiles commit seam_dirty clean adjacent_clean prefix_hits reuse",
    "pb6 conflicts valid_old valid_new valid_slack",
    "legacy_inner",
];

fn bitmap(word: &[usize]) -> usize {
    let (mut lit, mut one) = (0u64, 0u64);
    for (i, &v) in word.iter().enumerate() {
        lit |= u64::from(v > 1) << i;
        one |= u64::from(v == 1) << i;
    }
    if lit.count_ones() < 2 {
        return 0;
    }
    let end = 63 - lit.leading_zeros();
    let before_last = (1u64 << end) - 1;
    let run = !lit & before_last;
    let four = run & (run >> 1) & (run >> 2) & (run >> 3);
    let any_b = one | (one >> 1) | (one >> 2) | (one >> 3);
    if (lit << 1) & four & (any_b | (run >> 4)) == 0 {
        lit.count_ones() as usize - 1
    } else {
        0
    }
}

fn symbols(eob: usize, v: &[usize]) -> Vec<usize> {
    let mut out = vec![
        v.len(),
        v.iter().filter(|&&s| s > 1).count(),
        v.len() / 64,
        if eob <= 130 { v.len() / 64 } else { 0 },
        0,
        0,
        0,
        0,
    ];
    for (j, word) in v.chunks(64).enumerate() {
        if word.len() == 64 {
            let n = bitmap(word);
            out[4] += usize::from(n > 0);
            out[5] += n;
        }
        let mut k = 0;
        while k + 4 <= word.len() {
            if word[k..k + 4] == [2; 4] {
                out[6] += 1;
                k += 4;
                out[7] += usize::from(v.get(64 * j + k).is_none_or(|&s| s > 1));
            } else {
                k += 1
            }
        }
    }
    out
}

fn splices(v: &[usize]) -> Vec<usize> {
    let (initial, trace) = v[1..].split_at(v[0]);
    let mut flags = initial.to_vec();
    let mut s = vec![0; 15];
    s[0] = flags.iter().filter(|&&f| f & 1 != 0).count();
    s[1] = flags.iter().filter(|&&f| f & 2 != 0).count();
    for &[x, y, u, v, l, r, stop] in trace.as_chunks::<7>().0 {
        s[2] += 1;
        if x == y {
            continue;
        }
        let z = (flags[x] & 2) | (flags[y] & 1);
        match u.cmp(&v) {
            std::cmp::Ordering::Greater => {
                s[4] += 1;
                s[6] += z >> 1;
                flags[y] = z;
            }
            std::cmp::Ordering::Less => {
                s[3] += 1;
                s[5] += z & 1;
                flags[x] = z;
            }
            std::cmp::Ordering::Equal => {
                flags[x] = z;
            }
        }
        if z == 3 {
            s[7] += 1;
            s[8] += u.min(v)
        }
        if l == 0 || r == 0 {
            continue;
        }
        s[9] += 1;
        let (a, b) = (l >> 19, r >> 19);
        let (p, q) = (l & 0x7ffff, r & 0x7ffff);
        if a + b >= 8191 {
            s[14] += 1;
            continue;
        }
        if p + a == stop {
            s[10] += 1;
            s[11] += a
        }
        if p + a == q {
            s[12] += 1;
            s[13] += a + b
        }
    }
    s
}

fn band(v: &[usize]) -> Vec<usize> {
    let (d, mid, v) = (v[0], v[1], &v[2..]);
    let mut s = vec![0; 13];
    s[0] = 1;
    s[1] = v.len();
    let mut start = d;
    for clip in v.chunk_by(|a, b| a >> 17 == b >> 17) {
        let n = clip.len();
        s[2] += 1;
        let (group, stores) = match n {
            1..=3 => (3, n),
            4..=7 => (4, 2),
            _ => (5, n.div_ceil(8)),
        };
        s[group] += 1;
        s[6] += stores;
        s[7] += n.div_ceil(8);
        s[8] += n.next_multiple_of(8) - n;
        s[10] += ((start & 4095) + n - 1) >> 12;
        s[11] += usize::from(start < mid && start + n > mid);
        start += n;
    }
    s[9] = v.chunk_by(|a, b| a >> 9 == b >> 9).count();
    let mut j = 0;
    while j + 1 < v.len() {
        if v[j] & 1 == 0 && v[j] >> 1 == d + j + 1 && v[j + 1] >> 1 == d + j + 2 {
            s[12] += 1;
            j += 2;
        } else {
            j += 1
        }
    }
    s
}

fn cache(v: &[usize], colour: bool) -> usize {
    let mut sets = vec![[usize::MAX; 4]; 1024];
    let mut total = 0;
    let end = v.len() & !65535;
    for &r in v {
        let p = if colour && r < end {
            r ^ ((r & 0xc000) >> 2)
        } else {
            r
        };
        let q = p >> 4;
        let set = &mut sets[q & 1023];
        let last = set.iter().position(|&x| x == q).unwrap_or_else(|| {
            total += 1;
            3
        });
        set[..=last].rotate_right(1);
        set[0] = q;
    }
    total
}
fn quartet(v: &[usize]) -> Option<usize> {
    v.windows(4)
        .position(|w| w[0] == w[1] && w[1] == w[2] && w[2] == w[3])
}

pub fn counts(tag: usize, v: &[usize]) -> Vec<usize> {
    let s = match tag {
        0 => vec![
            v.len(),
            v.len().saturating_sub(1),
            v.windows(2).collect::<BTreeSet<_>>().len(),
        ],
        1 => {
            let (a, rest) = v[1..].split_at(v[0]);
            let (b, c) = rest[1..].split_at(rest[0]);
            vec![a.len(), usize::from(a == b), usize::from(a == c)]
        }
        2 => {
            let mut s = vec![v.len() - 1, 0, 0];
            for &e in &v[1..] {
                if e >> 16 >= 2 {
                    s[1] += 1;
                    s[2] += usize::from(
                        v[0] <= 240 && matches!((e >> 8) & 255, 2..=9) && matches!(e & 255, 2..=9),
                    );
                }
            }
            s
        }
        3 => symbols(v[0], &v[1..]),
        4 => {
            let mut s = vec![v.len() - 1, 0, usize::from(v[0] != 0), 0, 0, 0, 0, 0];
            let mut streak = 0;
            for &r in &v[1..] {
                let w = r & 255;
                s[4] += usize::from((s[1] & 65535) + w > 65536);
                s[1] += w;
                if w == 1 {
                    s[5] += 1;
                    s[6] += usize::from(streak == 0);
                    streak += 1;
                } else {
                    s[7] += 1;
                    streak = 0;
                }
            }
            s[3] = s[1] >> 16;
            s
        }
        5 => {
            let mut s = vec![usize::from(!v.is_empty()), 0, 0];
            let mut prev = 0;
            for &r in v {
                s[1] += usize::from((prev ^ r) >= 256);
                s[2] += usize::from((prev ^ r) >= 65536);
                prev = r;
            }
            s
        }
        6 => splices(v),
        7 => band(v),
        8 => {
            let half = v.len() / 2;
            let cross = v
                .iter()
                .zip(v.iter().cycle().skip(1))
                .filter(|&(&a, &b)| a < half && b >= half)
                .count();
            vec![half, cross, cache(v, false), cache(v, true)]
        }
        9 => {
            let stop = (u32::MAX as usize >> v[0]).min(65535);
            let eligible = v[1] <= 8192 && v[1] + 8192 <= stop;
            let data = &v[2..];
            let mut s = vec![0; 12];
            s[0] = 1;
            s[1] = data.len();
            s[3] = data
                .chunks_exact(2)
                .filter(|p| p.iter().all(|x| (65536..65664).contains(x)))
                .count();
            for &x in data {
                let n = x >> 16;
                s[2] += n;
                if n <= 16 {
                    continue;
                }
                s[6] += 1;
                s[7] += n;
                if n <= 64 {
                    s[8] += 1;
                    s[9] += 4
                } else {
                    s[9] += 2 + (n >> 6) * 2
                }
                s[10] += n.div_ceil(32);
                s[11] += n.next_multiple_of(32) - n;
            }
            if eligible {
                s[4] = s[1];
                s[5] = s[6]
            }
            s
        }
        10 => {
            let word = &v[1..];
            let interior = if quartet(word).is_none() {
                v[0] * (word.len().saturating_sub(6) / 64)
            } else {
                0
            };
            vec![1, word.len(), v[0], interior]
        }
        11 => {
            let data = &v[2..];
            let n = data.len() - v[0];
            let seam = quartet(&data[n.saturating_sub(3)..]).is_some();
            let first = quartet(&data[..n]);
            let clean = !seam && first.is_none();
            let reuse = if seam {
                0
            } else {
                first.unwrap_or(0).saturating_sub(64) & !63
            };
            vec![
                1,
                n,
                usize::from(seam),
                usize::from(clean),
                usize::from(clean && v[1] != 0),
                usize::from(reuse > 0),
                reuse,
            ]
        }
        12 => {
            let mut c = vec![0; 5];
            for &[n, room] in v.as_chunks::<2>().0 {
                c[0] += 1;
                let m = n.next_multiple_of(32);
                if m > n + room {
                    c[1] += 1;
                    continue;
                }
                c[2] += if n < 65 { 4 } else { 2 + (n >> 6) * 2 };
                c[3] += m >> 5;
                c[4] += m - n;
            }
            c
        }
        13 => {
            let mut remaining = v.iter().sum::<usize>();
            let mut missed = 0;
            for p in v.chunks(256) {
                if p.len() * 16 <= remaining {
                    let mut room = remaining;
                    for (i, &len) in p.iter().enumerate() {
                        room -= len;
                        if len > 16 && room < (p.len() - i - 1) * 16 {
                            missed += p[i + 1..].iter().filter(|&&n| n > 16).count();
                            break;
                        }
                    }
                }
                remaining -= p.iter().sum::<usize>();
            }
            vec![missed]
        }
        _ => unreachable!(),
    };
    assert_eq!(s.len(), SCHEMA[tag].split_whitespace().count());
    s
}
