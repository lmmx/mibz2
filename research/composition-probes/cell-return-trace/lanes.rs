//! C. Dynamic assignment of consecutive root intervals. All live
//! lanes perform a single transition, including a real pending-byte
//! write, before any lane starts a new transition.
#![forbid(unsafe_code)]
use super::{Action, Chart, Input, Path, Product, TERMINAL, WIDTH};
const GROUP: usize = 16;

#[derive(Clone, Copy, Default)]
struct Root {
    x: u32,
    stop: u32,
    k: u32,
    letter: u8,
}

#[derive(Clone, Copy, Default)]
struct Piece {
    lane: u32,
    start: u32,
    end: u32,
}

#[derive(Default)]
struct Lane {
    x: u32,
    width: u32,
    pending: u8,
    root: Root,
    next: usize,
    stop: usize,
    id: usize,
    paths: Vec<Path>,
    bytes: Vec<u8>,
}

#[derive(Default)]
struct Work {
    roots: Vec<Root>,
    pieces: Vec<Piece>,
    cursor: usize,
}

impl Lane {
    // Never split one root across lanes. The last piece may be short.
    fn claim(&mut self, w: &mut Work) -> bool {
        if w.cursor == w.pieces.len() {
            return false;
        }
        let index = w.cursor;
        w.cursor += 1;
        self.next = index * GROUP;
        self.stop = (self.next + GROUP).min(w.roots.len());
        w.pieces[index] = Piece {
            lane: self.id as u32,
            start: self.paths.len() as u32,
            end: 0,
        };
        self.pop(w);
        self.start();
        true
    }

    #[inline(always)]
    fn pop(&mut self, w: &Work) {
        self.root = w.roots[self.next];
        self.next += 1;
    }

    #[inline(always)]
    fn start(&mut self) {
        self.x = self.root.x;
        self.width = self.root.stop - self.x;
        self.pending = self.root.letter;
    }

    // A terminal is one event, just like an internal byte. The pending
    // symbol was set by its predecessor, or by the start on a literal.
    #[inline(never)]
    fn exit(&mut self, w: &mut Work) -> bool {
        self.root.x += self.width;
        self.root.k += self.width;
        self.paths.push(Path {
            end: self.root.k,
            dst: self.x,
            pos: self.bytes.len() as u32,
        });
        if self.root.x == self.root.stop {
            if self.next == self.stop {
                w.pieces[(self.stop - 1) / GROUP].end = self.paths.len() as u32;
                return self.claim(w);
            }
            self.pop(w);
        }
        self.start();
        true
    }

    #[inline(always)]
    fn step<const COUNT: bool>(
        &mut self,
        mut op: Action,
        cuts: &[Action],
        extra: &mut usize,
        w: &mut Work,
    ) -> bool {
        let x = self.x;
        while x >= op.end() {
            op = cuts[op.next()];
            if COUNT {
                *extra += 1;
            }
        }
        self.bytes.push(self.pending);
        self.pending = op.symbol() as u8;
        self.width = self.width.min(op.end() - x);
        self.x = op.dst(x);
        op.symbol() != TERMINAL || self.exit(w)
    }

    fn reassemble(&self, group: Piece, out: &mut Product, pos: &mut usize) -> Option<()> {
        let start = group.start as usize;
        let end = group.end as usize;
        let first = if start == 0 {
            0
        } else {
            self.paths[start - 1].pos as usize
        };
        let last = self.paths[end - 1].pos as usize;
        // Reversing one entire chunk while copying it downwards gives
        // reverse(path_i) at the exact positions required by Product.
        let bottom = pos.checked_sub(last - first)?;
        let dst = &mut out.bytes[bottom..*pos];
        dst.copy_from_slice(&self.bytes[first..last]);
        dst.reverse();
        let bias = (*pos + first) as u32;
        for &p in &self.paths[start..end] {
            out.paths.push(Path {
                pos: bias - p.pos,
                ..p
            });
        }
        *pos = bottom;
        Some(())
    }
}

#[derive(Default)]
pub struct Schedule {
    lanes: [Lane; 4],
    work: Work,
    pub ticks: usize,
}

impl Schedule {
    pub fn allocated(&self) -> usize {
        self.work.roots.capacity() * std::mem::size_of::<Root>()
            + self.work.pieces.capacity() * std::mem::size_of::<Piece>()
            + self
                .lanes
                .iter()
                .map(|a| a.bytes.capacity() + a.paths.capacity() * std::mem::size_of::<Path>())
                .sum::<usize>()
    }

    #[inline(never)]
    fn walk<const COUNT: bool>(&mut self, cells: &[Action], cuts: &[Action], extra: &mut usize) {
        let w = &mut self.work;
        self.ticks = 0;
        let mut busy = [false; 4];
        for (id, lane) in self.lanes.iter_mut().enumerate() {
            lane.paths.clear();
            lane.bytes.clear();
            lane.id = id;
            busy[id] = lane.claim(w);
        }
        let [a, b, c, d] = &mut self.lanes;
        while busy[0] & busy[1] & busy[2] & busy[3] {
            // Issue all four cell reads before the first correction.
            let x = cells[(a.x / WIDTH) as usize];
            let y = cells[(b.x / WIDTH) as usize];
            let z = cells[(c.x / WIDTH) as usize];
            let t = cells[(d.x / WIDTH) as usize];
            busy[0] = a.step::<COUNT>(x, cuts, extra, w);
            busy[1] = b.step::<COUNT>(y, cuts, extra, w);
            busy[2] = c.step::<COUNT>(z, cuts, extra, w);
            busy[3] = d.step::<COUNT>(t, cuts, extra, w);
            if COUNT {
                self.ticks += 1;
            }
        }
        for (mut active, lane) in busy.into_iter().zip(&mut self.lanes) {
            while active {
                let op = cells[(lane.x / WIDTH) as usize];
                active = lane.step::<COUNT>(op, cuts, extra, w);
            }
        }
    }
}

#[inline(never)]
pub fn trace<const COUNT: bool>(g: Input<'_>, chart: &mut Chart, out: &mut Product) -> Option<()> {
    chart.compile(g)?;
    out.begin(g.n)?;
    let sched = &mut chart.schedule;
    let w = &mut sched.work;
    w.roots.clear();
    w.cursor = 0;
    out.reached = g.roots(|x, stop, k, letter| {
        w.roots.push(Root { x, stop, k, letter });
        Some(())
    })?;
    w.pieces
        .resize(w.roots.len().div_ceil(GROUP), Piece::default());
    sched.walk::<COUNT>(&chart.cells, &chart.cuts, &mut out.repairs);
    let mut pos = out.bytes.len();
    for &piece in &sched.work.pieces {
        sched.lanes[piece.lane as usize].reassemble(piece, out, &mut pos)?;
    }
    Some(())
}
