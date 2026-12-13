#![forbid(unsafe_code)]

use crate::grammar::{bottom_order_of, Grammar, Letter, NIL};
use std::time::Instant;

/// Doubly-linked order over band handles `0..r` (head = leftmost, tail = rightmost/front).
#[derive(Clone)]
pub struct BandList {
    pub prev: Vec<u32>,
    pub next: Vec<u32>,
    pub head: u32,
    pub tail: u32,
}

impl BandList {
    pub fn from_order(order: &[u32], cap: usize) -> Self {
        let mut prev = vec![NIL; cap];
        let mut next = vec![NIL; cap];
        if order.is_empty() {
            return Self {
                prev,
                next,
                head: NIL,
                tail: NIL,
            };
        }
        for i in 0..order.len() {
            let u = order[i] as usize;
            if i > 0 {
                prev[u] = order[i - 1];
            }
            if i + 1 < order.len() {
                next[u] = order[i + 1];
            }
        }
        Self {
            prev,
            next,
            head: order[0],
            tail: *order.last().unwrap(),
        }
    }

    #[inline]
    pub fn remove(&mut self, u: u32) {
        let uu = u as usize;
        let p = self.prev[uu];
        let n = self.next[uu];
        if p != NIL {
            self.next[p as usize] = n;
        } else {
            self.head = n;
        }
        if n != NIL {
            self.prev[n as usize] = p;
        } else {
            self.tail = p;
        }
        self.prev[uu] = NIL;
        self.next[uu] = NIL;
    }

    #[inline]
    pub fn insert_after(&mut self, u: u32, after: u32) {
        let uu = u as usize;
        let aa = after as usize;
        let n = self.next[aa];
        self.prev[uu] = after;
        self.next[uu] = n;
        self.next[aa] = u;
        if n != NIL {
            self.prev[n as usize] = u;
        } else {
            self.tail = u;
        }
    }

    /// Replace live node `old` with detached node `new_u`.
    #[inline]
    pub fn replace(&mut self, old: u32, new_u: u32) {
        let oo = old as usize;
        let nn = new_u as usize;
        let p = self.prev[oo];
        let n = self.next[oo];
        self.prev[nn] = p;
        self.next[nn] = n;
        if p != NIL {
            self.next[p as usize] = new_u;
        } else {
            self.head = new_u;
        }
        if n != NIL {
            self.prev[n as usize] = new_u;
        } else {
            self.tail = new_u;
        }
        self.prev[oo] = NIL;
        self.next[oo] = NIL;
    }

    pub fn to_vec(&self) -> Vec<u32> {
        let mut out = Vec::new();
        let mut cur = self.head;
        while cur != NIL {
            out.push(cur);
            cur = self.next[cur as usize];
        }
        out
    }
}

/// Snapshot of induction geometry + expanded band words (for exact parity testing).
#[derive(Debug, PartialEq, Eq)]
pub struct GeometrySnapshot {
    pub top_order: Vec<u32>,
    pub bot_order: Vec<u32>,
    pub widths: Vec<(u32, u32)>,    // (handle, width) in top order
    pub marks: Vec<(u32, bool)>,    // (handle, mark) in top order
    pub words: Vec<(u32, Vec<u8>)>, // (handle, expanded bytes) in top order
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ScalarStats {
    #[allow(dead_code)]
    pub letters: u64,
    pub steps: u64,
    pub closures: u64,
    pub ties: u64,
    pub marked_steps: u64,
    pub top_wins: u64,
    pub bot_wins: u64,
    pub build_ns: u64,
    pub induce_ns: u64,
}

/// Safe exact scalar Cells comparator (identical step semantics to `src/cells.rs`).
pub struct ScalarState {
    pub top: BandList,
    pub bot: BandList,
    pub width: Vec<u32>,
    pub mark: Vec<bool>,
    pub word: Vec<u64>,
    pub grammar: Grammar,
    pub stats: ScalarStats,
}

impl ScalarState {
    pub fn new(letters: &[Letter]) -> Self {
        let t0 = Instant::now();
        let r = letters.len();
        let top_order: Vec<u32> = (0..r as u32).collect();
        let bot_order = bottom_order_of(letters);
        let top = BandList::from_order(&top_order, r);
        let bot = BandList::from_order(&bot_order, r);
        let mut width = Vec::with_capacity(r);
        let mut mark = Vec::with_capacity(r);
        let mut word = Vec::with_capacity(r);
        for l in letters {
            width.push(l.width);
            mark.push(l.mark);
            word.push(Grammar::literal(l.byte, l.mark));
        }
        let grammar = Grammar::new(r * 2);
        let build_ns = t0.elapsed().as_nanos() as u64;
        Self {
            top,
            bot,
            width,
            mark,
            word,
            grammar,
            stats: ScalarStats {
                letters: r as u64,
                build_ns,
                ..Default::default()
            },
        }
    }

    /// Execute one elementary step (or one cycle closure).
    /// Returns `Some(marked_cycle_word)` when the marked cycle closes, else `None`.
    #[inline]
    pub fn step_one(&mut self) -> Option<u64> {
        let a = self.top.tail;
        let b = self.bot.tail;
        if a == b {
            self.stats.closures += 1;
            let au = a as usize;
            if self.mark[au] {
                return Some(self.word[au]);
            }
            self.top.remove(a);
            self.bot.remove(a);
            return None;
        }
        let au = a as usize;
        let bu = b as usize;
        let wa = self.width[au];
        let wb = self.width[bu];
        let m = self.mark[au] || self.mark[bu];
        let cw = self.grammar.concat(self.word[au], self.word[bu]);
        self.stats.steps += 1;
        if m {
            self.stats.marked_steps += 1;
        }
        if wa == wb {
            self.stats.ties += 1;
            self.bot.remove(b);
            self.top.remove(a);
            self.top.replace(b, a);
            self.word[au] = cw;
            self.mark[au] = m;
        } else if wa > wb {
            self.stats.top_wins += 1;
            self.width[au] = wa - wb;
            self.bot.remove(b);
            self.bot.insert_after(b, a);
            self.word[bu] = cw;
            self.mark[bu] = m;
        } else {
            self.stats.bot_wins += 1;
            self.width[bu] = wb - wa;
            self.top.remove(a);
            self.top.insert_after(a, b);
            self.word[au] = cw;
            self.mark[au] = m;
        }
        None
    }

    pub fn run_to_end(&mut self) -> u64 {
        let t0 = Instant::now();
        let root = loop {
            if let Some(w) = self.step_one() {
                break w;
            }
        };
        self.stats.induce_ns = t0.elapsed().as_nanos() as u64;
        root
    }

    pub fn snapshot(&self) -> GeometrySnapshot {
        let top_order = self.top.to_vec();
        let bot_order = self.bot.to_vec();
        let widths = top_order
            .iter()
            .map(|&h| (h, self.width[h as usize]))
            .collect();
        let marks = top_order
            .iter()
            .map(|&h| (h, self.mark[h as usize]))
            .collect();
        let words = top_order
            .iter()
            .map(|&h| {
                let mut buf = Vec::new();
                self.grammar.expand_word(self.word[h as usize], &mut buf);
                (h, buf)
            })
            .collect();
        GeometrySnapshot {
            top_order,
            bot_order,
            widths,
            marks,
            words,
        }
    }
}
