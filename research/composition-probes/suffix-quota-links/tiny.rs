//! Arbitrary small permutations. Assignment order within a layer
//! must be immaterial, even with no anchor on some components.
#![forbid(unsafe_code)]
#[allow(dead_code)]
mod book;
mod grammar;

use book::Book;
use grammar::{charge, direct, Class, Types, N};
const OPAQUE: usize = 256;
const R: u32 = 8;
const EMPTY: u32 = u32::MAX;

fn classes() -> Types {
    // a > (b and e) > (c and f) > d, with f and e published.
    // API 0 means inactive. Include an opaque nonliteral.
    let mut t = [Class::default(); N];
    for (i, b) in b"4321cb".iter().copied().enumerate() {
        t[i] = Class::parse(b);
    }
    t
}
fn cls(b: &Book, c: usize) -> Class {
    b.t.get(c).copied().unwrap_or_default()
}

fn check(b: &Book, next: &[usize], letter: &[usize], pin: usize) -> (usize, bool, bool) {
    let n = next.len();
    let at = |i: usize| cls(b, letter[i]);
    let protected = |i: usize| pin >> i & 1 != 0;
    let mut stream = vec![];
    let mut seen = vec![false; n];
    let mut cycles = 0;
    while let Some(i) = (0..n).filter(|&i| !seen[i]).max_by_key(|&i| at(i).level) {
        cycles += 1;
        stream.push(257);
        let mut j = i;
        loop {
            assert!(!std::mem::replace(&mut seen[j], true));
            if protected(j) {
                stream.push(257)
            }
            stream.push(letter[j] as u16);
            j = next[j];
            if j == i {
                break;
            }
        }
    }
    let cost = charge(&b.t, &stream);
    assert_eq!((cost.cut, cost.q), direct(&b.t, &stream));
    assert_eq!(cost.m, n);
    let mut saved = vec![EMPTY; n];
    let mut mem = vec![EMPTY; n];
    let mut hidden = vec![false; n];
    let mut cuts = 0;
    for tier in [1u8, 2, 3, 4, 0] {
        for i in 0..n {
            if at(i).level != tier {
                continue;
            }
            let j = next[i];
            let c = letter[i];
            if tier == 0 {
                mem[i] = (c as u32 + b.slots) * R + j as u32;
                continue;
            }
            let k = b.rule[c];
            let hit = mem[j] < (256 + k.quota) * R;
            mem[i] = if hit {
                assert!(!protected(j) && !std::mem::replace(&mut hidden[j], true));
                cuts += 1;
                (k.first - 256) * R + mem[j]
            } else {
                k.single * R + j as u32
            };
        }
        for i in 0..n {
            if protected(i) {
                saved[i] = saved[i].min(std::mem::replace(&mut mem[i], EMPTY));
            }
        }
    }
    for i in 0..n {
        if protected(i) {
            mem[i] = saved[i]
        }
    }
    assert_eq!(cuts, cost.cut);
    let mut reused = false;
    let mut hit_mass = 0;
    for i in 0..n {
        let e = mem[i];
        let kid = (e / R) as usize;
        let command = &[OPAQUE as u32];
        let w = if letter[i] == OPAQUE {
            assert_eq!(kid, OPAQUE + b.slots as usize);
            &command[..]
        } else {
            &b.words[kid - 256][..]
        };
        let mut j = i;
        for (k, &c) in w.iter().enumerate() {
            assert_eq!(c as usize, letter[j]);
            if k > 0 {
                assert!(hidden[j] && !protected(j));
            }
            j = next[j];
        }
        if hidden[i] && w.len() > 1 {
            reused = true
        }
        assert_eq!(j, (e % R) as usize);
        assert!(!hidden[j]);
        if !hidden[i] {
            hit_mass += w.len();
        }
    }
    assert_eq!(hit_mass, n);
    (cuts, cycles > 1, reused)
}

fn enumerate(b: &Book, n: usize, p: &mut Vec<usize>, alphabet: &[usize], stats: &mut [usize; 4]) {
    if p.len() < n {
        for i in 0..n {
            if !p.contains(&i) {
                p.push(i);
                enumerate(b, n, p, alphabet, stats);
                p.pop();
            }
        }
        return;
    }
    let mut letters = vec![0; n];
    for mut h in 0..alphabet.len().pow(n as u32) {
        for a in &mut letters {
            *a = alphabet[h % alphabet.len()];
            h /= alphabet.len();
        }
        for pins in 0..1usize << n {
            let (d, multi, reused) = check(b, p, &letters, pins);
            stats[0] += 1;
            stats[1] += usize::from(multi);
            stats[2] += usize::from(reused);
            stats[3] += usize::from(d > 0);
        }
    }
}

fn main() {
    let b = Book::load(classes());
    // Identical adjacent pair counts even including the cyclic seam.
    let a = [0, 1, 2, 256, 1, 256];
    let c = [0, 1, 256, 1, 2, 256];
    let p = [1, 2, 3, 4, 5, 0];
    let pairs = |s: &[usize]| {
        let mut z = p
            .iter()
            .enumerate()
            .map(|(i, &j)| (s[i], s[j]))
            .collect::<Vec<_>>();
        z.sort_unstable();
        z
    };
    assert_eq!(pairs(&a), pairs(&c));
    assert_eq!(check(&b, &p, &a, 1).0, 1);
    assert_eq!(check(&b, &p, &c, 1).0, 2);
    println!("same labelled pair counts, 1 versus 2 cuts");
    let path = [1, 2, 3, 0];
    assert_eq!(check(&b, &path, &[0, 4, 5, 3], 1).0, 3);
    assert_eq!(check(&b, &path, &[0, 4, 5, 3], 5).0, 2);
    // Two overlapping successes on 0,4,5 would contribute 2+1
    // extra commands in stored words but only 2 removed visits.
    assert_eq!(check(&b, &path, &[0, 4, 5, 256], 1).0, 2);
    // Turning everything cold leaves the first and third arrows.
    assert_eq!(check(&b, &path, &[0, 1, 2, 3], 1).0, 2);
    let mut stats = [0; 4];
    for n in 1..=4 {
        enumerate(&b, n, &mut vec![], &[0, 1, 2, 3, 4, 5, 256], &mut stats);
    }
    println!(
        "cases {} multicycle {} hidden_compound {} contracted {}",
        stats[0], stats[1], stats[2], stats[3]
    );
}
