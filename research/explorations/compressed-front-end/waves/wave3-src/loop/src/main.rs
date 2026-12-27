//! usage: cfe-loop TURN[:AHEAD] FILE LEVEL WARM BIT...   one pass over each block, for `trace` and `sim`; TURN `apart`: the lane, then the front
//!        cfe-loop check FILE LEVEL BIT...               every turn against the solo loops and the shipped stages
//!        cfe-loop count FILE LEVEL TURN BIT...          how much ran fused and how much alone
//! Marks: 1 header, 7 tables, 6 lookups alone, 2 the front's rest (all of it without the feature `parts`), 10 structure, 11 the fused turns and all appends, 13 appends alone at the end, 12 strips
#![allow(unsafe_op_in_unsafe_fn, dead_code, clippy::all)]
mod dense;
mod fused;
mod head;
mod lanes;
mod quick;
mod tree;
use fused::{Feed, CHECKING, NOTES};
use lanes::{End, Lane, Room};
use mibz2::cfe::{mark, on, Shipped, Stage, Syms};
use std::mem::{take, ManuallyDrop};

struct All {
    room: Option<Room>,
    build: quick::Quick,
    out: Vec<u8>,
    front: dense::Dense,
}

/// The block, its symbols left in `out`. The end bit, whether the front took it, and the counts
fn block(a: &mut All, d: &[u8], bit: u64, level: u32, turn: &str, ahead: usize) -> (Option<u64>, bool, fused::Counts, usize, [u32; 3]) {
    mark(1);
    let mut room = a.room.take().unwrap();
    // SAFETY: the processor has what `main` asked for
    let h = unsafe { head::read(d, bit, level, &mut room.list, (&mut room.trees[..]).try_into().unwrap(), &mut a.build) }.expect("a sound block");
    mark(6);
    let most: usize = room.list[..h.runs].iter().map(|x| (x >> 32) as usize).sum();
    // SAFETY: the same; `h` and `room` are as `read` has just made them of `d`
    let lane = unsafe { Lane::new(d, &h, room, take(&mut a.out), Vec::new()) };
    // SAFETY: a second owner that is not dropped; the front reads what the lane has written. The length is the bound that the selectors give
    let v = unsafe { Vec::from_raw_parts(lane.out.as_ptr().cast_mut(), most, lane.out.capacity()) };
    let mut feed = Feed::new(lane, turn, ahead);
    if turn == "apart" {
        feed.upto(usize::MAX);
    }
    mark(2);
    let s = ManuallyDrop::new(Syms::new(v, h.seq, h.alpha as u16 - 1, h.orig_ptr, h.max_len));
    let ok = a.front.whole(&s, &mut feed);
    mark(6);
    feed.upto(usize::MAX);
    mark(0);
    let end = match feed.lane.end {
        Some(End::Whole(at)) => Some(at),
        _ => None,
    };
    a.out = take(&mut feed.lane.out);
    a.room = Some(feed.lane.room);
    (end, ok, feed.counts, h.runs, feed.used)
}

fn main() {
    assert!(std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("bmi1") && std::is_x86_feature_detected!("bmi2") && std::is_x86_feature_detected!("lzcnt") && std::is_x86_feature_detected!("popcnt"));
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = std::fs::read(&a[1]).unwrap();
    let level: u32 = a[2].parse().unwrap();
    let mut all = All { room: Some(Room::default()), build: quick::Quick::default(), out: Vec::new(), front: dense::Dense::default() };
    if a[0] == "check" {
        CHECKING.store(true, std::sync::atomic::Ordering::Relaxed);
        let (mut stage, mut shipped) = (Stage::default(), Shipped::default());
        let (mut n, mut taken) = (0, 0);
        for bit in a[3..].iter().map(|x| x.parse().unwrap()) {
            let (Some(Ok(want)), end) = stage.read(&d, bit, level) else { panic!("no block at {bit}") };
            // (a block with all 256 values has symbols that a byte does not hold; the front does not take it)
            if !want.pos256().is_empty() {
                stage.give(want);
                continue;
            }
            let took = want.admits() && shipped.front(&want);
            let base = block(&mut all, &d, bit, level, "apart", 0);
            assert!(all.out == want.bytes() && base.0 == Some(end) && base.1 == took, "apart {bit}");
            let notes = NOTES.take().unwrap_or_default();
            for name in fused::TURNS.iter().map(|t| t.0).filter(|t| !t.starts_with("w")).chain(["auto"]) {
                for ahead in [0, 1500] {
                    all.out.fill(0xAA);
                    let r = block(&mut all, &d, bit, level, name, ahead);
                    assert!(all.out == want.bytes(), "{name} symbols {bit}");
                    assert!(r.0 == Some(end) && r.1 == took, "{name} end {bit} {r:?} {took}");
                    let mine = NOTES.take().unwrap_or_default();
                    assert!(!took || mine == notes, "{name} logs {bit}: {} {} first at {:?}", mine.len(), notes.len(), mine.iter().zip(&notes).position(|(a, b)| a != b));
                    assert!(!took || all.front.canon() == shipped.canon(), "{name} canon {bit}");
                    n += 1;
                }
            }
            taken += usize::from(took);
            stage.give(want);
        }
        println!("{n} readings the same, {taken} blocks taken");
        return;
    }
    if a[0] == "count" {
        for bit in a[4..].iter().map(|x| x.parse().unwrap()) {
            let r = {
                let (t, x) = a[3].split_once(':').map_or((&a[3][..], 0), |x| (x.0, x.1.parse().unwrap()));
                block(&mut all, &d, bit, level, t, x)
            };
            println!("{bit} {} symbols {} runs {} {:?} {:?}", r.1, all.out.len(), r.3, r.2, r.4);
        }
        return;
    }
    let (turn, ahead) = a[0].split_once(':').map_or((&a[0][..], 0), |x| (x.0, x.1.parse().unwrap()));
    assert!(turn == "apart" || turn == "auto" || fused::TURNS.iter().any(|t| t.0 == turn));
    let warm: usize = a[3].parse().unwrap();
    for (k, bit) in a[4..].iter().map(|x| x.parse().unwrap()).enumerate() {
        on(true, if k < warm { 100 } else { 0 });
        let r = block(&mut all, &d, bit, level, turn, ahead);
        println!("{} {:?}", all.out.len(), r);
    }
}
