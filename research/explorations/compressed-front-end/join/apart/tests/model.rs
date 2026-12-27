//! All interleavings of a few workers over a few blocks: a model of `Pool::take`, `Pool::worker`, `cancel` and `Decode::epoch` of the
//! tree with a pair's blocks planned apart. `model.sh` builds it with that tree's own `claim.rs`, so the claiming rule is the real one.
//!
//! A step is what happens under one hold of the lock, a wake given outside the lock, or one piece of work outside it (read, plan, finish).
//! Every order of steps is followed, every choice of whom `notify_one` wakes, every place where a block may lack room (at most `needs`
//! times), where a piece of work may fail or panic, or a thread not start (at most `faults` times), and what a lane may refuse.
//!
//! What must hold: no worker sleeps while it could be given something and nobody is about to wake it; every run ends (no state without
//! a next one but the joined ones, and no way round); an epoch that has not failed has planned every candidate before `next`, left nothing
//! in `read` and lost no buffer; the last one has planned and finished every candidate once; at most a block a worker is in `read`, at
//! most two buffers for symbols a worker are ever made; a ready finish goes first, then what is read.
//!
//! usage: model [--more]    the sound pool, then one line for each planted fault, which must be seen, and for three wakes that are not needed
use std::collections::{BTreeMap, HashMap};

#[allow(dead_code)]
mod joined {
    pub(crate) const LANES: usize = 2;
}
#[allow(dead_code)]
mod claim;
use claim::Claims;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Fault {
    Sound,
    NoWakeAtHandingOver,
    RoomBeforeRead,
    NoWakeAtNeed,
    NoWakeAtPublish,
    NoWakeAtFinish,
    OneWakeAtFinish,
    NoWakeAtCancel,
    ReadOnlyInTheWindow,
    ReadBeforeFinish,
    ClaimBeforeRead,
    ReadNotRemoved,
    BuffersDropped,
    BuffersOfOnesOwn,
    RestOfClaimDroppedAtNeed,
}
use Fault::*;
/// Wakes of the shipped pool that no order of steps needs: a block that is published at the front wakes everybody, and nobody goes to
/// sleep while a finish is ready. Left in the code; here to be shown harmless
const NEEDLESS: [Fault; 3] = [NoWakeAtNeed, NoWakeAtFinish, OneWakeAtFinish];
const PLANTED: [Fault; 11] = [
    NoWakeAtHandingOver,
    RoomBeforeRead,
    NoWakeAtPublish,
    NoWakeAtCancel,
    ReadOnlyInTheWindow,
    ReadBeforeFinish,
    ClaimBeforeRead,
    ReadNotRemoved,
    BuffersDropped,
    BuffersOfOnesOwn,
    RestOfClaimDroppedAtNeed,
];

/// Where a worker stands. `Spawn(k)`: the first one, about to start worker k
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
enum At {
    NotYet,
    Spawn(u8),
    Take,
    /// woken, about to have the lock again
    Woken,
    Sleep,
    /// outside the lock: two blocks' symbols
    Reading(u8, u8),
    HandOver(u8, u8, bool, bool),
    WakeOne(u8, u8, bool),
    /// outside the lock: block, last of the claim, whether its symbols are read already
    Planning(u8, u8, bool),
    Publish(u8, u8),
    /// outside the lock: a block of `read`
    PlanningRead(u8, bool),
    PublishRead(u8),
    /// outside the lock
    Finishing(u8),
    GiveBack(u8),
    Cancel,
    CancelWake,
    Gone,
}
use At::*;

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct State {
    next: u8,
    front: u8,
    planned: Vec<u8>,
    finished: Vec<u8>,
    pending: Vec<bool>,
    free: u8,
    small: u8,
    made: u8,
    read: BTreeMap<u8, bool>,
    syms: u8,
    syms_made: u8,
    failed: bool,
    need: bool,
    /// the front block has its room: it waited for it in the epoch before
    fits: bool,
    needs: u8,
    faults: u8,
    /// where each worker is, and the free buffers for symbols that it has
    at: Vec<(At, u8)>,
}

struct Pool<'c> {
    claims: &'c Claims,
    n: usize,
    window: usize,
    /// what the claiming rule is told; 1 lets pairs be made to the end
    workers: usize,
    refusals: bool,
    fault: Fault,
}

#[derive(Default, Clone, Debug)]
struct Seen {
    states: u64,
    ends: u64,
    failed: u64,
    /// takes of a block of `read`: by a worker that had slept; where a block waited for room; with the window full
    by_sleeper: u64,
    at_need: u64,
    past_window: u64,
    most_read: usize,
    most_syms: u8,
}

type Bad = String;

impl Pool<'_> {
    fn wake_all(&self, s: &mut State) {
        for a in &mut s.at {
            if a.0 == Sleep {
                a.0 = Woken;
            }
        }
    }

    fn buffer(&self, s: &mut State, i: usize) {
        let from = if self.claims.small(i) { &mut s.small } else { &mut s.free };
        if *from > 0 {
            *from -= 1;
        } else {
            s.made += 1;
        }
    }

    /// `take` from its lock (or, woken, from the wait's return) to its return or its wait. `short`: a front block that is ready lacks room
    fn take(&self, s: &mut State, w: usize, short: bool, seen: &mut Seen) -> Result<(), Bad> {
        let slept = s.at[w].0 == Woken;
        if !slept {
            match self.fault {
                BuffersDropped => s.at[w].1 = 0,
                BuffersOfOnesOwn => {}
                _ => {
                    s.syms += s.at[w].1;
                    s.at[w].1 = 0;
                }
            }
        }
        loop {
            let i = s.front as usize;
            if s.failed || i == self.n {
                s.at[w].0 = Gone;
                return Ok(());
            }
            let inside = (s.next as usize) < self.n && self.claims.ahead(i, s.next as usize) < self.window;
            if self.fault == RoomBeforeRead && s.need {
                s.at[w].0 = Gone;
                return if s.read.is_empty() { Ok(()) } else { Err("a worker leaves blocks that are read".into()) };
            }
            let early = self.fault == ReadBeforeFinish && !s.read.is_empty();
            if !s.need && s.pending[i] && !early {
                if short && !s.fits && s.needs > 0 {
                    s.need = true;
                    s.needs -= 1;
                    if self.fault != NoWakeAtNeed {
                        self.wake_all(s);
                    }
                    continue;
                }
                s.pending[i] = false;
                s.front += 1;
                s.fits = false;
                s.at[w].0 = Finishing(i as u8);
                match self.fault {
                    NoWakeAtFinish => {}
                    OneWakeAtFinish => {
                        if let Some(a) = s.at.iter_mut().find(|a| a.0 == Sleep) {
                            a.0 = Woken;
                        }
                    }
                    _ => self.wake_all(s),
                }
                return Ok(());
            }
            let first = self.fault == ClaimBeforeRead && inside && !s.need || self.fault == ReadOnlyInTheWindow && !inside;
            if let (Some((&j, &whole)), false) = (s.read.first_key_value(), first) {
                if !s.need && s.pending[i] {
                    return Err("a ready finish is passed over".into());
                }
                if self.fault != ReadNotRemoved {
                    s.read.remove(&j);
                }
                self.buffer(s, j as usize);
                s.at[w].0 = PlanningRead(j, whole);
                seen.by_sleeper += u64::from(slept);
                seen.at_need += u64::from(s.need);
                seen.past_window += u64::from(!inside);
                return Ok(());
            }
            if s.need {
                s.at[w].0 = Gone;
                return Ok(());
            }
            if inside {
                if !s.read.is_empty() {
                    return Err("a claim while a block is read".into());
                }
                let c = self.claims.claim(i, s.next as usize, self.window, self.workers);
                s.next = c.last as u8 + 1;
                let pair = c.last != c.first;
                for _ in s.at[w].1..1 + u8::from(pair) {
                    if s.syms > 0 {
                        s.syms -= 1;
                        s.at[w].1 += 1;
                    }
                }
                self.buffer(s, c.first);
                s.at[w].0 = if pair { Reading(c.first as u8, c.last as u8) } else { Planning(c.first as u8, c.last as u8, false) };
                return Ok(());
            }
            s.at[w].0 = Sleep;
            return Ok(());
        }
    }

    /// A buffer for symbols from the worker's own, or a new one
    fn sym(&self, s: &mut State, w: usize) {
        if s.at[w].1 > 0 {
            s.at[w].1 -= 1;
        } else {
            s.syms_made += 1;
        }
    }

    fn publish(&self, s: &mut State, i: usize) -> Result<(), Bad> {
        if s.pending[i] || s.planned[i] > 0 {
            return Err(format!("block {i} is planned twice"));
        }
        s.planned[i] += 1;
        s.pending[i] = true;
        if i == s.front as usize && self.fault != NoWakeAtPublish {
            self.wake_all(s);
        }
        Ok(())
    }

    /// All that worker `w` may do next
    fn step(&self, s: &State, w: usize, out: &mut Vec<State>, seen: &mut Seen) -> Result<(), Bad> {
        let mut then = |f: &mut dyn FnMut(&mut State) -> Result<(), Bad>| -> Result<(), Bad> {
            let mut t = s.clone();
            f(&mut t)?;
            out.push(t);
            Ok(())
        };
        let outside = matches!(s.at[w].0, Spawn(_) | Reading(..) | Planning(..) | PlanningRead(..) | Finishing(_));
        if outside && s.faults > 0 {
            then(&mut |t| {
                t.faults -= 1;
                if matches!(t.at[w].0, Spawn(_)) {
                    // (a thread that does not start; those after it are not asked for)
                    t.at.iter_mut().filter(|a| a.0 == NotYet).for_each(|a| a.0 = Gone);
                }
                t.at[w].0 = Cancel;
                Ok(())
            })?;
        }
        match s.at[w].0 {
            NotYet | Gone | Sleep => {}
            Spawn(k) => then(&mut |t| {
                if let Some(x) = t.at.iter_mut().find(|a| a.0 == NotYet) {
                    x.0 = Take;
                }
                t.at[w].0 = if k as usize == t.at.len() { Take } else { Spawn(k + 1) };
                Ok(())
            })?,
            Take | Woken => {
                then(&mut |t| self.take(t, w, false, seen))?;
                if !s.need && !s.fits && s.needs > 0 && s.pending.get(s.front as usize) == Some(&true) {
                    then(&mut |t| self.take(t, w, true, seen))?;
                }
            }
            Reading(a, b) => {
                for (x, y) in [(true, true), (true, false), (false, true), (false, false)] {
                    if self.refusals || x && y {
                        then(&mut |t| {
                            for _ in 0..u8::from(x) + u8::from(y) {
                                self.sym(t, w);
                            }
                            t.at[w].0 = HandOver(a, b, x, y);
                            Ok(())
                        })?;
                    }
                }
            }
            HandOver(a, b, x, y) => then(&mut |t| {
                t.read.insert(b, y);
                t.at[w].0 = if self.fault == NoWakeAtHandingOver { Planning(a, b - 1, x) } else { WakeOne(a, b, x) };
                Ok(())
            })?,
            WakeOne(a, b, x) => {
                let mut some = false;
                for v in 0..s.at.len() {
                    if s.at[v].0 == Sleep {
                        some = true;
                        then(&mut |t| {
                            t.at[v].0 = Woken;
                            t.at[w].0 = Planning(a, b - 1, x);
                            Ok(())
                        })?;
                    }
                }
                if !some {
                    then(&mut |t| {
                        t.at[w].0 = Planning(a, b - 1, x);
                        Ok(())
                    })?;
                }
            }
            Planning(i, last, read) => then(&mut |t| {
                if !read && self.claims.lane(i as usize) {
                    self.sym(t, w);
                }
                if read || self.claims.lane(i as usize) {
                    t.at[w].1 += 1;
                }
                t.at[w].0 = Publish(i, last);
                Ok(())
            })?,
            Publish(i, last) => then(&mut |t| {
                self.publish(t, i as usize)?;
                if i == last || t.failed || self.fault == RestOfClaimDroppedAtNeed && t.need {
                    t.at[w].0 = Take;
                } else {
                    self.buffer(t, i as usize + 1);
                    t.at[w].0 = Planning(i + 1, last, false);
                }
                Ok(())
            })?,
            PlanningRead(i, whole) => then(&mut |t| {
                // (one that the lane refused is read again by the shipped reader, into its own buffer)
                t.at[w].1 += u8::from(whole);
                t.at[w].0 = PublishRead(i);
                Ok(())
            })?,
            PublishRead(i) => then(&mut |t| {
                self.publish(t, i as usize)?;
                t.at[w].0 = Take;
                Ok(())
            })?,
            Finishing(i) => then(&mut |t| {
                t.finished[i as usize] += 1;
                t.at[w].0 = GiveBack(i);
                Ok(())
            })?,
            GiveBack(i) => then(&mut |t| {
                if self.claims.small(i as usize) {
                    t.small += 1;
                } else {
                    t.free += 1;
                }
                t.at[w].0 = Take;
                Ok(())
            })?,
            Cancel => then(&mut |t| {
                t.failed = true;
                t.at[w].0 = CancelWake;
                Ok(())
            })?,
            CancelWake => then(&mut |t| {
                if self.fault != NoWakeAtCancel {
                    self.wake_all(t);
                }
                t.at[w].0 = Gone;
                Ok(())
            })?,
        }
        Ok(())
    }

    /// All workers are gone: the state that the next epoch begins with, or `None` at the end
    fn join(&self, s: &State, seen: &mut Seen) -> Result<Option<State>, Bad> {
        if s.failed {
            seen.failed += 1;
            return Ok(None);
        }
        let n = self.n;
        if !s.read.is_empty() || (0..n).any(|i| s.planned[i] != u8::from(i < s.next as usize)) {
            return Err("a candidate before `next` is not planned when the epoch has joined".into());
        }
        if (0..n).any(|i| s.finished[i] != u8::from(i < s.front as usize)) {
            return Err("a block is not finished once".into());
        }
        let out = s.pending.iter().filter(|&&p| p).count() as u8;
        if s.made != s.free + s.small + out {
            return Err("an output buffer is lost".into());
        }
        let own: u8 = s.at.iter().map(|a| a.1).sum();
        if s.syms_made != s.syms + own || own > 0 && self.fault != BuffersOfOnesOwn {
            return Err("a buffer for symbols is lost".into());
        }
        if !s.need {
            seen.ends += 1;
            return if s.front as usize == n { Ok(None) } else { Err("the pool ends early".into()) };
        }
        let mut t = s.clone();
        t.need = false;
        t.fits = true;
        t.syms += own;
        t.at = start(t.at.len());
        Ok(Some(t))
    }

    fn check(&self, s: &State, seen: &mut Seen) -> Result<(), Bad> {
        seen.most_read = seen.most_read.max(s.read.len());
        seen.most_syms = seen.most_syms.max(s.syms_made);
        if s.read.len() > s.at.len() {
            return Err("more blocks read than workers".into());
        }
        if s.syms_made as usize > 2 * s.at.len() {
            return Err("more than two buffers for symbols a worker".into());
        }
        let busy = |a: &At| matches!(a, NotYet | Spawn(_) | Reading(..) | Planning(..) | PlanningRead(..) | Finishing(_) | Sleep | Gone);
        if let Some(w) = s.at.iter().position(|a| a.0 == Sleep) {
            if s.at.iter().all(|a| busy(&a.0)) {
                // nobody is about to wake anybody: whoever sleeps must have nothing to do
                let mut t = s.clone();
                t.at[w].0 = Woken;
                self.take(&mut t, w, false, &mut Seen::default())?;
                if t.at[w].0 != Sleep {
                    return Err(format!("a worker sleeps while it could go on to {:?}", t.at[w].0));
                }
            }
        }
        Ok(())
    }

    /// Every state that can be reached, depth first
    fn all(&self, from: State, seen: &mut Seen) -> Result<(), (Bad, Vec<State>)> {
        let mut known: HashMap<State, bool> = HashMap::new(); // whether all that follows is done
        let mut stack = vec![(from, false)];
        while let Some((s, left)) = stack.pop() {
            if left {
                known.insert(s, true);
                continue;
            }
            match known.get(&s) {
                Some(true) => continue,
                Some(false) => return Err(("the pool goes round for ever".into(), trail(&stack, s))),
                None => {}
            }
            seen.states += 1;
            let mut out = Vec::new();
            let r = if s.at.iter().all(|a| a.0 == Gone) {
                self.join(&s, seen).map(|t| out.extend(t))
            } else {
                self.check(&s, seen).and_then(|()| {
                    for w in 0..s.at.len() {
                        // (two in the same place with the same buffers do the same)
                        if w == 0 || s.at[w] != s.at[w - 1] {
                            self.step(&s, w, &mut out, seen)?;
                        }
                    }
                    if out.is_empty() {
                        return Err("nobody goes on".into());
                    }
                    Ok(())
                })
            };
            if let Err(bad) = r {
                return Err((bad, trail(&stack, s)));
            }
            known.insert(s.clone(), false);
            stack.push((s, true));
            for mut t in out {
                t.at.sort();
                stack.push((t, false));
            }
        }
        Ok(())
    }
}

fn trail(stack: &[(State, bool)], s: State) -> Vec<State> {
    stack.iter().filter(|x| x.1).map(|x| x.0.clone()).chain([s]).collect()
}

/// The first worker starts the others
fn start(workers: usize) -> Vec<(At, u8)> {
    let mut at = vec![(NotYet, 0); workers];
    at[workers - 1].0 = if workers == 1 { Take } else { Spawn(2) };
    at.sort();
    at
}

#[derive(Clone, Copy, Debug)]
struct Case<'k> {
    workers: usize,
    /// F a full block, t a tiny one, W a full one that is not for the lanes
    kinds: &'k str,
    window: usize,
    rule: usize,
    needs: u8,
    faults: u8,
    refusals: bool,
}

fn run(c: &Case<'_>, fault: Fault, seen: &mut Seen) -> Result<(), (Bad, Vec<State>)> {
    let n = c.kinds.len();
    let mut bit = 32;
    let bits: Vec<u64> = c.kinds.bytes().map(|k| { bit += if k == b't' { 400 } else { 1 << 20 }; bit - if k == b't' { 400 } else { 1 << 20 } }).collect();
    let wide: Vec<u64> = c.kinds.bytes().zip(&bits).filter(|x| x.0 == b'W').map(|x| *x.1).collect();
    let claims = Claims::new(&bits, bit, true, |b| wide.contains(&b));
    let pool = Pool { claims: &claims, n, window: c.window, workers: c.rule, refusals: c.refusals, fault };
    let from = State {
        next: 0,
        front: 0,
        planned: vec![0; n],
        finished: vec![0; n],
        pending: vec![false; n],
        free: 0,
        small: 0,
        made: 0,
        read: BTreeMap::new(),
        syms: 0,
        syms_made: 0,
        failed: false,
        need: false,
        fits: false,
        needs: c.needs,
        faults: c.faults,
        at: start(c.workers),
    };
    pool.all(from, seen)
}

/// All words of `n` letters of `of`
fn words(of: &str, n: usize) -> Vec<String> {
    (0..n).fold(vec![String::new()], |v, _| v.iter().flat_map(|w| of.chars().map(move |c| format!("{w}{c}"))).collect())
}

fn main() {
    let big = std::env::args().any(|a| a == "--more");
    let mut sets: Vec<(&str, Vec<String>, Case<'_>)> = Vec::new();
    let case = |workers, window, rule, needs, faults, refusals| Case { workers, kinds: "", window, rule, needs, faults, refusals };
    let upto = |of, n| (1..=n).flat_map(|k| words(of, k)).collect::<Vec<_>>();
    let some = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    // the pool's own window is 4 a worker; a smaller one is full with fewer blocks
    sets.push(("one worker, all files of up to 6", upto("FtW", 6), case(1, 4, 1, 2, 1, true)));
    for window in [1, 2, 3, 8] {
        sets.push(("two workers, all files of up to 5", upto("Ft", 5), case(2, window, 1, 1, 1, false)));
    }
    sets.push(("two workers, refusals", some(&["FF", "FtF", "FFFF", "FtFtF", "WFFF"]), case(2, 3, 1, 1, 1, true)));
    sets.push(("two workers, the pool's window and rule", some(&["FFFFFFF", "FFFtFFFF", "FtFFFFFF"]), case(2, 8, 2, 1, 1, false)));
    sets.push(("two workers, three epochs", some(&["FFFFF", "FtFtFF"]), case(2, 3, 1, 3, 0, false)));
    sets.push(("two workers, eight blocks", some(&["FFFFFFFF"]), case(2, 8, 1, 0, 0, false)));
    for window in [2, 3, 4, 12] {
        sets.push(("three workers", some(&["FFFF", "FtFF", "FFtF", "FFFFF", "FtFtF", "tFFFF"]), case(3, window, 1, 1, 1, false)));
    }
    sets.push(("three workers, six blocks", some(&["FFFFFF"]), case(3, 4, 1, 1, 0, false)));
    if big {
        sets.push(("three workers, seven blocks", some(&["FFFFFFF", "FtFFtFF"]), case(3, 5, 1, 1, 0, false)));
        sets.push(("three workers, the pool's rule", some(&["FFFFFFFF"]), case(3, 12, 3, 0, 0, false)));
        sets.push(("four workers", some(&["FFFF", "FFFFF", "FtFF", "FFFFFF"]), case(4, 4, 1, 1, 0, false)));
        sets.push(("four workers, one fault", some(&["FFFF"]), case(4, 3, 1, 1, 1, false)));
    }
    println!("{:44}{:>6}{:>12}{:>8}{:>8} | takes of a read block: by a sleeper, at a need, window full | most read, syms", "the sound pool", "cases", "states", "ends", "failed");
    let mut bad = 0i32;
    for (name, files, c) in &sets {
        let mut seen = Seen::default();
        for kinds in files {
            let c = Case { kinds, ..*c };
            if let Err((why, how)) = run(&c, Sound, &mut seen) {
                bad += 1;
                println!("BAD {name}: {c:?}: {why}");
                for s in how.iter().rev().take(12).rev() {
                    println!("    {:?} read {:?} next {} front {} need {} failed {}", s.at, s.read, s.next, s.front, s.need, s.failed);
                }
                break;
            }
        }
        let head = format!("{name} (window {})", c.window);
        println!("{head:44}{:6}{:12}{:8}{:8} | {:9} {:9} {:9} | {} {}", files.len(), seen.states, seen.ends, seen.failed, seen.by_sleeper, seen.at_need, seen.past_window, seen.most_read, seen.most_syms);
    }
    println!("\nplanted");
    for fault in PLANTED.into_iter().chain(NEEDLESS) {
        let wanted = !NEEDLESS.contains(&fault);
        let mut seen = Seen::default();
        let found = sets.iter().find_map(|(name, files, c)| {
            files.iter().find_map(|kinds| {
                let c = Case { kinds, ..*c };
                run(&c, fault, &mut seen).err().map(|(why, how)| (name, kinds, c.window, why, how.len()))
            })
        });
        match found {
            Some((name, kinds, window, why, steps)) => {
                bad += i32::from(!wanted);
                println!("{:28}seen: {why} ({name}, {kinds}, window {window}, {steps} steps)", format!("{fault:?}"));
            }
            None => {
                bad += i32::from(wanted);
                println!("{:28}{} in {} states", format!("{fault:?}"), if wanted { "NOT SEEN" } else { "does no harm" }, seen.states);
            }
        }
    }
    std::process::exit(i32::from(bad > 0));
}
