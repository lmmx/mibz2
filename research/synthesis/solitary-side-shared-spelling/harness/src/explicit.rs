#![forbid(unsafe_code)]

use std::collections::{HashMap, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Schedule {
    Fifo,
    Lifo,
    Random(u64),
    LeftOnly,
    RightOnly,
    Alternating,
}

#[derive(Clone, Copy, Debug)]
pub struct Run {
    pub sym: u8,
    pub start: usize,
    pub len: usize,
}

pub fn maximal_runs_from_ll(ll: &[u8]) -> Vec<Run> {
    let mut runs = Vec::new();
    let mut i = 0;
    while i < ll.len() {
        let c = ll[i];
        let mut j = i + 1;
        while j < ll.len() && ll[j] == c {
            j += 1;
        }
        runs.push(Run {
            sym: c,
            start: i,
            len: j - i,
        });
        i = j;
    }
    runs
}

pub fn maximal_runs_from_recs(recs: &[u16]) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::with_capacity(recs.len());
    let mut pos = 0usize;
    for &rec in recs {
        let sym = (rec >> 8) as u8;
        let len = (rec & 0xFF) as usize;
        if let Some(last) = runs.last_mut() {
            if last.sym == sym {
                last.len += len;
                pos += len;
                continue;
            }
        }
        runs.push(Run {
            sym,
            start: pos,
            len,
        });
        pos += len;
    }
    runs
}

#[derive(Clone, Copy, Debug)]
struct Edge {
    a: [usize; 2],
    w: usize,
    word: u32,
}

#[derive(Clone, Copy, Debug)]
struct Border {
    left: i32,
    right: i32,
}

impl Border {
    fn empty() -> Self {
        Self {
            left: -1,
            right: -1,
        }
    }
    fn present(self) -> bool {
        self.left != -1 || self.right != -1
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SlpRule {
    pub left: u32,
    pub right: u32,
    pub len: u32,
}

pub struct SlpBook {
    pub rules: Vec<SlpRule>, // index r >= 256 stored at r - 256
}

impl SlpBook {
    pub fn new() -> Self {
        Self { rules: Vec::new() }
    }
    #[inline]
    pub fn len(&self, id: u32) -> usize {
        if id < 256 {
            1
        } else {
            self.rules[(id - 256) as usize].len as usize
        }
    }
    #[inline]
    pub fn pair(&mut self, left: u32, right: u32) -> u32 {
        let len = (self.len(left) + self.len(right)) as u32;
        let id = 256 + self.rules.len() as u32;
        self.rules.push(SlpRule { left, right, len });
        id
    }
    pub fn eval_raw(&self, root: u32, out: &mut Vec<u8>) -> (u64, u64) {
        let mut stack = vec![root];
        let mut rule_calls = 0u64;
        let mut lit_writes = 0u64;
        while let Some(id) = stack.pop() {
            if id < 256 {
                out.push(id as u8);
                lit_writes += 1;
            } else {
                rule_calls += 1;
                let r = self.rules[(id - 256) as usize];
                stack.push(r.right);
                stack.push(r.left);
            }
        }
        (rule_calls, lit_writes)
    }

    pub fn eval_shared(&self, root: u32, out: &mut Vec<u8>) -> SharedSlpEvalStats {
        let mut first_pos: HashMap<u32, usize> = HashMap::new();
        let mut st = SharedSlpEvalStats::default();
        enum Frame {
            Enter(u32),
            Record(u32, usize),
        }
        let mut stack = vec![Frame::Enter(root)];
        while let Some(frame) = stack.pop() {
            match frame {
                Frame::Record(id, start) => {
                    first_pos.insert(id, start);
                }
                Frame::Enter(id) => {
                    if id < 256 {
                        out.push(id as u8);
                        st.lit_writes += 1;
                    } else if let Some(&src) = first_pos.get(&id) {
                        let len = self.len(id);
                        st.copy_cmds += 1;
                        st.copy_bytes += len as u64;
                        let dst = out.len();
                        out.resize(dst + len, 0);
                        out.copy_within(src..src + len, dst);
                    } else {
                        st.reachable_rules += 1;
                        st.rule_expansions += 1;
                        let start = out.len();
                        let r = self.rules[(id - 256) as usize];
                        stack.push(Frame::Record(id, start));
                        stack.push(Frame::Enter(r.right));
                        stack.push(Frame::Enter(r.left));
                    }
                }
            }
        }
        st
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SharedSlpEvalStats {
    pub reachable_rules: u64,
    pub rule_expansions: u64,
    pub copy_cmds: u64,
    pub copy_bytes: u64,
    pub lit_writes: u64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ExplicitStats {
    pub initial_arcs: u64,
    pub peel_removals: u64,
    pub peel_by: [u64; 2],
    pub peel_units: u64,
    pub peel_products: u64,
    pub peel_max_moved: u64,
    pub post_peel_arcs: u64,
    pub post_peel_slots: u64,
    pub finish_splits: u64,
    pub finish_removals: u64,
    pub finish_products: u64,
    pub total_products: u64,
    pub eval_raw_rule_calls: u64,
    pub eval_raw_lit_writes: u64,
    pub eval_shared: SharedSlpEvalStats,
}

/// Geometry signature after saturation for order-independence parity checks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResidualSig {
    pub live_arcs: usize,
    pub live_slots: usize,
    pub cycle_sig: Vec<(usize, usize, bool, bool)>,
}

struct Rng64(u64);
impl Rng64 {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

pub struct ExplicitEngine {
    n: usize,
    e: Vec<Edge>,
    b: [Vec<Border>; 2],
    q: VecDeque<usize>,
    q_side: [VecDeque<usize>; 2],
    book: SlpBook,
    mark: usize,
    phase: usize,
    live: usize,
    closed: bool,
    pub stats: ExplicitStats,
}

impl ExplicitEngine {
    pub fn new(runs: &[Run], n: usize, primary: usize) -> Self {
        let mut counts = [0usize; 256];
        for r in runs {
            counts[r.sym as usize] += r.len;
        }
        let mut starts = [0usize; 256];
        let mut acc = 0usize;
        for c in 0..256 {
            starts[c] = acc;
            acc += counts[c];
        }
        assert_eq!(acc, n);

        let mut eng = Self {
            n,
            e: Vec::with_capacity(runs.len() + 2),
            b: [vec![Border::empty(); n + 1], vec![Border::empty(); n + 1]],
            q: VecDeque::new(),
            q_side: [VecDeque::new(), VecDeque::new()],
            book: SlpBook::new(),
            mark: usize::MAX,
            phase: 1,
            live: 0,
            closed: false,
            stats: ExplicitStats::default(),
        };

        for r in runs {
            let f = starts[r.sym as usize];
            let l = r.start;
            let w = r.len;
            starts[r.sym as usize] += w;
            let t = r.sym as u32;
            if primary >= l && primary < l + w {
                let p = primary - l;
                eng.add_edge(f, l, p, t);
                eng.mark = eng.e.len();
                eng.add_edge(f + p, l + p, 1, t);
                eng.add_edge(f + p + 1, l + p + 1, w - p - 1, t);
            } else {
                eng.add_edge(f, l, w, t);
            }
        }
        assert_ne!(eng.mark, usize::MAX);
        eng.stats.initial_arcs = eng.live as u64;
        for i in 0..eng.e.len() {
            for s in 0..2 {
                eng.offer(i, s);
            }
        }
        eng
    }

    fn add_edge(&mut self, f: usize, l: usize, w: usize, word: u32) {
        if w == 0 {
            return;
        }
        let i = self.e.len();
        self.e.push(Edge { a: [f, l], w, word });
        for s in 0..2 {
            let x = self.e[i].a[s];
            self.b[s][x].right = i as i32;
            self.b[s][x + w].left = i as i32;
        }
        self.live += 1;
    }

    #[inline]
    fn can(&self, i: usize, s: usize) -> bool {
        if i >= self.e.len() || i == self.mark || self.e[i].w == 0 {
            return false;
        }
        let x = self.e[i].a[s];
        self.b[1 - s][x].present() && self.b[1 - s][x + self.e[i].w].present()
    }

    #[inline]
    fn offer(&mut self, i: usize, s: usize) {
        if self.can(i, s) {
            let item = 2 * i + s;
            self.q.push_back(item);
            self.q_side[s].push_back(item);
        }
    }

    fn pop_next(
        &mut self,
        sched: Schedule,
        rng: &mut Rng64,
        alt_turn: &mut usize,
    ) -> Option<(usize, usize)> {
        match sched {
            Schedule::Fifo => self.q.pop_front().map(|u| (u / 2, u & 1)),
            Schedule::Lifo => self.q.pop_back().map(|u| (u / 2, u & 1)),
            Schedule::Random(_) => {
                if self.q.is_empty() {
                    return None;
                }
                let idx = (rng.next() as usize) % self.q.len();
                let u = self.q.swap_remove_back(idx).unwrap();
                Some((u / 2, u & 1))
            }
            Schedule::LeftOnly => {
                while let Some(u) = self.q_side[0].pop_front() {
                    if self.can(u / 2, 0) {
                        return Some((u / 2, 0));
                    }
                }
                while let Some(u) = self.q_side[1].pop_front() {
                    if self.can(u / 2, 1) {
                        return Some((u / 2, 1));
                    }
                }
                None
            }
            Schedule::RightOnly => {
                while let Some(u) = self.q_side[1].pop_front() {
                    if self.can(u / 2, 1) {
                        return Some((u / 2, 1));
                    }
                }
                while let Some(u) = self.q_side[0].pop_front() {
                    if self.can(u / 2, 0) {
                        return Some((u / 2, 0));
                    }
                }
                None
            }
            Schedule::Alternating => {
                for step in 0..2 {
                    let s = (*alt_turn + step) & 1;
                    while let Some(u) = self.q_side[s].pop_front() {
                        if self.can(u / 2, s) {
                            *alt_turn = 1 - s;
                            return Some((u / 2, s));
                        }
                    }
                }
                None
            }
        }
    }

    fn erase(&mut self, i: usize, s: usize, in_finish: bool) {
        let t = 1 - s;
        let l = self.e[i].a[s];
        let r = self.e[i].a[t];
        let w = self.e[i].w;
        if l == r {
            self.closed = true;
            return;
        }
        debug_assert!(l + w <= r || r + w <= l);
        let word = self.e[i].word;
        self.e[i].w = 0;
        self.live -= 1;

        if in_finish {
            self.stats.finish_removals += 1;
        } else {
            self.stats.peel_removals += 1;
            self.stats.peel_by[s] += 1;
            if w == 1 {
                self.stats.peel_units += 1;
            }
        }

        let mut d = 0usize;
        let mut count = 0u64;
        while d < w {
            let j = self.b[t][l + d].right as usize;
            debug_assert!(self.e[j].w > 0 && j != i && self.e[j].a[t] == l + d);
            let k = self.e[j].w;
            count += 1;
            self.e[j].a[t] = r + d;
            self.e[j].word = if s == 1 {
                self.book.pair(word, self.e[j].word)
            } else {
                self.book.pair(self.e[j].word, word)
            };
            if s == 1 && j == self.mark {
                self.phase += self.book.len(word);
            }
            self.b[t][r + d].right = j as i32;
            self.b[t][r + d + k].left = j as i32;
            if d > 0 && self.b[s][r + d].present() {
                let c = self.b[s][r + d];
                if c.left >= 0 {
                    self.offer(c.left as usize, s);
                }
                if c.right >= 0 {
                    self.offer(c.right as usize, s);
                }
            }
            self.offer(j, t);
            d += k;
        }
        debug_assert_eq!(d, w);
        if in_finish {
            self.stats.finish_products += count;
        } else {
            self.stats.peel_products += count;
            if count > self.stats.peel_max_moved {
                self.stats.peel_max_moved = count;
            }
        }
        self.stats.total_products += count;
    }

    pub fn peel(&mut self, sched: Schedule) -> bool {
        let seed = match sched {
            Schedule::Random(s) => s.max(1),
            _ => 1,
        };
        let mut rng = Rng64(seed);
        let mut alt_turn = 0usize;
        while let Some((i, s)) = self.pop_next(sched, &mut rng, &mut alt_turn) {
            if !self.can(i, s) {
                continue;
            }
            self.erase(i, s, false);
            if self.closed {
                return false;
            }
        }
        let mut slots = 0u64;
        let mut links = 0u64;
        for edge in &self.e {
            if edge.w > 0 {
                slots += edge.w as u64;
                links += 1;
            }
        }
        debug_assert_eq!(links as usize, self.live);
        self.stats.post_peel_arcs = links;
        self.stats.post_peel_slots = slots;
        true
    }

    pub fn residual_signature(&self) -> ResidualSig {
        let mut at = vec![usize::MAX; self.n];
        for (i, x) in self.e.iter().enumerate() {
            for j in 0..x.w {
                at[x.a[0] + j] = i;
            }
        }
        let mut sig = Vec::new();
        let mut next = self.mark;
        let mut k = 0usize;
        for step in 0..self.stats.post_peel_slots as usize {
            let i = next;
            if step > 0 {
                assert_ne!(i, self.mark);
            }
            let x = self.e[i];
            sig.push((
                x.w,
                k,
                self.b[1][x.a[0]].present(),
                self.b[0][x.a[1]].present(),
            ));
            let l = x.a[1] + k;
            next = at[l];
            k = l - self.e[next].a[0];
        }
        assert_eq!(next, self.mark);
        assert_eq!(k, 0);
        ResidualSig {
            live_arcs: self.live,
            live_slots: self.stats.post_peel_slots as usize,
            cycle_sig: sig,
        }
    }

    fn split_edge(&mut self, i: usize, k: usize) -> usize {
        self.stats.finish_splits += 1;
        let j = self.e.len();
        let mut v = self.e[i];
        let w = v.w;
        debug_assert!(k > 0 && k < w);
        self.e[i].w = k;
        v.w -= k;
        self.live += 1;
        for s in 0..2 {
            let l = v.a[s];
            v.a[s] += k;
            debug_assert!(!self.b[s][l + k].present());
            self.b[s][l + k] = Border {
                left: i as i32,
                right: j as i32,
            };
            self.b[s][l + w].left = j as i32;
        }
        self.e.push(v);
        for s in 0..2 {
            let x = self.e[i].a[s];
            self.offer(i, s);
            self.offer(j, s);
            if self.b[1 - s][x + k].present() {
                let t = self.b[1 - s][x + k];
                if t.left >= 0 {
                    self.offer(t.left as usize, 1 - s);
                }
                if t.right >= 0 {
                    self.offer(t.right as usize, 1 - s);
                }
            }
        }
        j
    }

    /// Finish using the greatest-smaller-width policy (how=2 in finish.hpp).
    pub fn finish(&mut self) -> bool {
        let mut live_list: Vec<usize> = (0..self.e.len()).filter(|&i| self.e[i].w > 0).collect();
        let mut rng = Rng64(1);
        let mut alt_turn = 0usize;
        while self.live > 1 {
            // Compact live_list occasionally to avoid O(R^2) scans
            live_list.retain(|&i| self.e[i].w > 0);
            let mut best: Option<(usize, usize, usize)> = None; // (edge_to_split, cut_k, score)
            for &i in &live_list {
                for s in 0..2 {
                    let l = self.e[i].a[s];
                    if !self.b[1 - s][l].present() {
                        continue;
                    }
                    let j = self.b[1 - s][l].right as usize;
                    if i == j {
                        return false;
                    }
                    let u = self.e[i].w;
                    let v = self.e[j].w;
                    if u == v {
                        return false;
                    }
                    let sc = u.min(v);
                    if best.is_none() || sc > best.unwrap().2 {
                        let target = if u > v { i } else { j };
                        best = Some((target, sc, sc));
                    }
                }
            }
            let Some((target, k, _)) = best else {
                return false;
            };
            let new_j = self.split_edge(target, k);
            live_list.push(new_j);
            while let Some((i, s)) = self.pop_next(Schedule::Lifo, &mut rng, &mut alt_turn) {
                if !self.can(i, s) {
                    continue;
                }
                self.erase(i, s, true);
                if self.closed {
                    return false;
                }
            }
        }
        assert_eq!(self.e[self.mark].w, 1);
        assert_eq!(self.book.len(self.e[self.mark].word), self.n);
        true
    }

    pub fn emit_and_score(&mut self) -> Vec<u8> {
        let root = self.e[self.mark].word;
        let mut raw_out = Vec::with_capacity(self.n);
        let (rc, lw) = self.book.eval_raw(root, &mut raw_out);
        self.stats.eval_raw_rule_calls = rc;
        self.stats.eval_raw_lit_writes = lw;
        assert_eq!(raw_out.len(), self.n);

        let mut shared_out = Vec::with_capacity(self.n);
        self.stats.eval_shared = self.book.eval_shared(root, &mut shared_out);
        assert_eq!(shared_out, raw_out);

        let rot = self.phase % self.n;
        raw_out.rotate_left(rot);
        raw_out
    }
}
