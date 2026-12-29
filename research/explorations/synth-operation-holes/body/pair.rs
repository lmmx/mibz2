//! Times the shipped constructor and the body on the same strips inside the worker, checks the
//! body's bands row by row, and reports. Staged copies only.
use super::nested::Nested;
use crate::open::{long_word, INLINE, LONG};
use std::cell::RefCell;
use std::time::Instant;

#[derive(Default)]
pub struct State {
    k: Nested,
    strips: Vec<u32>,
    pub check: bool,
    pub round: usize,
    block: usize,
    /// a round: shipped ns, body ns
    pub ns: Vec<[u64; 2]>,
    pub blocks: usize,
    pub refused: usize,
    pub bands: [usize; 2],
    pub work: [usize; 4],
    pub meta: bool,
}
thread_local!(pub static S: RefCell<State> = RefCell::default());

fn body(s: &mut State, n: u32, thin: &[u32; 256], thick: &[u32; 256]) {
    let t = Instant::now();
    let ok = s.k.run(n, thin, thick, &s.strips);
    let e = t.elapsed().as_nanos() as u64;
    let r = s.round;
    if s.ns.len() <= r {
        s.ns.resize(r + 1, [0; 2]);
    }
    s.ns[r][1] += e;
    s.refused += usize::from(ok.is_none());
}

pub(super) fn before(n: u32, _m: u32, thin: &[u32; 256], thick: &[u32; 256], strips: &[u32]) -> Instant {
    S.with_borrow_mut(|s| {
        s.strips.clear();
        s.strips.extend_from_slice(strips);
        // which goes first alternates by block and by round
        if (s.block + s.round) % 2 == 0 {
            body(s, n, thin, thick);
        }
    });
    Instant::now()
}

fn word<'a>(code: u32, i: &'a [[u8; INLINE]], l: &[u8], sp: &'a [u8]) -> &'a [u8] {
    let c = code as usize;
    if l[c] == LONG { long_word(&i[c], sp) } else { &i[c][..l[c] as usize] }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn after(t: Instant, n: u32, m: u32, thin: &[u32; 256], thick: &[u32; 256], bands: impl Iterator<Item = u64>, i16: &[[u8; INLINE]], lens: &[u8], sp: &[u8], meta: bool) {
    let e = t.elapsed().as_nanos() as u64;
    S.with_borrow_mut(|s| {
        if (s.block + s.round) % 2 == 1 {
            body(s, n, thin, thick);
        }
        s.block += 1;
        s.blocks += 1;
        let r = s.round;
        s.ns[r][0] += e;
        s.meta |= meta;
        if !s.check {
            return;
        }
        let un = |b: u64| ((b & 0xF_FFFF) as u32, ((b >> 20) & 0xF_FFFF) as u32, (b >> 40) as u32);
        let mut want = Vec::with_capacity(m as usize);
        let mut at = 0;
        for b in bands {
            let (end, dst, code) = un(b);
            s.bands[0] += 1;
            for k in at..end { want.push((dst + k - at, code)); }
            at = end;
        }
        assert_eq!(at, m);
        at = 0;
        for &b in &s.k.bands {
            let (end, dst, code) = un(b);
            s.bands[1] += 1;
            assert!(end > at);
            let w = word(code, &s.k.inline16, &s.k.lens, &s.k.spelling);
            let mut last = u32::MAX;
            for k in at..end {
                let (d, c) = want[k as usize];
                assert_eq!(d, dst + k - at, "row {k}");
                if c != last { assert_eq!(w, word(c, i16, lens, sp), "row {k}"); last = c; }
            }
            at = end;
        }
        assert_eq!(at, m);
        for (a, b) in s.work.iter_mut().zip(s.k.work()) { *a += b; }
    })
}

/// Decodes `data` once with the check, then `rounds` times, on one thread
pub fn drive(data: &[u8], rounds: usize) {
    S.with_borrow_mut(|s| s.check = true);
    let out = crate::decode(data).unwrap();
    S.with_borrow_mut(|s| {
        println!("bytes {} blocks {} refused {} meta {} bands shipped/body {:?} nodes/kids/bands/tape {:?}", out.len(), s.blocks, s.refused, s.meta, s.bands, s.work);
        s.check = false;
        s.ns.clear();
    });
    for r in 0..rounds {
        S.with_borrow_mut(|s| s.round = r);
        crate::decode(data).unwrap();
    }
    S.with_borrow(|s| {
        let mut q: Vec<f64> = s.ns.iter().map(|x| x[1] as f64 / x[0] as f64).collect();
        q.sort_by(f64::total_cmp);
        let med = |i: usize| { let mut v: Vec<u64> = s.ns.iter().map(|x| x[i]).collect(); v.sort(); v[v.len() / 2] as f64 / 1e6 };
        println!("shipped {:.3} ms  body {:.3} ms  paired ratio median {:.4} [{:.4}, {:.4}] over {} rounds", med(0), med(1), q[q.len() / 2], q[0], q[q.len() - 1], q.len());
    });
}
