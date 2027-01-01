//! E6 finite donor, plus size-only accounting after a block no longer fits.
#![forbid(unsafe_code)]
#[allow(dead_code)]
mod tape;
use tape::{Join, Observer};

#[derive(Clone, Copy, Default)]
struct Slot {
    lo: usize,
    p: usize,
    hi: usize,
}
#[derive(Default)]
struct Slab {
    map: Vec<Slot>,
    arena: Vec<u8>,
    top: usize,
    joins: usize,
    cold: usize,
    hot_ok: usize,
    cold_ok: usize,
    logical: usize,
    moved: usize,
}
impl Observer for Slab {
    fn begin(&mut self, limit: usize, tape: &[u8]) {
        self.arena.resize(limit, 0);
        self.map.resize(tape.len(), Slot::default());
        for i in 0..256 {
            self.arena[i] = i as u8;
            self.map[i] = Slot {
                lo: i,
                p: i,
                hi: i + 1,
            };
        }
        self.top = 256;
    }
    fn join(&mut self, j: Join, tape: &[u8]) {
        let Join {
            a,
            m,
            b,
            n,
            at,
            left_dead,
            right_dead,
        } = j;
        let (l, r) = (self.map[a], self.map[b]);
        let prefix = if m + n >= 8191 { 4 } else { 0 };
        let left = left_dead && l.p >= l.lo + prefix && l.p + m + n <= l.hi;
        let right = right_dead && r.p >= r.lo + m + prefix;
        let (slot, gift, copy_left, copy_right) = if left && (!right || m >= n) {
            (l, m, false, true)
        } else if right {
            (Slot { p: r.p - m, ..r }, n, true, false)
        } else {
            let size = (m + n + prefix).next_power_of_two().max(32);
            let lo = self.top;
            self.top += size;
            (
                Slot {
                    lo,
                    p: lo + (size - (m + n + prefix)) / 2 + prefix,
                    hi: self.top,
                },
                0,
                true,
                true,
            )
        };
        self.joins += 1;
        let cold = m.max(n) > 32;
        self.cold += cold as usize;
        self.hot_ok += (!cold && gift != 0) as usize;
        self.cold_ok += (cold && gift != 0) as usize;
        self.logical += gift;
        self.moved += 64 * gift.div_ceil(32);
        let p = slot.p;
        assert!(p >= slot.lo + prefix && p + m + n <= slot.hi);
        self.map[at] = slot;
        if self.top <= self.arena.len() {
            let t = &mut self.arena;
            // Only read live input bytes. No full-lane over-store into neighbours.
            assert_eq!(&t[l.p..l.p + m], &tape[a..a + m]);
            assert_eq!(&t[r.p..r.p + n], &tape[b..b + n]);
            if copy_left {
                t.copy_within(l.p..l.p + m, p);
            }
            if copy_right {
                t.copy_within(r.p..r.p + n, p + m);
            }
            if prefix > 0 {
                t[p - prefix..p].copy_from_slice(&((m + n) as u32).to_le_bytes());
            }
            assert_eq!(&t[p - prefix..p + m + n], &tape[at - prefix..at + m + n]);
        }
    }
    fn check_final(&self, original: usize, bytes: &[u8]) {
        if self.top <= self.arena.len() {
            let p = self.map[original].p;
            assert_eq!(&self.arena[p..p + bytes.len()], bytes);
        }
    }
}
fn main() {
    println!("limit top joins cold hot_ok cold_ok logical moved");
    let mut rows = Vec::new();
    for entry in std::fs::read_dir(std::env::args().nth(1).unwrap()).unwrap() {
        let mut a = Slab::default();
        tape::replay(&entry.unwrap().path(), &mut a);
        rows.push([
            a.arena.len(),
            a.top,
            a.joins,
            a.cold,
            a.hot_ok,
            a.cold_ok,
            a.logical,
            a.moved,
        ]);
    }
    rows.sort();
    for row in rows {
        println!("{}", row.map(|n| n.to_string()).join(" "));
    }
}
