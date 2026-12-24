//! Independent LF and forward-orbit reference for the synthetic verdict.
#![forbid(unsafe_code)]
#![allow(dead_code)]
#[derive(Default)]
struct SegScratch {
    bufs: Vec<Vec<u8>>,
    next: Vec<usize>,
    first: usize,
    n: usize,
}
const PF_L1: u8 = 1;
// Only the synthetic oracle omits the prefetch hint.
fn prefetch<const H: u8>(_: *const u32, _: u32) {}
mod pages;
include!("cycle.rs");

use pages::{paged_walk, Pages};

struct Reference {
    counts: [u32; 256],
    runs: Vec<u16>,
    lf: Vec<u32>,
    psi: Vec<usize>,
}

impl Reference {
    fn new(last: &[u8]) -> Self {
        let mut counts = [0u32; 256];
        let mut runs: Vec<u16> = vec![];
        for &b in last {
            counts[b as usize] += 1;
            let letter = u16::from(b) << 8;
            if let Some(rec) = runs
                .last_mut()
                .filter(|r| **r & !255 == letter && **r & 255 < 127)
            {
                *rec += 1;
            } else {
                runs.push(letter | 1);
            }
        }
        let mut cursor = [0usize; 256];
        for i in 1..256 {
            cursor[i] = cursor[i - 1] + counts[i - 1] as usize;
        }
        let mut lf = vec![0; last.len()];
        let mut psi = vec![usize::MAX; last.len()];
        for (i, &b) in last.iter().enumerate() {
            let q = &mut cursor[b as usize];
            assert_eq!(psi[*q], usize::MAX);
            psi[*q] = i;
            lf[i] = ((*q as u32) << 8) | u32::from(b);
            *q += 1;
        }
        assert!(!psi.contains(&usize::MAX));
        Self {
            counts,
            runs,
            lf,
            psi,
        }
    }
    fn check(&self, pages: &mut Pages, scratch: &mut SegScratch, anchors: &[usize]) {
        assert!(pages::tested(
            pages,
            self.lf.len(),
            &self.counts,
            &self.runs
        ));
        assert!(pages.matches(&self.lf));
        let mut out = vec![0xa9; 7];
        for &start in anchors {
            paged_walk(pages, start as u32, &mut out, scratch);
            assert_eq!(out.len(), self.lf.len());
            let mut at = start;
            for &c in &out {
                at = self.psi[at];
                assert_eq!(c, self.lf[at] as u8);
            }
            assert!(pages.matches(&self.lf));
        }
    }
}

#[test]
fn boundaries_and_alphabets() {
    let (mut pages, mut scratch) = (Pages::default(), SegScratch::default());
    let mut cases = 0;
    let mut rows = 0;
    let mut test = |l: &[u8], anchors: &[usize]| {
        Reference::new(l).check(&mut pages, &mut scratch, anchors);
        cases += 1;
        rows += l.len();
    };
    for over in 0..=126 {
        // The 255 singleton letters plus one large count require 510 pages.
        // The all-zero suffix has a record boundary exactly at 32767.
        let mut l: Vec<u8> = (1..=255).collect();
        l.resize(32768 + over, 0);
        l.resize(131072, 99);
        test(&l, &[32768, 32768 + over]);
    }
    for n in [
        131072, 131073, 163839, 163840, 163841, 899981, 899999, 900000,
    ] {
        let mut l = vec![255; n];
        test(&l, &[0, n - 1]);
        // Cycle length two at row one. Odd n needs primary-phase repair.
        l[..3].copy_from_slice(&[0, 1, 0]);
        test(&l, &[1, 2]);
        for (i, b) in l.iter_mut().enumerate() {
            *b = (i % 251) as u8;
        }
        test(&l, &[0, n - 1]);
        let mut state = 57391378935u64;
        for b in &mut l {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            *b = state as u8;
        }
        test(&l, &[n / 3, 32767]);
    }
    println!("synthetic {cases} blocks, {rows} rows, {} walks", cases * 2);
}

#[test]
fn invalid_inputs() {
    let mut p = Pages::default();
    let r = Reference::new(&vec![7; 131072]);
    for bad in [0, 131071, 131073, 900001, usize::MAX] {
        assert!(!pages::checked(&mut p, bad, &r.counts, &r.runs));
    }
    let mut counts = r.counts;
    counts[7] -= 1;
    assert!(!pages::checked(&mut p, 131072, &counts, &r.runs));
    counts[8] += 1;
    assert!(!pages::checked(&mut p, 131072, &counts, &r.runs));
    for width in [0, 1, 128, 255] {
        let mut broken = r.runs.clone();
        broken[0] = (7 << 8) | width;
        assert!(!pages::checked(&mut p, 131072, &r.counts, &broken));
    }
    assert!(!pages::checked(&mut p, 131072, &r.counts, &r.runs[1..]));
    assert!(pages::checked(&mut p, 131072, &r.counts, &r.runs));
    assert!(p.matches(&r.lf));
}

#[test]
fn tiny_columns() {
    if !pages::SMALL {
        return;
    }
    let mut p = Pages::default();
    let mut count = 0;
    for n in 1..=8 {
        for mut digits in 0..3usize.pow(n) {
            let col: Vec<u8> = (0..n)
                .map(|_| {
                    let d = (digits % 3) as u8;
                    digits /= 3;
                    d
                })
                .collect();
            let mut r = Reference::new(&col);
            r.check(&mut p, &mut SegScratch::default(), &[]);
            r.runs = col.iter().map(|&b| u16::from(b) * 256 + 1).collect();
            r.check(&mut p, &mut SegScratch::default(), &[]);
            count += 1;
        }
    }
    assert_eq!(count, 9840);
    println!("ternary {count} columns times 2 record partitions");
}
