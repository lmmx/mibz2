//! Journal swarm task T12 (docs/journal/2026-12-08-routing-and-spelling, 17:01Z): carry depth.
//!
//! The initial free closure of each block's LF interval exchange, run in synchronous rounds
//! under Proposition 4's wake rule. A probe: nothing in the decoder calls it.
//!
//! ```text
//! cp research/synthesis/free-closure-carry-depth/carry_depth.rs examples/
//! cargo run --release --example carry_depth -- FILE.bz2 [MIN_ROWS]   one JSON line a block
//! cargo run --release --example carry_depth -- --columns < cols.txt  one JSON line a column
//! ```
//!
//! **The exchange** is the one in `rauzy_lane_packet_check.py`: band i is run i of L, its top
//! interval is where the run lies in L, its bottom interval is its image (runs sorted stably
//! by byte). Coordinates stay fixed; a move leaves a hole. A corner is a position c that is
//! the right end of one band's top interval and of another band's bottom interval. A move at
//! c (right-handed Rauzy step) is free iff it is a tie or its landing is already a footprint
//! point (Proposition 3).
//!
//! **A round** tests every queued corner, keeps the free ones, and takes them greedily in
//! ascending corner order, skipping a corner whose band was already taken this round (the
//! participants of one round are disjoint). Disjoint free moves commute and stay free
//! (a free move deletes one bottom-cut footprint point and adds none, so no other landing
//! leaves the footprint). After the round's moves, the queue for the next round is the
//! free corners that lost the disjointness draw plus, for each move, the current top and
//! bottom ends of both surviving participants (Proposition 4; no paid move happens here).
//! The closure ends at the first round with no free corner. A full scan then asserts
//! quiescence: no free corner remains anywhere.
//!
//! **A carry** is a chain of moves in which each move is at the corner the previous one
//! slid: a strict move at c with narrower tile width w leaves the wider band's end at
//! c - w (the top end of the wider top band, or the bottom end of the wider bottom band);
//! if the next move taken there still has that band as a participant with that end, it
//! continues the carry. A tie deletes a band and ends its carry. The longest carry is the
//! longest such chain; it is at most the number of rounds.
//!
//! Per block: n, r, q (distinct bytes), rho = 1 + des(beta) with beta the top indices in
//! bottom order, free steps (strict, ties), rounds, moves per round (max), the longest
//! carry, re-tests, the round index by which 50/90/99% of the moves were done, the moves per
//! round, and `carry_hist[k]`: the moves that are the k-th of their carry. `depth` is the
//! realised band-touch chain: a move's level is one more than the latest level of a move that
//! touched either of its bands (a corner's existence and freeness depend only on its two bands
//! and the footprint, which free moves only shrink). `deferred` counts free corners that lost a
//! round's disjointness draw (a corner deferred in several rounds counts each time).
//! `zdepth` is the same chain with every carry continuation weighted 0: the rounds if each
//! carry ran as one batched step (its own slid band is the only band it carries forward).
//! `wdepth` weights 0 instead every move whose wider band also won its previous move, at
//! either end (consecutive wins of one band grouped, as a Zorich step groups one winner's Rauzy
//! steps).
//! `zpath` is one zdepth critical path as [corner, top band, bottom band, top width, bottom
//! width, round, continues a carry].
//! `longest` lists the longest carry's moves as [corner, slid band, partner, slid band's width,
//! partner's width, round].
//! `CARRY_ORDER=desc` takes each round's corners in descending order instead, to test whether
//! the round count depends on the draw.

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::io::BufRead;

const NONE: u32 = u32::MAX;

struct Ex {
    top: Vec<u32>,
    bot: Vec<u32>,
    w: Vec<u32>,
    alive: Vec<bool>,
    top_end: Vec<u32>,
    bot_end: Vec<u32>,
}

impl Ex {
    fn new(col: &[u8]) -> (Ex, usize, u32) {
        let n = col.len();
        let mut runs: Vec<(u8, u32, u32)> = Vec::new();
        let mut i = 0;
        while i < n {
            let mut j = i + 1;
            while j < n && col[j] == col[i] {
                j += 1;
            }
            runs.push((col[i], i as u32, (j - i) as u32));
            i = j;
        }
        let r = runs.len();
        // stable sort of the runs by byte: the bottom order
        let mut order: Vec<usize> = (0..r).collect();
        order.sort_by_key(|&k| runs[k].0);
        let mut ex = Ex {
            top: vec![0; r],
            bot: vec![0; r],
            w: vec![0; r],
            alive: vec![true; r],
            top_end: vec![NONE; n + 1],
            bot_end: vec![NONE; n + 1],
        };
        let mut row = 0u32;
        for &k in &order {
            ex.top[k] = runs[k].1;
            ex.w[k] = runs[k].2;
            ex.bot[k] = row;
            row += runs[k].2;
        }
        for k in 0..r {
            ex.top_end[(ex.top[k] + ex.w[k]) as usize] = k as u32;
            ex.bot_end[(ex.bot[k] + ex.w[k]) as usize] = k as u32;
        }
        let des = order.windows(2).filter(|p| p[0] > p[1]).count();
        let mut seen = [false; 256];
        for &(b, _, _) in &runs {
            seen[b as usize] = true;
        }
        let q = seen.iter().filter(|&&s| s).count() as u32;
        (ex, 1 + des, q)
    }

    fn in_footprint(&self, p: u32) -> bool {
        self.top_end[p as usize] != NONE || self.bot_end[p as usize] != NONE
    }

    /// The move at c, if c is a corner: (top band, bottom band).
    fn corner(&self, c: u32) -> Option<(u32, u32)> {
        let (a, b) = (self.top_end[c as usize], self.bot_end[c as usize]);
        (a != NONE && b != NONE && a != b).then_some((a, b))
    }

    fn is_free(&self, a: u32, b: u32) -> bool {
        let (wa, wb) = (self.w[a as usize], self.w[b as usize]);
        if wa > wb {
            self.in_footprint(self.bot[a as usize] + wa - wb)
        } else if wb > wa {
            self.in_footprint(self.top[b as usize] + wb - wa)
        } else {
            true
        }
    }

    /// Apply the move at c. Returns the slid corner (position, band) for a strict move.
    fn step(&mut self, c: u32, a: u32, b: u32) -> Option<(u32, u32)> {
        let (ai, bi) = (a as usize, b as usize);
        let (wa, wb) = (self.w[ai], self.w[bi]);
        debug_assert!(self.top[ai] + wa == c && self.bot[bi] + wb == c);
        if wa > wb {
            let p = self.bot[ai] + wa - wb;
            let a_bot_end = self.bot[ai] + wa;
            self.top_end[c as usize] = NONE;
            self.bot_end[c as usize] = NONE;
            self.w[ai] = wa - wb;
            self.bot[bi] = p;
            self.top_end[(c - wb) as usize] = a;
            debug_assert!(self.bot_end[p as usize] == NONE);
            self.bot_end[p as usize] = a;
            self.bot_end[a_bot_end as usize] = b;
            Some((c - wb, a))
        } else if wb > wa {
            let p = self.top[bi] + wb - wa;
            let b_top_end = self.top[bi] + wb;
            self.top_end[c as usize] = NONE;
            self.bot_end[c as usize] = NONE;
            self.w[bi] = wb - wa;
            self.top[ai] = p;
            debug_assert!(self.top_end[p as usize] == NONE);
            self.top_end[p as usize] = b;
            self.top_end[b_top_end as usize] = a;
            self.bot_end[(c - wa) as usize] = b;
            Some((c - wa, b))
        } else {
            let a_bot_end = self.bot[ai] + wa;
            self.top_end[c as usize] = NONE;
            self.bot_end[c as usize] = NONE;
            self.alive[ai] = false;
            self.bot[bi] = self.bot[ai];
            self.bot_end[a_bot_end as usize] = b;
            None
        }
    }
}

#[derive(Default)]
struct Out {
    strict: u64,
    ties: u64,
    rounds: u32,
    max_round: u64,
    carry: u32,
    retests: u64,
    depth: u32,
    zdepth: u32,
    wdepth: u32,
    /// the zdepth critical path, move by move: (corner, top band, bottom band, top width, bottom width, round, carried)
    zpath: Vec<(u32, u32, u32, u32, u32, u32, bool)>,
    deferred: u64,
    /// the longest carry, move by move: (corner, slid band, partner, slid band's width, partner's width, round)
    longest: Vec<(u32, u32, u32, u32, u32, u32)>,
    per_round: Vec<u64>,
    carry_hist: Vec<u64>,
}

fn closure(ex: &mut Ex) -> Out {
    let n1 = ex.top_end.len();
    let r = ex.w.len();
    let mut out = Out::default();
    let mut queued = vec![0u32; n1];
    let mut taken = vec![0u32; r];
    // dependency depth: a move's level is one more than the last level to touch either band
    let mut level = vec![0u32; r];
    // the same with each carry continuation free (a carry batched as one Zorich-style step)
    let mut zlevel = vec![0u32; r];
    let mut zby = vec![NONE; r];
    // and with every repeat win free: a band that won its previous move and wins again carries
    // its level (consecutive wins of one band at either end grouped, as Zorich groups one
    // winner's Rauzy steps)
    let mut wlevel = vec![0u32; r];
    let mut won_last = vec![false; r];
    let mut zparent: Vec<u32> = Vec::new();
    let mut zbest = (0u32, NONE);
    // carry bookkeeping: the slid corner's position -> (band, carry length so far)
    let mut slid_band = vec![NONE; n1];
    let mut slid_len = vec![0u32; n1];
    let mut slid_from = vec![NONE; n1];
    // every move: (corner, top band, bottom band, top width, bottom width, round, carry parent)
    let mut log: Vec<(u32, u32, u32, u32, u32, u32, u32)> = Vec::new();
    let mut best = (0u32, NONE);
    let mut queue: Vec<u32> = (0..n1 as u32).filter(|&c| ex.corner(c).is_some()).collect();
    let mut stamp = 1u32;
    let desc = std::env::var("CARRY_ORDER").is_ok_and(|v| v == "desc");
    loop {
        stamp += 1;
        queue.sort_unstable();
        queue.dedup();
        if desc {
            queue.reverse();
        }
        let mut moves: Vec<(u32, u32, u32)> = Vec::new();
        let mut next: Vec<u32> = Vec::new();
        for &c in &queue {
            out.retests += 1;
            let Some((a, b)) = ex.corner(c) else { continue };
            if !ex.is_free(a, b) {
                continue; // parked: only a change to a or b can wake it
            }
            if taken[a as usize] == stamp || taken[b as usize] == stamp {
                out.deferred += 1;
                next.push(c);
                continue;
            }
            taken[a as usize] = stamp;
            taken[b as usize] = stamp;
            moves.push((c, a, b));
        }
        if moves.is_empty() {
            break;
        }
        out.rounds += 1;
        out.per_round.push(moves.len() as u64);
        out.max_round = out.max_round.max(moves.len() as u64);
        let mut slides: Vec<(u32, u32, u32, u32)> = Vec::new();
        for &(c, a, b) in &moves {
            debug_assert!(ex.corner(c) == Some((a, b)) && ex.is_free(a, b));
            let cont = slid_band[c as usize] != NONE
                && (slid_band[c as usize] == a || slid_band[c as usize] == b);
            let len = if cont { slid_len[c as usize] + 1 } else { 1 };
            let parent = if cont { slid_from[c as usize] } else { NONE };
            log.push((c, a, b, ex.w[a as usize], ex.w[b as usize], out.rounds, parent));
            if len > best.0 {
                best = (len, log.len() as u32 - 1);
            }
            let lv = 1 + level[a as usize].max(level[b as usize]);
            let carried = if cont { slid_band[c as usize] } else { NONE };
            let zl = |k: u32| zlevel[k as usize] + u32::from(k != carried);
            let zlv = zl(a).max(zl(b)).max(1);
            let pk = if zl(a) >= zl(b) { a } else { b };
            zparent.push(if zl(pk) == zlv { zby[pk as usize] } else { NONE });
            zlevel[a as usize] = zlv;
            zlevel[b as usize] = zlv;
            let (wa, wb) = (ex.w[a as usize], ex.w[b as usize]);
            let winner = if wa > wb { a } else if wb > wa { b } else { NONE };
            let wl = |k: u32| wlevel[k as usize] + u32::from(!(k == winner && won_last[k as usize]));
            let wlv = wl(a).max(wl(b)).max(1);
            wlevel[a as usize] = wlv;
            wlevel[b as usize] = wlv;
            won_last[a as usize] = a == winner;
            won_last[b as usize] = b == winner;
            out.wdepth = out.wdepth.max(wlv);
            zby[a as usize] = zparent.len() as u32 - 1;
            zby[b as usize] = zparent.len() as u32 - 1;
            if zlv > zbest.0 {
                zbest = (zlv, zparent.len() as u32 - 1);
            }
            out.zdepth = out.zdepth.max(zlv);
            level[a as usize] = lv;
            level[b as usize] = lv;
            out.depth = out.depth.max(lv);
            slid_band[c as usize] = NONE;
            out.carry = out.carry.max(len);
            if out.carry_hist.len() <= len as usize {
                out.carry_hist.resize(len as usize + 1, 0);
            }
            out.carry_hist[len as usize] += 1;
            match ex.step(c, a, b) {
                Some((pos, band)) => {
                    out.strict += 1;
                    slides.push((pos, band, len, log.len() as u32 - 1));
                }
                None => out.ties += 1,
            }
            for k in [a, b] {
                if ex.alive[k as usize] {
                    let (t, bo) = (
                        ex.top[k as usize] + ex.w[k as usize],
                        ex.bot[k as usize] + ex.w[k as usize],
                    );
                    for e in [t, bo] {
                        if queued[e as usize] != stamp {
                            queued[e as usize] = stamp;
                            next.push(e);
                        }
                    }
                }
            }
        }
        for (pos, band, len, from) in slides {
            slid_band[pos as usize] = band;
            slid_len[pos as usize] = len;
            slid_from[pos as usize] = from;
        }
        queue = next;
    }
    let mut i = best.1;
    let mut chain = Vec::new();
    while i != NONE {
        chain.push(log[i as usize]);
        i = log[i as usize].6;
    }
    chain.reverse();
    for w in chain.windows(2) {
        // the band slid by one move is a participant of the next
        let slid = if w[0].3 > w[0].4 { w[0].1 } else { w[0].2 };
        assert!(slid == w[1].1 || slid == w[1].2);
    }
    for (k, m) in chain.iter().enumerate() {
        let slid = if k + 1 < chain.len() {
            if m.3 > m.4 { m.1 } else { m.2 }
        } else if chain.len() > 1 {
            let p = chain[k - 1];
            if p.3 > p.4 { p.1 } else { p.2 }
        } else {
            m.1
        };
        let (other, ws, wo) = if slid == m.1 { (m.2, m.3, m.4) } else { (m.1, m.4, m.3) };
        out.longest.push((m.0, slid, other, ws, wo, m.5));
    }
    let mut i = zbest.1;
    while i != NONE {
        let m = log[i as usize];
        out.zpath.push((m.0, m.1, m.2, m.3, m.4, m.5, m.6 != NONE));
        i = zparent[i as usize];
    }
    out.zpath.reverse();
    // quiescence, by a full scan
    for c in 0..n1 as u32 {
        if let Some((a, b)) = ex.corner(c) {
            assert!(!ex.is_free(a, b), "free corner {c} left after the closure");
        }
    }
    out
}

fn collapsed(ex: &Ex) -> Vec<(u32, u32, u32)> {
    let mut rows: Vec<u32> = Vec::new();
    for k in 0..ex.w.len() {
        if ex.alive[k] {
            rows.extend(ex.top[k]..ex.top[k] + ex.w[k]);
        }
    }
    rows.sort_unstable();
    let idx = |x: u32| rows.binary_search(&x).unwrap() as u32;
    let mut v: Vec<(u32, u32, u32)> = (0..ex.w.len())
        .filter(|&k| ex.alive[k])
        .map(|k| (idx(ex.top[k]), idx(ex.bot[k]), ex.w[k]))
        .collect();
    v.sort_unstable();
    v
}

fn pct_round(per: &[u64], f: f64) -> u32 {
    let tot: u64 = per.iter().sum();
    let mut acc = 0u64;
    for (i, &m) in per.iter().enumerate() {
        acc += m;
        if acc as f64 >= f * tot as f64 {
            return i as u32 + 1;
        }
    }
    per.len() as u32
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args[1] == "--columns" {
        // one column a line, as comma-separated small integers
        for line in std::io::stdin().lock().lines() {
            let line = line.unwrap();
            let col: Vec<u8> = line.split(',').map(|s| s.trim().parse().unwrap()).collect();
            let (mut ex, rho, q) = Ex::new(&col);
            let o = closure(&mut ex);
            let c = collapsed(&ex);
            println!(
                "{{\"col\":\"{line}\",\"rho\":{rho},\"q\":{q},\"steps\":{},\"rounds\":{},\"carry\":{},\"depth\":{},\"collapsed\":{:?}}}",
                o.strict + o.ties,
                o.rounds,
                o.carry,
                o.depth,
                c.iter().map(|&(a, b, w)| [a, b, w]).collect::<Vec<_>>()
            );
        }
        return;
    }
    let data = std::fs::read(&args[1]).expect("read");
    let min: usize = args.get(2).map_or(65536, |s| s.parse().unwrap());
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let (mut ll, mut counts) = (Vec::new(), [0u32; 256]);
    let mut syms = Vec::new();
    let mut i = 0;
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        if ll.len() >= min {
            let n = ll.len();
            let (mut ex, rho, q) = Ex::new(&ll);
            let r = ex.w.len();
            let t = std::time::Instant::now();
            let o = closure(&mut ex);
            let secs = t.elapsed().as_secs_f64();
            let alive = ex.alive.iter().filter(|&&x| x).count();
            println!(
                "{{\"block\":{i},\"n\":{n},\"r\":{r},\"q\":{q},\"rho\":{rho},\"free_steps\":{},\"strict\":{},\"ties\":{},\"bands_left\":{alive},\"rounds\":{},\"max_moves_round\":{},\"carry\":{},\"retests\":{},\"depth\":{},\"zdepth\":{},\"wdepth\":{},\"deferred\":{},\"round50\":{},\"round90\":{},\"round99\":{},\"per_round\":{:?},\"carry_hist\":{:?},\"longest\":{:?},\"zpath\":{:?},\"secs\":{secs:.3}}}",
                o.strict + o.ties,
                o.strict,
                o.ties,
                o.rounds,
                o.max_round,
                o.carry,
                o.retests,
                o.depth,
                o.zdepth,
                o.wdepth,
                o.deferred,
                pct_round(&o.per_round, 0.5),
                pct_round(&o.per_round, 0.9),
                pct_round(&o.per_round, 0.99),
                o.per_round,
                o.carry_hist,
                o.longest.iter().map(|t| [t.0, t.1, t.2, t.3, t.4, t.5]).collect::<Vec<_>>(),
                o.zpath.iter().map(|t| [t.0, t.1, t.2, t.3, t.4, t.5, u32::from(t.6)]).collect::<Vec<_>>()
            );
            i += 1;
        }
        syms = b.syms;
    }
}
