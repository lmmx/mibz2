//! usage: made CASES [SEED]
//! The kernel against the shipped front on blocks made here, for what files hold rarely. Every alphabet of 1 to 256 bytes comes up in 288
//! cases, the sizes where the kernel changes more often. Ranks crowd at the places where the kernel's arithmetic turns and at the last positions;
//! runs go up to 21 run symbols and past them; blocks open with a long run, end inside a window, a batch or a run, and pass their bound.
//! Before them a few fixed blocks: symbol 256's places out of order, one long run about the ends of windows and batches.
use cfe_windows::{Pair, Rnd};
use mibz2::cfe::block;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let cases: usize = a[0].parse().unwrap();
    let mut r = Rnd(a.get(1).map_or(0x9e37_79b9_7f4a_7c15, |x| x.parse::<u64>().unwrap().wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1));
    let mut p = Pair::default();
    let (mut classes, mut long, mut many, mut deepest, mut none, mut symbols) = ([0u64; 2], 0u64, 0u64, 0u64, 0u64, 0u64);
    // Symbol 256's places in their order, and two of them changed over: no Huffman stage writes that, and the shipped front does not take it.
    // Neighbours, far apart, in two chunks of symbols
    for (i, k) in [(0, 1), (3, 40), (30, 33), (1000, 1001), (0, 2047), (2047, 2048), (100, 3000)] {
        let v: Vec<u8> = (0..4096).map(|q| if q == i || q == k { 255 } else { 2 + (q % 250) as u8 }).collect();
        let seq = std::array::from_fn(|x| x as u8);
        assert!(p.compare(&block(v.clone(), vec![i, k], seq, 257, 900_000), &|| format!("case of symbol 256 at {i} and {k}")));
        p.compare(&block(v, vec![k, i], seq, 257, 900_000), &|| format!("case of symbol 256 at {i} and {k}, changed over"));
    }
    // One run over 127 rows, or two, at the literals about the ends of windows and batches; without other runs, so that chunks of symbols end where
    // batches do, and with some, so that a batch hands what it has too much to the next
    for lits in [1, 64, 2048, 2049, 4096, 4097, 5000] {
        for at in [0, 63, 64, 1791, 1792, 2046, 2047, 2048, 2049, 4095, 4096] {
            for (next, short) in [(false, 5000), (true, 5000), (false, 10), (true, 10)] {
                let mut v = Vec::new();
                for i in 0..lits {
                    v.push(2 + (i * 7 % 199) as u8);
                    if i == at || next && i == at + 1 {
                        v.extend([1, 0, 0, 1, 0, 0, 1]);
                    } else if i % short == 3 {
                        v.push(1);
                    }
                }
                let seq = std::array::from_fn(|x| x as u8);
                assert!(p.compare(&block(v, Vec::new(), seq, 201, 900_000), &|| format!("case of a long run at {at} of {lits}")));
            }
        }
    }
    for case in 0..cases {
        let bytes = if case % 9 == 8 { [256, 193, 256, 192, 255, 241][case / 9 % 6] } else { (case - case / 9) % 256 + 1 };
        let mut seq: [u8; 256] = std::array::from_fn(|x| x as u8);
        for i in 0..255 {
            seq.swap(i, i + r.n(256 - i));
        }
        if r.n(4) == 0 {
            // as the decoder leaves it: nothing past the bytes in use
            seq[bytes..].fill(0);
        }
        let near = |r: &mut Rnd, k: usize| (k + r.n(3)).saturating_sub(1);
        let mode = r.n(10);
        let deep = 1 + r.n(bytes);
        // one rank throughout: a window then names each place after the most moves there can be
        let still = [1, 2, 61, 62, 63, 64, 65, 127, 128, 254, 255][r.n(11)];
        // literals: few, about whole windows, about whole batches, many
        let want = match r.n(8) {
            0 => r.n(4),
            1 => r.n(130),
            2 => near(&mut r, 64 * (1 + case / 256 % 40)),
            3 => near(&mut r, 2048),
            4 => { let k = 2048 * (1 + r.n(4)); near(&mut r, k) }
            5 => r.n(3000),
            _ => r.n(20_000),
        };
        let digits = [0, 5, 20, 40, 60, 90][r.n(6)];
        let far = [0, 0, 1, 30][r.n(4)];
        let (mut v, mut w) = (Vec::new(), Vec::new());
        let run = |r: &mut Rnd, v: &mut Vec<u8>, k: usize| (0..k).for_each(|_| v.push(r.n(2) as u8));
        let open = [0, 0, 1, r.n(8), r.n(22), 19, 20, 21, 22][r.n(9)];
        run(&mut r, &mut v, open);
        let mut lits = 0;
        while bytes > 1 && lits < want {
            let last = bytes - 1;
            let edge = [1, 2, 31, 32, 33, 62, 63, 64, 65, 127, 128, 129, 190, 191, 192, 193, last, last, last - 1, last.saturating_sub(63), last.saturating_sub(64)];
            let rank = match mode {
                0..=2 => edge[r.n(edge.len())],
                3 => 1 + r.n(last),
                4 => last - r.n(3).min(last - 1),
                5 => 1 + r.n(3),
                8 => still,
                9 => if r.n(100) == 0 { 1 + r.n(last) } else { still },
                _ => if r.n(4) == 0 { 1 + r.n(last) } else { r.n(deep) },
            };
            let rank = rank.clamp(1, last);
            if rank == 255 {
                w.push(v.len() as u32);
            }
            v.push((rank + 1).min(255) as u8);
            deepest += u64::from(rank == last);
            lits += 1;
            let k = if r.n(1000) < far { let k = if r.n(20) == 0 { 17 } else { 8 }; 6 + r.n(k) } else if r.n(100) < digits { let k = r.n(7); r.n(k + 1) } else { 0 };
            long += u64::from(k > 6);
            run(&mut r, &mut v, k);
        }
        symbols += v.len() as u64;
        none += u64::from(lits == 0);
        many += u64::from(lits > 2048);
        classes[usize::from(bytes > 192)] += 1;
        // its rows, for a bound at them, one under and well past
        let (mut n, mut k) = (0u64, 0);
        for &s in &v {
            if s < 2 {
                n += (1 + u64::from(s)) << k;
                k += 1;
            } else {
                n += 1;
                k = 0;
            }
        }
        let max_len = match r.n(6) {
            0 => n as usize,
            1 => (n as usize).saturating_sub(1),
            2 => r.n(n as usize + 2),
            3 => 4_000_000,
            _ => 900_000,
        };
        let eob = bytes as u16 + 1;
        let left = p.left;
        p.compare(&block(v.clone(), w.clone(), seq, eob, max_len), &|| format!("case {case}: {bytes} bytes, {lits} literals"));
        // (the kernel's own bound is 4 Mi rows; the format's is 900,000)
        assert!(p.left == left || max_len > 4 << 20, "case {case}: a sound block was left: {bytes} bytes, {lits} literals, {n} rows, bound {max_len}, opens with {open}, eob {eob}, {} symbols", v.len());
        // and with one thing wrong
        if v.is_empty() {
            continue;
        }
        let at = r.n(v.len());
        match r.n(5) {
            0 => v[at] = r.n(256) as u8,
            1 => { let l = 1 + r.n(30); let e = (at + l).min(v.len()); (at..e).for_each(|q| v[q] = r.n(2) as u8) }
            2 => w.push(at as u32),
            3 => { w.pop(); }
            _ => v.truncate(at),
        }
        p.compare(&block(v, w, seq, if r.n(9) == 0 { r.n(300) as u16 } else { eob }, max_len), &|| format!("case {case} damaged"));
    }
    println!("{cases} blocks and a damaged copy of each: {} compared the same, {} refused by the shipped front and left, {} left alone ({} of them inside the alphabet)", p.same, p.refused, p.left, p.left_inside);
    println!("  {} alphabets of up to 192 bytes, {} larger; {symbols} symbols, {long} runs over 127 rows, {deepest} literals at the last place, {many} blocks over a batch, {none} without a literal", classes[0], classes[1]);
}
