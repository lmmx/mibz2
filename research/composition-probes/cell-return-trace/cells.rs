//! Paid endpoint replacement. Coordinates are validated by the caller:
//! the production direct Program already supplies the packed sorted header.
#![forbid(unsafe_code)]

pub const BITS: u32 = 20;
pub const MASK: u32 = (1 << BITS) - 1;
pub const TERMINAL: u32 = 256;
pub const WIDTH: u32 = 16;
const SIZE: usize = (1 << BITS) / WIDTH as usize;
pub const MAX_STRIPS: usize = (1 << 14) - 1;

#[derive(Clone, Copy)]
pub struct Input<'a> {
    pub n: u32,
    pub strips: usize,
    pub header: &'a [u32],
    pub first: &'a [u32; 256],
}

impl Input<'_> {
    pub fn fits(self) -> bool {
        0 < self.n && self.n <= 900_000 && self.strips <= MAX_STRIPS
    }

    #[inline(always)]
    pub fn source(self, i: usize) -> (u32, u32, u32, u32) {
        let s = &self.header[3 * i..][..3];
        (s[0], s[1], s[2] >> 8, s[2] & 255)
    }

    /// Expand the ordered L strip endpoints to the actions of a partial
    /// bijection. Exits translate to the retained rank, not the absolute row.
    #[inline(always)]
    pub fn actions(self, mut f: impl FnMut(u32, u32, u32, u32)) {
        let (mut next, mut removed) = (0, 0u32);
        for i in 0..self.strips {
            let (from, to, w, c) = self.source(i);
            if next < from {
                f(next, from, next - removed, TERMINAL);
            }
            f(from, from + w, to, c);
            removed += w;
            next = from + w;
        }
        if next < self.n {
            f(next, self.n, next - removed, TERMINAL);
        }
    }

    /// Complement of the strip images in F, split at symbol boundaries.
    /// k is already in packed source order for the stock OutQ.
    #[inline(always)]
    pub fn roots(self, mut f: impl FnMut(u32, u32, u32, u8) -> Option<()>) -> Option<u32> {
        let image = &self.header[3 * self.strips..][..self.strips];
        let (mut j, mut k) = (0, 0);
        for a in 0..256 {
            let mut p = self.first[a];
            let end = self.first.get(a + 1).copied().unwrap_or(self.n);
            while j < image.len() {
                let (_, to, w, c) = self.source(image[j] as usize);
                if c != a as u32 {
                    break;
                }
                if p < to {
                    f(p, to, k, a as u8)?;
                    k += to - p;
                }
                p = to + w;
                j += 1;
            }
            if p < end {
                f(p, end, k, a as u8)?;
                k += end - p;
            }
        }
        (j == self.strips).then_some(k)
    }
}

/// For a word starting on a forward itinerary, store the complete
/// reversed thick path followed by the last byte. The slab grows
/// downwards. The immediately preceding descriptor gives the other end.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Path {
    pub end: u32,
    pub dst: u32,
    pub pos: u32,
}

#[derive(Default)]
pub struct Product {
    pub paths: Vec<Path>,
    pub bytes: Vec<u8>,
    pub repairs: usize,
    pub reached: u32,
}

impl Product {
    #[inline(always)]
    pub fn begin(&mut self, n: u32) -> Option<()> {
        self.paths.clear();
        self.repairs = 0;
        self.reached = 0;
        let n = n as usize;
        if self.bytes.len() < n {
            self.bytes.try_reserve_exact(n - self.bytes.len()).ok()?;
            self.bytes.resize(n, 0);
        }
        Some(())
    }
    pub fn word(&self, i: usize) -> &[u8] {
        let right = if i == 0 {
            self.bytes.len()
        } else {
            self.paths[i - 1].pos as usize
        };
        &self.bytes[self.paths[i].pos as usize..right]
    }
    pub fn bytes_used(&self) -> usize {
        self.paths
            .last()
            .map(|p| self.bytes.len() - p.pos as usize)
            .unwrap_or(0)
    }
    pub fn allocated(&self) -> usize {
        self.bytes.capacity() + self.paths.capacity() * std::mem::size_of::<Path>()
    }
}

#[derive(Clone, Copy, Default)]
#[repr(transparent)]
pub struct Action(pub u64);
impl Action {
    #[inline(always)]
    pub fn new(lo: u32, end: u32, to: u32, symbol: u32, next: usize) -> Self {
        debug_assert!(lo < end && end <= 900_000 && to <= 900_000 && symbol <= 256 && next < 32768);
        Action(
            (lo.wrapping_neg().wrapping_add(to) & MASK) as u64
                | ((end as u64) << 20)
                | ((symbol as u64) << 40)
                | ((next as u64) << 49),
        )
    }
    #[inline(always)]
    pub fn end(self) -> u32 {
        (self.0 >> 20) as u32 & MASK
    }
    #[inline(always)]
    pub fn dst(self, x: u32) -> u32 {
        x.wrapping_add(self.0 as u32) & MASK
    }
    #[inline(always)]
    pub fn symbol(self) -> u32 {
        (self.0 >> 40) as u32 & 511
    }
    #[inline(always)]
    #[cfg(not(inline_cells))]
    pub fn next(self) -> usize {
        (self.0 >> 49) as usize
    }
}

#[cfg(inline_cells)]
#[path = "inline.rs"]
mod inline;
#[cfg(inline_cells)]
pub use inline::Chart;

#[cfg(not(inline_cells))]
#[derive(Default)]
pub struct Chart {
    pub cells: Vec<Action>,
    pub cuts: Vec<Action>,
    #[cfg(multi_cells)]
    pub schedule: lanes::Schedule,
}
#[cfg(not(inline_cells))]
impl Chart {
    pub fn allocated(&self) -> usize {
        let chart = (self.cells.capacity() + self.cuts.capacity()) * std::mem::size_of::<Action>();
        #[cfg(multi_cells)]
        let chart = chart + self.schedule.allocated();
        chart
    }

    /// Cover exactly the cell origins contained in [lo,hi). An interval
    /// containing no such point is still reachable through the repair tape.
    pub fn compile(&mut self, g: Input<'_>) -> Option<()> {
        if !g.fits() {
            return None;
        }
        if self.cells.len() < SIZE {
            self.cells.try_reserve_exact(SIZE - self.cells.len()).ok()?;
            self.cells.resize(SIZE, Action::default());
        }
        self.cuts.clear();
        self.cuts.try_reserve(2 * g.strips + 1).ok()?;
        let mut origin = 0;
        g.actions(|lo, hi, to, symbol| {
            let item = Action::new(lo, hi, to, symbol, self.cuts.len() + 1);
            let new = hi.div_ceil(WIDTH) as usize;
            self.cells[origin..new].fill(item);
            self.cuts.push(item);
            origin = new;
        });
        Some(())
    }

    #[inline(always)]
    pub fn step<const COUNT: bool>(&self, x: u32, extra: &mut usize) -> Action {
        let mut op = self.cells[(x / WIDTH) as usize];
        while x >= op.end() {
            op = self.cuts[op.next()];
            if COUNT {
                *extra += 1;
            }
        }
        op
    }
}

#[cfg(multi_cells)]
#[path = "lanes.rs"]
mod lanes;
#[cfg(multi_cells)]
pub use lanes::trace;

#[cfg(not(multi_cells))]
/// Every successful translation contributes one byte. A terminal
/// contributes the very first root's letter, written before the walk.
/// No dense edge array, per-row walk, sort or linked interval exchange.
#[inline(never)]
pub fn trace<const COUNT: bool>(g: Input<'_>, chart: &mut Chart, out: &mut Product) -> Option<()> {
    chart.compile(g)?;
    out.begin(g.n)?;
    let mut pos = out.bytes.len();
    out.reached = g.roots(|mut left, end, mut k, c| {
        while left < end {
            let mut x = left;
            let mut w = end - left;
            pos = pos.checked_sub(1)?;
            out.bytes[pos] = c;
            let exit = loop {
                let op = chart.step::<COUNT>(x, &mut out.repairs);
                w = w.min(op.end() - x);
                x = op.dst(x);
                if op.symbol() == TERMINAL {
                    break x;
                }
                pos = pos.checked_sub(1)?;
                out.bytes[pos] = op.symbol() as u8;
            };
            left += w;
            k += w;
            out.paths.push(Path {
                end: k,
                dst: exit,
                pos: pos as u32,
            });
        }
        Some(())
    })?;
    Some(())
}
