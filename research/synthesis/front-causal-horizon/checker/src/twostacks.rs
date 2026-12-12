//! Pure safe-Rust port of the two-weighted-stacks inverse BWT construction
//! (`research/foundations/two-stacks/stacks.hpp`, 326bdb12), extended with:
//! 1. General base-atom labels (single byte `c`, pure `c0^d`, or `c0^d . c`) so Arm C
//!    (`E(c_0)` online contraction) runs through the identical contraction engine.
//! 2. Direct Round-0 streaming intake (`Round0Builder`) that consumes `Y_{c_0}` online
//!    during MTF/RLE2 before EOB and sweeps remaining per-letter bucket tapes `Y_c` directly
//!    at EOB without ever materialising `g.X`, global `g.Y`, or `Y_{c_0}`.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wire {
    pub u: i32,     // >= 0 vertex id, or bitwise complement ~terminal_idx
    pub v: i32,     // >= 0 vertex id, or bitwise complement ~terminal_idx
    pub w: i32,     // positive width
    pub label: i32, // 0 = empty (allowed only on external outputs v < 0), > 0 = Book id
}

#[derive(Clone, Debug)]
pub struct Graph {
    pub v_count: i32,
    pub a: Vec<Wire>,
    pub x: Vec<i32>,
    pub y: Vec<i32>,
}

impl Graph {
    pub fn new(v_count: i32) -> Self {
        Self {
            v_count,
            a: Vec::new(),
            x: Vec::new(),
            y: Vec::new(),
        }
    }

    pub fn add(&mut self, u: i32, v: i32, w: i32, label: i32) -> i32 {
        assert!(w > 0 && (u >= 0 || v >= 0));
        assert!(v < 0 || label > 0);
        let j = self.a.len() as i32;
        self.a.push(Wire { u, v, w, label });
        j
    }

    pub fn verify(&self) -> i32 {
        let vc = self.v_count as usize;
        let mut w_out = vec![0i32; vc];
        let mut w_in = vec![0i32; vc];
        let mut a1 = vec![0i32; self.a.len()];
        let mut b1 = vec![0i32; self.a.len()];
        let mut last = -1i32;
        for &i in &self.x {
            let e = self.a[i as usize];
            assert!(e.u >= 0 && e.u < self.v_count && e.u >= last);
            last = e.u;
            w_out[e.u as usize] += e.w;
            a1[i as usize] += 1;
        }
        last = -1;
        for &i in &self.y {
            let e = self.a[i as usize];
            assert!(e.v >= 0 && e.v < self.v_count && e.v >= last);
            last = e.v;
            w_in[e.v as usize] += e.w;
            b1[i as usize] += 1;
        }
        for (i, e) in self.a.iter().enumerate() {
            assert!(e.w > 0);
            assert_eq!(a1[i], i32::from(e.u >= 0));
            assert_eq!(b1[i], i32::from(e.v >= 0));
            assert!(a1[i] + b1[i] > 0);
        }
        assert_eq!(w_out, w_in);
        let mut total = 0i32;
        for &t in &w_out {
            assert!(t > 0);
            total += t;
        }
        total
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Report {
    pub w: i32,
    pub label: i32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Tag {
    pub word: i32,
    pub next: i32,
    pub prev: i32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Path {
    pub start: i32,
    pub count: i32,
    pub len: i32,
}

#[derive(Clone, Copy, Debug)]
pub enum RuleKind {
    Empty,
    Byte(u8),
    /// Pure `c0^count` (used on external output of Arm C when `p < N_0`).
    RepeatByte {
        c0: u8,
        count: i32,
    },
    /// `c0^count` followed by a single byte `tail` (used on contracted wires of Arm C).
    PrefixByte {
        c0: u8,
        count: i32,
        tail: u8,
    },
    /// Path grammar rule: `down` along `next`, then `up` in reverse along `prev`.
    PathRule {
        down: Path,
        up: Path,
    },
}

#[derive(Clone, Debug)]
pub struct Book {
    pub a: Vec<Tag>,
    pub r: Vec<RuleKind>,
    pub base_rules: usize,
}

impl Book {
    pub fn new() -> Self {
        let mut r = Vec::with_capacity(257);
        r.push(RuleKind::Empty);
        for b in 0u8..=255u8 {
            r.push(RuleKind::Byte(b));
        }
        Self {
            a: Vec::new(),
            r,
            base_rules: 257,
        }
    }

    pub fn add_repeat_byte(&mut self, c0: u8, count: i32) -> i32 {
        assert!(count > 0);
        if count == 1 {
            return i32::from(c0) + 1;
        }
        let id = self.r.len() as i32;
        self.r.push(RuleKind::RepeatByte { c0, count });
        self.base_rules = self.r.len();
        id
    }

    pub fn add_prefix_byte(&mut self, c0: u8, count: i32, tail: u8) -> i32 {
        assert!(count >= 0);
        if count == 0 {
            return i32::from(tail) + 1;
        }
        let id = self.r.len() as i32;
        self.r.push(RuleKind::PrefixByte { c0, count, tail });
        self.base_rules = self.r.len();
        id
    }

    #[inline]
    pub fn length(&self, j: i32) -> i32 {
        match self.r[j as usize] {
            RuleKind::Empty => 0,
            RuleKind::Byte(_) => 1,
            RuleKind::RepeatByte { count, .. } => count,
            RuleKind::PrefixByte { count, .. } => count + 1,
            RuleKind::PathRule { down, up } => down.len + up.len,
        }
    }

    pub fn name(&mut self, down: Path, up: Path) -> i32 {
        assert!(down.count > 0 && down.len > 0 && up.count >= 0 && up.len >= 0);
        if down.count == 1 && up.count == 0 {
            let w = self.a[down.start as usize].word;
            assert_eq!(self.length(w), down.len);
            return w;
        }
        let j = self.r.len() as i32;
        self.r.push(RuleKind::PathRule { down, up });
        j
    }

    /// Iterative expansion (avoids stack overflow on deep grammar trees).
    pub fn expand(&self, id: i32) -> Vec<u8> {
        let total = self.length(id) as usize;
        let mut out = vec![0u8; total];
        let mut stack: Vec<(i32, usize)> = Vec::with_capacity(64);
        stack.push((id, 0));
        while let Some((rule_id, offset)) = stack.pop() {
            match self.r[rule_id as usize] {
                RuleKind::Empty => {}
                RuleKind::Byte(b) => {
                    out[offset] = b;
                }
                RuleKind::RepeatByte { c0, count } => {
                    let c = count as usize;
                    out[offset..offset + c].fill(c0);
                }
                RuleKind::PrefixByte { c0, count, tail } => {
                    let c = count as usize;
                    out[offset..offset + c].fill(c0);
                    out[offset + c] = tail;
                }
                RuleKind::PathRule { mut down, mut up } => {
                    let mut x = offset;
                    let mut y = offset + (down.len + up.len) as usize;
                    // Push up-path (reverse order) first or directly compute offsets;
                    // order on stack does not matter because target slices are disjoint.
                    for _ in 0..up.count {
                        let z = self.a[up.start as usize];
                        let wl = self.length(z.word) as usize;
                        y -= wl;
                        stack.push((z.word, y));
                        up.start = z.prev;
                    }
                    for _ in 0..down.count {
                        let z = self.a[down.start as usize];
                        let wl = self.length(z.word) as usize;
                        stack.push((z.word, x));
                        x += wl;
                        down.start = z.next;
                    }
                    assert_eq!(x, y);
                }
            }
        }
        out
    }

    pub fn transfer_rule_count(&self) -> usize {
        self.r.len().saturating_sub(self.base_rules)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub levels: u64,
    pub wires: u64,
    pub vertices: u64,
    pub contacts: u64,
    pub contacts_r0: u64,
    pub f_contacts_r0: u64,
    pub b_contacts_r0: u64,
    pub bad: u64,
    pub seeds: u64,
    pub legs: u64,
    pub turns: u64,
    pub closed: u64,
    pub transfers: u64,
    pub pass: u64,
    pub transfer_rules: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    pub to: i32,
    pub w: i32,
    pub first: i32,
    pub sibling: i32,
    pub depth: i32,
    pub sum: i32,
    pub born: i32,
    pub end: i32,
    pub head: i32,
    pub tail: i32,
}

impl Default for State {
    fn default() -> Self {
        Self {
            to: -1,
            w: 0,
            first: -1,
            sibling: -1,
            depth: 0,
            sum: 0,
            born: -1,
            end: -1,
            head: -1,
            tail: -1,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Leg {
    born: i32,
    x: i32,
    w: i32,
    steps: i32,
    len: i32,
    bybirth: i32,
    bymeet: i32,
    lo: i32,
    hi: i32,
}

#[derive(Clone, Copy, Debug)]
struct Part {
    birth: i32,
    x: i32,
    w: i32,
}

#[derive(Clone, Copy, Debug)]
struct Hole {
    meet: i32,
    prior: i32,
    w: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stops {
    pub seed: i32,
    pub meet: i32,
    pub id: i32,
}

pub struct Stream {
    pub reverse: bool,
    pub a: Vec<State>,
    b: Vec<Leg>,
    stack: Vec<Part>,
    late: Vec<Hole>,
    seen: Vec<u8>,
}

impl Stream {
    pub fn new(n: usize, reverse: bool) -> Self {
        Self {
            reverse,
            a: vec![State::default(); n],
            b: Vec::new(),
            stack: Vec::new(),
            late: Vec::new(),
            seen: vec![0u8; n],
        }
    }

    pub fn ensure_len(&mut self, n: usize) {
        if self.a.len() < n {
            self.a.resize(n, State::default());
            self.seen.resize(n, 0);
        }
    }

    #[inline]
    pub fn add(&mut self, i: i32, j: i32, w: i32) {
        let iu = i as usize;
        let ju = j as usize;
        assert!(self.a[iu].to < 0 && w > 0);
        self.a[iu].to = j;
        self.a[iu].w = w;
        self.a[iu].sibling = self.a[ju].first;
        self.a[ju].first = i;
    }

    #[inline]
    fn weight(&self, wires: &[Wire], book: &Book, j: i32) -> i32 {
        book.length(wires[j as usize].label)
    }

    #[inline]
    fn opens(&self, wires: &[Wire], stop: &[Stops], j: i32) -> i32 {
        let e = wires[j as usize];
        let ext = if self.reverse { e.v < 0 } else { e.u < 0 };
        if ext {
            e.w
        } else {
            stop[j as usize].seed
        }
    }

    fn origin(&mut self, i: i32) {
        let born = self.b[i as usize].born as usize;
        let end = self.a[born].end;
        if end < 0 {
            self.a[born].born = i;
        } else {
            assert_eq!(
                self.b[end as usize].x + self.b[end as usize].w,
                self.b[i as usize].x
            );
            self.b[end as usize].bybirth = i;
        }
        self.a[born].end = i;
    }

    fn make(
        &mut self,
        wires: &[Wire],
        stop: &[Stops],
        from: i32,
        m: i32,
        x: i32,
        w: i32,
        extra: i32,
        cost: i32,
    ) -> i32 {
        let i = self.b.len() as i32;
        let d = self.a[from as usize].depth - self.a[m as usize].depth + extra;
        let len = self.a[from as usize].sum - self.a[m as usize].sum + cost;
        assert!(d >= 0 && len >= 0 && w > 0 && x >= 0 && x + w <= self.opens(wires, stop, from));
        self.b.push(Leg {
            born: from,
            x,
            w,
            steps: d,
            len,
            bybirth: -1,
            bymeet: -1,
            lo: -1,
            hi: -1,
        });
        i
    }

    fn push(&mut self, wires: &[Wire], stop: &[Stops], j: i32, depth: i32, sum: i32) {
        let ju = j as usize;
        assert_ne!(self.seen[ju], 2);
        self.seen[ju] = 2;
        self.a[ju].depth = depth;
        self.a[ju].sum = sum;
        let w = self.opens(wires, stop, j);
        if w > 0 {
            self.stack.push(Part { birth: j, x: 0, w });
        }
    }

    fn close(&mut self, wires: &[Wire], stop: &[Stops], m: i32) {
        let mut d = stop[m as usize].meet;
        while d > 0 {
            let mut t = self.stack.pop().expect("balanced parenthesis stack");
            let w = d.min(t.w);
            if t.birth < 0 {
                let prior = self.a[m as usize].tail;
                self.late.push(Hole { meet: m, prior, w });
            } else {
                let i = self.make(wires, stop, t.birth, m, t.x, w, 0, 0);
                let tail = self.a[m as usize].tail;
                if tail < 0 {
                    self.a[m as usize].head = i;
                } else {
                    self.b[tail as usize].bymeet = i;
                }
                self.a[m as usize].tail = i;
                self.origin(i);
            }
            t.x += w;
            t.w -= w;
            d -= w;
            if t.w > 0 {
                self.stack.push(t);
            }
        }
    }

    fn tree(
        &mut self,
        wires: &[Wire],
        book: &Book,
        stop: &[Stops],
        s: &mut Stats,
        root: i32,
        cycle: bool,
    ) {
        assert!(self.stack.is_empty());
        self.late.clear();
        let mut parent = root;
        let mut child = self.a[root as usize].first;
        self.push(wires, stop, root, 0, 0);
        loop {
            if child >= 0 {
                if child == root {
                    assert!(cycle);
                    let rw = self.a[root as usize].w;
                    self.stack.push(Part {
                        birth: -1,
                        x: 0,
                        w: rw,
                    });
                    child = self.a[child as usize].sibling;
                } else {
                    let pd = self.a[parent as usize].depth;
                    let ps = self.a[parent as usize].sum;
                    let cw = self.weight(wires, book, child);
                    self.push(wires, stop, child, pd + 1, ps + cw);
                    parent = child;
                    child = self.a[parent as usize].first;
                }
            } else {
                self.close(wires, stop, parent);
                if parent == root {
                    break;
                }
                child = self.a[parent as usize].sibling;
                parent = self.a[parent as usize].to;
            }
        }
        if !cycle {
            assert!(self.late.is_empty() && self.stack.is_empty());
            return;
        }
        let cap_n = self.a[root as usize].w;
        let q: i32 = self.late.iter().map(|v| v.w).sum();
        assert!(q <= cap_n);
        if q == 0 {
            assert!(self.stack.len() == 1 && self.stack[0].birth < 0 && self.stack[0].w == cap_n);
            s.closed += 1;
            self.stack.clear();
            return;
        }
        let rto = self.a[root as usize].to as usize;
        let period = 1 + self.a[rto].depth;
        let sum = self.weight(wires, book, root) + self.a[rto].sum;
        let mut idx = self.stack.len() as i32 - 1;
        let mut zero = 0i32;
        if q < cap_n {
            assert!(self.stack[idx as usize].birth < 0 && self.stack[idx as usize].w == cap_n - q);
            idx -= 1;
        }
        let first = idx;
        let i0 = self.b.len();
        let cut = cap_n % q;
        let mut i1 = i0;
        let mut t = 0i32;
        let late = std::mem::take(&mut self.late);
        for mut h in late {
            let after = if h.prior < 0 {
                self.a[h.meet as usize].head
            } else {
                self.b[h.prior as usize].bymeet
            };
            let mut prior = h.prior;
            while h.w > 0 {
                let k = (cap_n - 1 - t) / q;
                let pos = t + k * q - (cap_n - q);
                assert!(pos >= 0 && pos < q);
                if pos < zero {
                    idx = first;
                    zero = 0;
                }
                while pos >= zero + self.stack[idx as usize].w {
                    zero += self.stack[idx as usize].w;
                    idx -= 1;
                    assert!(idx >= 0);
                }
                let z = self.stack[idx as usize];
                assert!(z.birth >= 0);
                let w = h.w.min(zero + z.w - pos);
                let i = self.make(
                    wires,
                    stop,
                    z.birth,
                    h.meet,
                    z.x + pos - zero,
                    w,
                    (k + 1) * period,
                    (k + 1) * sum,
                );
                if prior < 0 {
                    self.a[h.meet as usize].head = i;
                } else {
                    self.b[prior as usize].bymeet = i;
                }
                self.b[i as usize].bymeet = after;
                prior = i;
                t += w;
                h.w -= w;
                if t == cut {
                    i1 = self.b.len();
                }
            }
        }
        assert_eq!(t, q);
        let blen = self.b.len();
        for i in i1..blen {
            self.origin(i as i32);
        }
        for i in i0..i1 {
            self.origin(i as i32);
        }
        self.stack.clear();
    }

    pub fn solve(&mut self, wires: &[Wire], book: &Book, stop: &[Stops], s: &mut Stats) {
        let n = self.a.len();
        for i in 0..n {
            if self.a[i].to < 0 {
                self.tree(wires, book, stop, s, i as i32, false);
            }
        }
        for i in 0..n {
            if self.seen[i] == 0 {
                let mut j = i as i32;
                while self.seen[j as usize] == 0 {
                    self.seen[j as usize] = 1;
                    j = self.a[j as usize].to;
                    assert!(j >= 0);
                }
                assert_eq!(self.seen[j as usize], 1);
                let mut root = j;
                let mut k = self.a[j as usize].to;
                while k != j {
                    if self.a[k as usize].w < self.a[root as usize].w {
                        root = k;
                    }
                    k = self.a[k as usize].to;
                }
                s.turns += 1;
                self.tree(wires, book, stop, s, root, true);
            }
        }
        s.legs += self.b.len() as u64;
        for i in 0..n {
            let mut w = 0;
            let mut j = self.a[i].born;
            while j >= 0 {
                assert_eq!(self.b[j as usize].x, w);
                w += self.b[j as usize].w;
                j = self.b[j as usize].bybirth;
            }
            assert_eq!(w, self.opens(wires, stop, i as i32));
            w = 0;
            let mut j = self.a[i].head;
            while j >= 0 {
                w += self.b[j as usize].w;
                j = self.b[j as usize].bymeet;
            }
            assert_eq!(w, stop[i].meet);
        }
    }

    fn arrange(&self, stop: &[Stops], ids: &mut Vec<i32>) {
        for (i, st) in stop.iter().enumerate() {
            if st.seed > 0 {
                let mut j = self.a[i].born;
                while j >= 0 {
                    let leg = &self.b[j as usize];
                    assert!(leg.lo >= 0 && leg.lo < leg.hi);
                    for k in leg.lo..leg.hi {
                        ids.push(k);
                    }
                    j = leg.bybirth;
                }
            }
        }
    }
}

/// Snapshot of Round 0's graph edges and stops for exact isomorphism verification
/// between Arm A (staged) and Arm B (streaming shifted-tape + online c_0-overlay).
#[derive(Debug, PartialEq, Eq)]
pub struct Round0Snapshot {
    pub wires: Vec<Wire>,
    pub f_edges: Vec<(i32, i32)>,
    pub b_edges: Vec<(i32, i32)>,
    pub stops: Vec<Stops>,
}

impl Round0Snapshot {
    /// Verify exact edge-by-edge isomorphism between Arm A and Arm B Round-0 graphs.
    /// The two arms create all X-wires in identical order and differ only in the wire id
    /// assigned to the single external mark input wire (`u < 0`).
    pub fn assert_isomorphic_single_mark(&self, other: &Self) {
        let n = self.wires.len();
        assert_eq!(n, other.wires.len());
        let a_in = self.wires.iter().position(|e| e.u < 0).expect("a mark_in");
        let b_in = other.wires.iter().position(|e| e.u < 0).expect("b mark_in");
        // Build exact bijection a_to_b: X-wires in order, plus a_in -> b_in.
        let mut a_to_b = vec![-1i32; n];
        a_to_b[a_in] = b_in as i32;
        let mut bi = 0usize;
        for ai in 0..n {
            if ai == a_in {
                continue;
            }
            if bi == b_in {
                bi += 1;
            }
            a_to_b[ai] = bi as i32;
            bi += 1;
        }
        let map_id = |x: i32| if x < 0 { -1 } else { a_to_b[x as usize] };
        for ai in 0..n {
            let bi = a_to_b[ai] as usize;
            assert_eq!(self.wires[ai], other.wires[bi], "wire mismatch at {}", ai);
            assert_eq!(
                (map_id(self.f_edges[ai].0), self.f_edges[ai].1),
                other.f_edges[bi],
                "F-edge mismatch at {}",
                ai
            );
            assert_eq!(
                (map_id(self.b_edges[ai].0), self.b_edges[ai].1),
                other.b_edges[bi],
                "B-edge mismatch at {}",
                ai
            );
            assert_eq!(
                self.stops[ai].seed, other.stops[bi].seed,
                "seed mismatch at {}",
                ai
            );
            assert_eq!(
                self.stops[ai].meet, other.stops[bi].meet,
                "meet mismatch at {}",
                ai
            );
        }
    }
}

fn finish_round(
    wires: &[Wire],
    v_count: i32,
    bad: i32,
    mut f: Stream,
    mut b: Stream,
    book: &mut Book,
    s: &mut Stats,
    output: &mut Vec<Report>,
    capture_r0: Option<&mut Option<Round0Snapshot>>,
) -> (Graph, i32) {
    let n = wires.len();
    let mut stop = vec![Stops::default(); n];
    let mut q = 0i32;
    let mut cap_t = 0i32;
    for i in 0..n {
        let fa = f.a[i].w;
        let bc = b.a[i].w;
        let origin = fa.min(bc);
        let meet = wires[i].w - fa.max(bc);
        let id = if origin > 0 {
            let cur = q;
            q += 1;
            cur
        } else {
            -1
        };
        stop[i] = Stops {
            seed: origin,
            meet,
            id,
        };
        cap_t += origin;
    }
    if let Some(slot) = capture_r0 {
        *slot = Some(Round0Snapshot {
            wires: wires.to_vec(),
            f_edges: f.a.iter().map(|st| (st.to, st.w)).collect(),
            b_edges: b.a.iter().map(|st| (st.to, st.w)).collect(),
            stops: stop.clone(),
        });
    }
    s.vertices += v_count as u64;
    s.wires += n as u64;
    s.bad += bad as u64;
    s.seeds += q as u64;
    assert!(q <= bad);

    f.solve(wires, book, &stop, s);
    b.solve(wires, book, &stop, s);

    let start = book.a.len() as i32;
    let first_r = book.r.len();
    for i in 0..n {
        let fa = f.a[i].to;
        let bc = b.a[i].to;
        book.a.push(Tag {
            word: wires[i].label,
            next: if fa >= 0 { start + fa } else { -1 },
            prev: if bc >= 0 { start + bc } else { -1 },
        });
    }

    let mut h = Graph::new(q);
    for m in 0..n {
        let mut i = f.a[m].head;
        let mut j = b.a[m].head;
        let mut p = 0i32;
        let mut t = 0i32;
        while i >= 0 {
            assert!(j >= 0);
            let l_w = f.b[i as usize].w;
            let r_w = b.b[j as usize].w;
            let w = (l_w - p).min(r_w - t);
            assert!(w > 0);
            let u = f.b[i as usize].born;
            let v = b.b[j as usize].born;
            let l_x = f.b[i as usize].x;
            let r_x = b.b[j as usize].x;
            let l_steps = f.b[i as usize].steps;
            let l_len = f.b[i as usize].len;
            let r_steps = b.b[j as usize].steps;
            let r_len = b.b[j as usize].len;

            let a_end = if wires[u as usize].u < 0 {
                wires[u as usize].u - l_x - p
            } else {
                stop[u as usize].id
            };
            let b_end = if wires[v as usize].v < 0 {
                wires[v as usize].v - r_x - t
            } else {
                stop[v as usize].id
            };

            let m_len = book.length(wires[m].label);
            let down = Path {
                start: start + u,
                count: l_steps + i32::from(m_len > 0),
                len: l_len + m_len,
            };
            let mut up = Path::default();
            if r_steps > 0 {
                let skip = b_end >= 0 || wires[v as usize].label == 0;
                let up_start = if skip { b.a[v as usize].to } else { v };
                let up_count = r_steps - i32::from(skip);
                let up_len = r_len
                    - if skip {
                        book.length(wires[v as usize].label)
                    } else {
                        0
                    };
                if up_count > 0 {
                    up = Path {
                        start: start + up_start,
                        count: up_count,
                        len: up_len,
                    };
                }
            }
            let label = book.name(down, up);
            s.transfers += 1;
            if down.count == 1 && up.count == 0 {
                s.pass += 1;
            }
            if a_end < 0 && b_end < 0 {
                output.push(Report { w, label });
            } else {
                let id = h.add(a_end, b_end, w, label);
                if a_end >= 0 {
                    let leg = &mut f.b[i as usize];
                    if leg.lo < 0 {
                        leg.lo = id;
                    } else {
                        assert_eq!(leg.hi, id);
                    }
                    leg.hi = id + 1;
                }
                if b_end >= 0 {
                    let leg = &mut b.b[j as usize];
                    if leg.lo < 0 {
                        leg.lo = id;
                    } else {
                        assert_eq!(leg.hi, id);
                    }
                    leg.hi = id + 1;
                }
            }
            p += w;
            t += w;
            if p == l_w {
                p = 0;
                i = f.b[i as usize].bymeet;
            }
            if t == r_w {
                t = 0;
                j = b.b[j as usize].bymeet;
            }
        }
        assert!(j < 0 && p == 0 && t == 0);
    }

    if book.r.len() == first_r {
        book.a.truncate(start as usize);
    }
    f.arrange(&stop, &mut h.x);
    b.arrange(&stop, &mut h.y);
    assert!((h.x.len() + h.y.len()) as i32 <= bad + 2 * h.v_count);
    if h.v_count > 0 {
        assert_eq!(h.verify(), cap_t);
    } else {
        assert_eq!(cap_t, 0);
    }
    (h, cap_t)
}

pub struct SolveResult {
    pub book: Book,
    pub output: Vec<Report>,
    pub stats: Stats,
    pub round0: Option<Round0Snapshot>,
}

/// Standard staged solver taking a complete `Graph` (Arm A and Arm C).
pub fn solve_graph(mut g: Graph, mut book: Book, record_r0: bool) -> SolveResult {
    let mut s = Stats::default();
    let mut output = Vec::new();
    let mut round0_snap = None;
    let mut cap_w = g.verify();
    let mut last_bad = 2 * g.a.len() as i32;
    while g.v_count > 0 {
        let is_r0 = s.levels == 0;
        s.levels += 1;
        let n = g.a.len();
        let mut f = Stream::new(n, false);
        let mut b = Stream::new(n, true);
        let mut x = 0usize;
        let mut y = 0usize;
        let mut u = 0i32;
        let mut v = 0i32;
        let mut bad = 0i32;
        while x < g.x.len() {
            let i = g.x[x];
            let j = g.y[y];
            let in_w = g.a[j as usize];
            let out_w = g.a[i as usize];
            assert_eq!(in_w.v, out_w.u);
            let a_rem = in_w.w - u;
            let c_rem = out_w.w - v;
            let w = a_rem.min(c_rem);
            if a_rem <= c_rem {
                f.add(j, i, w);
                if is_r0 {
                    s.f_contacts_r0 += 1;
                }
            } else {
                b.add(i, j, w);
                if is_r0 {
                    s.b_contacts_r0 += 1;
                }
            }
            if a_rem != c_rem {
                bad += 1;
            }
            s.contacts += 1;
            if is_r0 {
                s.contacts_r0 += 1;
            }
            if a_rem == w {
                u = 0;
                y += 1;
            } else {
                u += w;
            }
            if c_rem == w {
                v = 0;
                x += 1;
            } else {
                v += w;
            }
        }
        assert!(u == 0 && v == 0 && y == g.y.len());
        assert!(bad <= last_bad);
        last_bad = bad;
        let (next_g, cap_t) = finish_round(
            &g.a,
            g.v_count,
            bad,
            f,
            b,
            &mut book,
            &mut s,
            &mut output,
            if is_r0 && record_r0 {
                Some(&mut round0_snap)
            } else {
                None
            },
        );
        assert!(2 * cap_t <= cap_w);
        cap_w = cap_t;
        g = next_g;
    }
    s.transfer_rules = book.transfer_rule_count() as u64;
    SolveResult {
        book,
        output,
        stats: s,
        round0: round0_snap,
    }
}

/// Direct Round-0 streaming overlay builder for Arm B:
/// - Receives `X`-wires directly during MTF/RLE2 (no `g.X` index vector: wire index IS X-order).
/// - Receives `Y_{c_0}` wires ONLINE before EOB and immediately advances the two-pointer
///   Round-0 overlay (`C[c_0] = 0`, zero `Y_{c_0}` tape storage).
/// - At EOB, resumes the exact same cursor over the per-letter bucket tapes `Y_c` (`c > c_0`)
///   without ever allocating or copying into a global `g.Y` vector.
pub struct StreamingRound0 {
    pub wires: Vec<Wire>,
    pub f: Stream,
    pub b: Stream,
    x_idx: usize,
    x_off: i32,
    bad: i32,
    contacts_r0: u64,
    f_contacts_r0: u64,
    b_contacts_r0: u64,
    pub online_c0_contacts: u64,
    pub online_c0_f_contacts: u64,
    pub online_c0_b_contacts: u64,
}

impl StreamingRound0 {
    pub fn new() -> Self {
        Self {
            wires: Vec::new(),
            f: Stream::new(0, false),
            b: Stream::new(0, true),
            x_idx: 0,
            x_off: 0,
            bad: 0,
            contacts_r0: 0,
            f_contacts_r0: 0,
            b_contacts_r0: 0,
            online_c0_contacts: 0,
            online_c0_f_contacts: 0,
            online_c0_b_contacts: 0,
        }
    }

    /// Append a wire emitted directly by MTF/RLE2.
    /// `is_x`: true if this wire sits on `X` (always true except the external mark input wire `u < 0`).
    #[inline]
    pub fn push_wire(&mut self, u: i32, v: i32, w: i32, label: i32) -> i32 {
        let id = self.wires.len() as i32;
        self.wires.push(Wire { u, v, w, label });
        self.f.ensure_len(self.wires.len());
        self.b.ensure_len(self.wires.len());
        id
    }

    /// Consume one `Y`-wire `j` against the current `X`-cursor.
    /// Only advances over `X`-wires (`wires[i].u >= 0`).
    /// For `c_0` during MTF/RLE2, every `X`-wire up to `Q_{c_0}` is already present in `self.wires`.
    pub fn feed_y_wire(&mut self, j: i32, online_c0: bool) {
        let mut y_rem = self.wires[j as usize].w;
        while y_rem > 0 {
            while self.wires[self.x_idx].u < 0 {
                self.x_idx += 1;
            }
            let i = self.x_idx as i32;
            let x_rem = self.wires[self.x_idx].w - self.x_off;
            let w = y_rem.min(x_rem);
            if y_rem <= x_rem {
                self.f.add(j, i, w);
                self.f_contacts_r0 += 1;
                if online_c0 {
                    self.online_c0_f_contacts += 1;
                }
            } else {
                self.b.add(i, j, w);
                self.b_contacts_r0 += 1;
                if online_c0 {
                    self.online_c0_b_contacts += 1;
                }
            }
            if y_rem != x_rem {
                self.bad += 1;
            }
            self.contacts_r0 += 1;
            if online_c0 {
                self.online_c0_contacts += 1;
            }
            y_rem -= w;
            if x_rem == w {
                self.x_off = 0;
                self.x_idx += 1;
            } else {
                self.x_off += w;
            }
        }
    }

    /// Finish Round 0 after all remaining `Y_c` (`c > c_0`) bucket tapes have been fed,
    /// then run Rounds 1..L via the identical two-stack solver.
    pub fn finish_and_solve(mut self, mut book: Book, record_r0: bool) -> SolveResult {
        while self.x_idx < self.wires.len() && self.wires[self.x_idx].u < 0 {
            self.x_idx += 1;
        }
        assert_eq!(self.x_idx, self.wires.len());
        assert_eq!(self.x_off, 0);

        let mut s = Stats::default();
        s.levels = 1;
        s.contacts = self.contacts_r0;
        s.contacts_r0 = self.contacts_r0;
        s.f_contacts_r0 = self.f_contacts_r0;
        s.b_contacts_r0 = self.b_contacts_r0;

        let total_w: i32 = self.wires.iter().filter(|e| e.u >= 0).map(|e| e.w).sum();
        let mut output = Vec::new();
        let mut round0_snap = None;
        let (mut g, mut cap_w) = finish_round(
            &self.wires,
            1,
            self.bad,
            self.f,
            self.b,
            &mut book,
            &mut s,
            &mut output,
            if record_r0 {
                Some(&mut round0_snap)
            } else {
                None
            },
        );
        assert!(2 * cap_w <= total_w);
        let mut last_bad = self.bad;
        while g.v_count > 0 {
            s.levels += 1;
            let n = g.a.len();
            let mut f = Stream::new(n, false);
            let mut b = Stream::new(n, true);
            let mut x = 0usize;
            let mut y = 0usize;
            let mut u = 0i32;
            let mut v = 0i32;
            let mut bad = 0i32;
            while x < g.x.len() {
                let i = g.x[x];
                let j = g.y[y];
                let in_w = g.a[j as usize];
                let out_w = g.a[i as usize];
                assert_eq!(in_w.v, out_w.u);
                let a_rem = in_w.w - u;
                let c_rem = out_w.w - v;
                let w = a_rem.min(c_rem);
                if a_rem <= c_rem {
                    f.add(j, i, w);
                } else {
                    b.add(i, j, w);
                }
                if a_rem != c_rem {
                    bad += 1;
                }
                s.contacts += 1;
                if a_rem == w {
                    u = 0;
                    y += 1;
                } else {
                    u += w;
                }
                if c_rem == w {
                    v = 0;
                    x += 1;
                } else {
                    v += w;
                }
            }
            assert!(u == 0 && v == 0 && y == g.y.len());
            assert!(bad <= last_bad);
            last_bad = bad;
            let (next_g, cap_t) = finish_round(
                &g.a,
                g.v_count,
                bad,
                f,
                b,
                &mut book,
                &mut s,
                &mut output,
                None,
            );
            assert!(2 * cap_t <= cap_w);
            cap_w = cap_t;
            g = next_g;
        }
        s.transfer_rules = book.transfer_rule_count() as u64;
        SolveResult {
            book,
            output,
            stats: s,
            round0: round0_snap,
        }
    }
}

/// Expand the single external report (t=0 mark cut) into the exact `n`-byte pre-RLE1 block.
/// Reverses the LF lap and repeats periodically if the marked cycle is shorter than `n`.
pub fn expand_single_mark(res: &SolveResult, n: usize) -> Vec<u8> {
    assert_eq!(res.output.len(), 1);
    let rep = res.output[0];
    assert_eq!(rep.w, 1);
    let mut s = res.book.expand(rep.label);
    let k = s.len();
    assert!(k > 0 && k <= n);
    s.reverse();
    s.resize(n, 0);
    for i in k..n {
        s[i] = s[i - k];
    }
    s
}
