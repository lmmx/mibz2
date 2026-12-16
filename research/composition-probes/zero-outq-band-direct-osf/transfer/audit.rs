//! Independent witnesses for the private, fixed-arm research overlay.
#![forbid(unsafe_code)]

use super::uninit_out::*;
use super::{long_slot, Band, Cap, Kernel, LIMIT, LONG};
use crate::bwt::{InverseBwt, Plain};
use std::mem::MaybeUninit;

fn flat() {
    let mut scratch = vec![MaybeUninit::uninit(); 17_000];
    let mut tape = FlatUninit::create(&mut scratch).unwrap();
    let mut x = (1 << 19) | 0xab;
    assert_eq!(tape.put(0, x), x);
    assert_eq!(tape.put(x, 0), x);
    for j in 1..=13 {
        x = tape.put(x, x);
        assert!(!tape.failed);
        let (at, len) = tape.get(x);
        assert_eq!(len, 1 << j);
        assert!(tape.bytes(at, len).iter().all(|&v| v == 0xab));
        assert!(tape.short_array(at)[..len.min(16)]
            .iter()
            .all(|&v| v == 0xab));
    }
    let old = tape.stop;
    assert_eq!(tape.put(x, x), 0);
    assert!(tape.failed && tape.stop == old);
}

// Exercise both kinds of queue at once, including unused tails, multiple
// chunks, a crossing of rank 65536 and a partial final chunk.
fn queue() {
    let mut records = Vec::new();
    let mut brute: [Vec<u32>; 4] = Default::default();
    let mut n = 0;
    for i in 0..4_131 {
        let w = if i % 257 == 0 { 3 } else { 16 };
        records.push(((i % 4) << 8) | w);
        let end = n + u32::from(w);
        brute[usize::from(i % 4)].extend(n..end);
        n = end;
    }
    let mut out = vec![MaybeUninit::uninit(); n as usize + 16];
    let mut spill = UqSpill::default();
    let mut edges = Vec::new();
    let (f, ns, heads, over) =
        construct_first_slot8_uninit(&mut edges, &mut spill, &records, 65536, Cap::NONE, &mut out);
    assert!(!over && n > 65536 && ns == 0 && f.m == n && f.mark == 65536);
    let mut bands = Vec::new();
    let mut cursors = [0usize; 256];
    let mut answer = Vec::new();
    for (a, cur) in cursors.iter_mut().enumerate() {
        *cur = bands.len();
        if a >= brute.len() {
            continue;
        }
        assert_eq!(brute[a].len(), f.thin[a] as usize);
        let mut todo = brute[a].as_slice();
        for width in [1, 3, 4, 6, 8, 11, 985, 1_001, 2_000, usize::MAX] {
            let span = todo.len().min(width);
            let dst = answer.len() as u32;
            bands.push(Band::new(dst + span as u32, dst, a as u32));
            let (here, rest) = todo.split_at(span);
            answer.extend(here.iter().map(|&v| ((a as u32) << 17) | v));
            todo = rest;
        }
    }
    edges.resize(n as usize, u32::MAX);
    wire_fwd_edges_uninit(
        &out,
        &spill,
        &heads,
        &bands,
        &cursors,
        17,
        false,
        &mut edges,
        &mut [],
    );
    assert_eq!(edges, answer);
}

// The walk gets a single permutation cycle. Give one segment over
// 256 steps, both full and short pages, and an incomplete final LONG.
// A second block repeats a small cycle and a third must refuse.
fn walk<const COMPACT: bool, const FAST: bool>() {
    let widths = [1, 15, 16, 17, 31, 32, 33, 63, 64, 65, 159];
    let mut slots = Vec::new();
    let mut lens = Vec::new();
    let mut words = Vec::new();
    let mut long = Vec::new();
    for (i, len) in widths.into_iter().enumerate() {
        let word: Vec<u8> = (0..len).map(|j| (i + j) as u8).collect();
        let (mut slot, tag) = if len <= 16 - usize::from(COMPACT) {
            let mut slot = [0; 16];
            slot[..len].copy_from_slice(&word);
            (slot, len as u8)
        } else {
            let s = long.len();
            long.extend_from_slice(&word);
            (long_slot(s as u32, long.len() as u32), LONG)
        };
        if COMPACT {
            slot[15] = tag;
        }
        slots.push(slot);
        lens.push(tag);
        words.push(word);
    }
    let m = 2_304;
    // All anchors except the first follow the nonanchors.
    let mut order = vec![0];
    order.extend((0..m).filter(|i| i % 24 != 0));
    order.extend((24..m).step_by(24));
    let mut edges = vec![0u32; m];
    let mut plain = Vec::new();
    for (i, &x) in order.iter().enumerate() {
        let code = i % words.len();
        edges[x] = (code as u32) << 12 | order[(i + 1) % m] as u32;
        plain.extend_from_slice(&words[code]);
    }
    let mut out = Vec::new();
    let mut pages = Vec::new();
    for n in [plain.len(), plain.len() - 5, plain.len() + 97] {
        let mut links = edges.clone();
        assert!(try_walk_uninit::<COMPACT, FAST>(
            &mut pages, &mut links, 0, 12, &slots, &lens, &long, n, &mut out,
        ));
        assert_eq!(out.len(), n);
        // Exact slice comparisons also let Miri use its byte comparator.
        let shared = n.min(plain.len());
        assert_eq!(&out[..shared], &plain[..shared]);
        assert_eq!(&out[shared..], &plain[..n - shared]);
    }
    edges[0] = 0;
    let mut links = edges.clone();
    assert!(!try_walk_uninit::<COMPACT, FAST>(
        &mut pages,
        &mut links,
        0,
        12,
        &slots,
        &lens,
        &long,
        plain.len(),
        &mut out,
    ));
    assert_eq!(edges, links);
}

fn random_columns() {
    let mut seed = 0x4f53465f756e696eu64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed as usize
    };
    let mut kernel = Kernel::default();
    let mut out = Vec::new();
    let mut cases = 0;
    let mut rows = 0;
    for i in 0..if cfg!(miri) { 4 } else { 2400 } {
        let n = match i % 24 {
            0 => 17,
            1 => 129,
            2 => 1_009,
            3 => 4_129,
            4 => 65_539,
            5 => 130_001,
            _ => 1 + next() % 4096,
        };
        let alphabet = 1 + next() % 256;
        let mut column = Vec::new();
        let mut records = Vec::new();
        let mut counts = [0u32; 256];
        while column.len() < n {
            let mut c = (next() % alphabet) as u8;
            if column.last() == Some(&c) {
                c = c.wrapping_add(1);
            }
            let len =
                [1, 2, 3, 15, 16, 17, 31, 126, 127, 128, 255][next() % 11].min(n - column.len());
            counts[c as usize] += len as u32;
            column.resize(column.len() + len, c);
            let mut rem = len;
            while rem != 0 {
                let take = rem.min(127);
                records.push(u16::from(c) << 8 | take as u16);
                rem -= take;
            }
        }
        for p in [0, n - 1, next() % n] {
            let mut want = Vec::new();
            Plain::default().invert(&column, &counts, p as u32, &mut want);
            out.fill(0xa5);
            kernel
                .try_run_with::<true, true>(&records, true, n, p as u32, LIMIT, Cap::NONE, &mut out)
                .unwrap();
            assert_eq!(out, want, "column {i} of {n} at {p}");
            cases += 1;
            rows += n;
        }
    }
    println!("columns: {cases} cases {rows} rows");
}

pub(crate) fn run() {
    #[cfg(miri)]
    let arm = "u3_full";
    #[cfg(not(miri))]
    let arm = std::env::var("MIBZ2_AUDIT_ARM").unwrap_or_else(|_| "u3_full".into());
    crate::probe_cfg::set_mode(crate::probe_cfg::parse_arm(&arm));
    #[cfg(not(tour_miri))]
    {
        flat();
        println!("flat ok");
        queue();
        println!("queue ok");
    }
    #[cfg(not(queue_miri))]
    {
        walk::<true, true>();
        println!("compact walk ok");
        walk::<false, false>();
        println!("walk ok");
        random_columns();
    }
}
