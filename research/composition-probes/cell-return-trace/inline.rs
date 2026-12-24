//! B, two simultaneous loads, a terminal-gap certificate and full escapes.
#![forbid(unsafe_code)]
use super::{Action, Input, MASK, SIZE, TERMINAL, WIDTH};

const LEN: usize = WIDTH as usize;
const GAP: u32 = 59;
const SPARE: u32 = 49;
const HALF: u64 = 1023;

#[derive(Clone, Copy, Default)]
#[repr(C, align(16))]
struct Pair(Action, Action);

impl Pair {
    #[inline(always)]
    fn read<const COUNT: bool>(self, x: u32, spill: &[[Action; LEN]], extra: &mut usize) -> Action {
        let Pair(a, b) = self;
        let chosen = if x < a.end() { a } else { b };
        // a has zero tag except on an escape. An ordinary b has zero
        // tag too. A tagged b starts strictly after an interior gap.
        let tag = (chosen.0 >> GAP) as u32;
        if tag <= x % WIDTH {
            return chosen;
        }
        if COUNT {
            *extra += 1;
        }
        if tag == WIDTH {
            spill[(chosen.0 as u32 & MASK) as usize][x as usize % LEN]
        } else {
            let end = x / WIDTH * WIDTH + tag;
            let delta = ((a.0 >> SPARE) & HALF) | (((b.0 >> SPARE) & HALF) << 10);
            Action(delta | ((end as u64) << 20) | ((TERMINAL as u64) << 40))
        }
    }

    // Change every slot starting at an interior cut and preserve all
    // earlier rows, including earlier cuts in this cell.
    #[inline(always)]
    fn cut(&mut self, lo: u32, right: Action, spill: &mut Vec<[Action; LEN]>) {
        let Pair(a, b) = *self;
        let tag = (b.0 >> GAP) as u32;
        let offset = (lo % WIDTH) as usize;
        if tag == WIDTH {
            spill[(b.0 as u32 & MASK) as usize][offset..].fill(right);
        } else if a.0 == b.0 {
            self.1 = right;
        } else if tag == 0 && b.symbol() == TERMINAL {
            let delta = b.0 & u64::from(MASK);
            self.0 .0 |= (delta & HALF) << SPARE;
            self.1 = Action(right.0 | ((delta >> 10) << SPARE) | ((offset as u64) << GAP));
        } else {
            self.promote(lo, right, spill);
        }
    }

    #[cold]
    fn promote(&mut self, lo: u32, right: Action, spill: &mut Vec<[Action; LEN]>) {
        let mut rows = [right; LEN];
        let first = lo / WIDTH * WIDTH;
        for (i, row) in rows[..(lo % WIDTH) as usize].iter_mut().enumerate() {
            *row = self.read::<false>(first + i as u32, &[], &mut 0);
        }
        debug_assert!(spill.len() < SIZE);
        let escape = Action((u64::from(WIDTH) << GAP) | spill.len() as u64);
        spill.push(rows);
        *self = Pair(escape, escape);
    }
}

#[derive(Default)]
pub struct Chart {
    cells: Vec<Pair>,
    pub spill: Vec<[Action; LEN]>,
}
impl Chart {
    pub fn allocated(&self) -> usize {
        self.cells.capacity() * std::mem::size_of::<Pair>()
            + self.spill.capacity() * std::mem::size_of::<[Action; LEN]>()
    }

    #[inline(never)]
    pub fn compile(&mut self, g: Input<'_>) -> Option<()> {
        if !g.fits() {
            return None;
        }
        if self.cells.len() < SIZE {
            self.cells.try_reserve_exact(SIZE - self.cells.len()).ok()?;
            self.cells.resize(SIZE, Pair::default());
        }
        self.spill.clear();
        let mut origin = 0;
        g.actions(|lo, hi, to, symbol| {
            let item = Action::new(lo, hi, to, symbol, 0);
            if lo % WIDTH != 0 {
                self.cells[(lo / WIDTH) as usize].cut(lo, item, &mut self.spill);
            }
            let new = hi.div_ceil(WIDTH) as usize;
            self.cells[origin..new].fill(Pair(item, item));
            origin = new;
        });
        Some(())
    }

    #[inline(always)]
    pub fn step<const COUNT: bool>(&self, x: u32, extra: &mut usize) -> Action {
        self.cells[(x / WIDTH) as usize].read::<COUNT>(x, &self.spill, extra)
    }
}
