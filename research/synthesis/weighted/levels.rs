//! A weighted two-clock program for the existing section. Research archive.
#![forbid(unsafe_code)]
use super::{begin_inline, long_slot, long_word, Band, Counts, INLINE, LONG};
const LEVELS: usize = 8;
const ROWS: usize = 257;
const MASK: u64 = (1 << 14) - 1;
const DIR: u64 = 1 << 28;
const PENDING: u8 = 64;
const CAP: usize = MASK as usize;
const MAIN: usize = 256;

#[derive(Clone, Copy)]
struct Event {
    letter_width: u32,
    l: u32,
    f: u32,
}
#[derive(Clone, Copy, Default)]
struct End(u64);
impl End {
    #[inline(always)]
    fn make(next: usize, mate: usize, width: u32, word: usize, dir: u64) -> Self {
        debug_assert!(next <= CAP && mate <= CAP && word < 32768 && width <= 900000);
        Self(
            next as u64
                | ((mate as u64) << 14)
                | ((width as u64) << 29)
                | ((word as u64) << 49)
                | dir,
        )
    }
    #[inline(always)]
    fn next(self) -> usize {
        (self.0 & MASK) as usize
    }
    #[inline(always)]
    fn mate(self) -> usize {
        ((self.0 >> 14) & MASK) as usize
    }
    #[inline(always)]
    fn word(self) -> usize {
        (self.0 >> 49) as usize
    }
    #[inline(always)]
    fn width(self) -> u32 {
        ((self.0 >> 29) & 0xfffff) as u32
    }
    #[inline(always)]
    fn dir(self) -> u64 {
        self.0 & DIR
    }
    #[inline(always)]
    fn swap(&mut self, mate: usize, word: usize) {
        self.0 = (self.0 & !((MASK << 14) | (0x7fff << 49)))
            | ((mate as u64) << 14)
            | ((word as u64) << 49);
    }
}
#[derive(Clone, Copy, Default)]
struct Cursor {
    front: usize,
    reverse: usize,
}

#[derive(Default)]
pub(super) struct Machine {
    ops: [Vec<Event>; LEVELS],
    v: [Vec<End>; 2],
    stack: Vec<u16>,
}

#[inline(always)]
fn gap(a: &mut [u32; LEVELS], l: usize, at: u32, w: u32) -> u32 {
    let g = at - a[l];
    for v in &mut a[..l] {
        *v += w;
    }
    a[l] = at + w;
    g
}
impl Machine {
    // Reserve suffix widths only for levels below the one being
    // visited. A larger event always precedes these in execution.
    fn load(&mut self, src: &[u32], all: &[u32; 256], n: u32, ends: &mut [[u32; LEVELS]; ROWS]) {
        for q in &mut self.ops {
            q.clear();
        }
        for x in src.chunks_exact(3) {
            let letter_width = x[2];
            let a = (letter_width & 255) as usize;
            let w = letter_width >> 8;
            let level = (((31 - w.leading_zeros()) / 2) as usize).saturating_sub(2);
            let l = gap(&mut ends[MAIN], level, x[0], w);
            let f = gap(&mut ends[a], level, x[1], w);
            self.ops[level].push(Event { letter_width, l, f });
        }
        for (i, row) in ends.iter_mut().enumerate() {
            let total = if i == MAIN { n } else { all[i] };
            for x in row {
                *x = total - *x;
            }
        }
    }
    #[inline(always)]
    fn clip<const S: usize>(&mut self, i: usize, x: End, k: u32) -> Option<End> {
        let j = x.mate();
        let y = self.v[1 - S][j];
        debug_assert!(
            y.mate() == i
                && y.width() == x.width()
                && x.word() == y.word()
                && k > 0
                && k < x.width()
        );
        let r = self.v[0].len();
        if r > CAP {
            return None;
        }
        let w = x.width() - k;
        let same = x.dir() == y.dir();
        let u = End::make(r, if same { j } else { r }, k, x.word(), x.dir());
        self.v[S][i] = u;
        self.v[1 - S][j] = End::make(
            r,
            if same { i } else { r },
            if same { k } else { w },
            x.word(),
            y.dir(),
        );
        self.v[S].push(End::make(
            x.next(),
            if same { r } else { j },
            w,
            x.word(),
            x.dir(),
        ));
        self.v[1 - S].push(End::make(
            y.next(),
            if same { r } else { i },
            if same { w } else { k },
            x.word(),
            y.dir(),
        ));
        Some(u)
    }
    #[inline(always)]
    fn pass<const S: usize>(&mut self, c: &mut Cursor, mut g: u32) -> Option<()> {
        while g != 0 {
            let i = c.front;
            if i == 0 {
                return None;
            }
            let mut x = self.v[S][i];
            if g < x.width() {
                x = self.clip::<S>(i, x, g)?;
            }
            g -= x.width();
            c.front = x.next();
            self.v[S][i] = End(((x.0 & !MASK) ^ DIR) | c.reverse as u64);
            c.reverse = i;
        }
        Some(())
    }
    #[inline(always)]
    fn close<const S: usize>(&mut self, c: &mut Cursor) {
        while c.front != 0 {
            let i = c.front;
            let x = self.v[S][i];
            c.front = x.next();
            self.v[S][i] = End(((x.0 & !MASK) ^ DIR) | c.reverse as u64);
            c.reverse = i;
        }
        c.front = c.reverse;
        c.reverse = 0;
    }
    #[inline(always)]
    fn apply(
        &mut self,
        main: &mut Cursor,
        letter: &mut Cursor,
        l: u32,
        f: u32,
        mut w: u32,
        d: &mut Values<'_>,
    ) -> Option<()> {
        self.pass::<0>(main, l)?;
        self.pass::<1>(letter, f)?;
        while w != 0 {
            let i = letter.front;
            let j = main.front;
            if i == 0 || j == 0 {
                return None;
            }
            let mut x = self.v[1][i];
            let mut y = self.v[0][j];
            if x.mate() == j {
                return None;
            }
            let k = x.width().min(y.width()).min(w);
            if x.width() > k {
                x = self.clip::<1>(i, x, k)?;
            }
            if y.width() > k {
                y = self.clip::<0>(j, y, k)?;
            }
            let word = d.join(x.word(), y.word())?;
            let a = x.mate();
            let b = y.mate();
            self.v[0][a].swap(b, word);
            self.v[1][b].swap(a, word);
            letter.front = x.next();
            main.front = y.next();
            w -= k;
        }
        Some(())
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn make(
        &mut self,
        src: &[u32],
        all: &[u32; 256],
        thin: &[u32; 256],
        n: u32,
        bands: &mut Vec<Band>,
        inline: &mut Vec<[u8; INLINE]>,
        lens: &mut Vec<u8>,
        spelling: &mut Vec<u8>,
        stats: &mut Counts,
    ) -> Option<[usize; 256]> {
        let r = src.len() / 3;
        if n < 65536 || r > 6200 || r == 0 {
            return None;
        }
        let mut ends = [[0; LEVELS]; ROWS];
        self.load(src, all, n, &mut ends);
        let mut input = Cursor::default();
        let mut output = [Cursor::default(); 256];
        for a in &mut self.v {
            a.clear();
            a.reserve((r * 3 + 256).min(CAP + 1));
            a.push(End(0));
        }
        for c in (0..256).rev() {
            if all[c] == 0 {
                continue;
            }
            let i = self.v[0].len();
            self.v[0].push(End::make(input.front, i, all[c], c, 0));
            self.v[1].push(End::make(0, i, all[c], c, 0));
            input.front = i;
            output[c].front = i;
        }
        bands.clear();
        spelling.clear();
        begin_inline(0, inline, lens);
        inline.reserve(r * 2);
        lens.reserve(r * 2);
        let mut d = Values { inline, lens };
        let mut rev = false;
        for h in (0..LEVELS).rev() {
            let n = self.ops[h].len();
            if n == 0 {
                continue;
            }
            if rev {
                for j in (0..n).rev() {
                    let e = self.ops[h][j];
                    let a = (e.letter_width & 255) as usize;
                    self.apply(
                        &mut input,
                        &mut output[a],
                        ends[MAIN][h],
                        ends[a][h],
                        e.letter_width >> 8,
                        &mut d,
                    )?;
                    ends[MAIN][h] = e.l;
                    ends[a][h] = e.f;
                }
            } else {
                for j in 0..n {
                    let e = self.ops[h][j];
                    let a = (e.letter_width & 255) as usize;
                    self.apply(
                        &mut input,
                        &mut output[a],
                        e.l,
                        e.f,
                        e.letter_width >> 8,
                        &mut d,
                    )?;
                }
            }
            self.close::<0>(&mut input);
            for y in &mut output {
                self.close::<1>(y);
            }
            rev = !rev;
        }
        let m = stats.retained as u32;
        let mut at = if rev { m } else { 0 };
        let mut k = input.front;
        while k != 0 {
            let x = self.v[0][k];
            if rev {
                at -= x.width();
            }
            self.v[0][k] = End(at as u64);
            if !rev {
                at += x.width();
            }
            k = x.next();
        }
        if at != (if rev { 0 } else { m }) {
            return None;
        }
        let mut cursors = [0; 256];
        let mut area = 0u64;
        let mut entries = 0;
        for c in 0..256 {
            cursors[c] = bands.len();
            let mut j = output[c].front;
            let mut p = if rev { entries + thin[c] } else { entries };
            while j != 0 {
                let x = self.v[1][j];
                let id = x.word();
                if d.lens[id] == PENDING {
                    d.spell(id, spelling, &mut self.stack, n as usize)?;
                }
                let len = if d.lens[id] == LONG {
                    long_word(&d.inline[id], spelling).len()
                } else {
                    d.lens[id] as usize
                };
                area += x.width() as u64 * len as u64;
                let dst = self.v[0][x.mate()].0 as u32;
                let end = if rev { p } else { p + x.width() };
                bands.push(Band::new(end, dst, id as u32));
                if rev {
                    p -= x.width();
                } else {
                    p += x.width();
                }
                j = x.next();
            }
            if rev {
                bands[cursors[c]..].reverse();
            }
            if p != (if rev { entries } else { entries + thin[c] }) {
                return None;
            }
            entries += thin[c];
        }
        if entries != m || area != u64::from(n) {
            return None;
        }
        stats.steps = d.lens.len() - 256;
        stats.rules = stats.steps;
        stats.thick_area = (n - m) as usize;
        #[cfg(audit)]
        eprintln!(
            "level {n} {r} {m} {} {} {} {}",
            stats.steps,
            bands.len(),
            self.v[0].len() - 1,
            spelling.len()
        );
        Some(cursors)
    }
}
struct Values<'a> {
    inline: &'a mut Vec<[u8; INLINE]>,
    lens: &'a mut Vec<u8>,
}
impl Values<'_> {
    #[inline(always)]
    fn join(&mut self, i: usize, j: usize) -> Option<usize> {
        let id = self.lens.len();
        if id > CAP {
            return None;
        }
        let l = self.lens[i];
        let k = l + self.lens[j];
        if k <= 16 {
            let a = u128::from_le_bytes(self.inline[i]);
            let b = u128::from_le_bytes(self.inline[j]);
            self.inline
                .push((a | (b << (u32::from(l) * 8))).to_le_bytes());
            self.lens.push(k);
        } else {
            let v = i as u128 | ((j as u128) << 16);
            self.inline.push(v.to_le_bytes());
            self.lens.push(PENDING);
        }
        Some(id)
    }
    fn spell(
        &mut self,
        id: usize,
        b: &mut Vec<u8>,
        stack: &mut Vec<u16>,
        limit: usize,
    ) -> Option<()> {
        stack.clear();
        stack.push(id as u16);
        let begin = b.len();
        while let Some(q) = stack.pop() {
            let i = q as usize;
            let t = self.inline[i];
            let h = self.lens[i];
            if h == PENDING {
                stack.push(u16::from_le_bytes([t[2], t[3]]));
                stack.push(u16::from_le_bytes([t[0], t[1]]));
            } else if h == LONG {
                let x = u32::from_le_bytes(t[..4].try_into().unwrap()) as usize;
                let y = u32::from_le_bytes(t[4..8].try_into().unwrap()) as usize;
                b.extend_from_within(x..y);
            } else {
                b.extend_from_slice(&t[..h as usize]);
            }
            if b.len() > limit {
                return None;
            }
        }
        self.inline[id] = long_slot(begin as u32, b.len() as u32);
        self.lens[id] = LONG;
        Some(())
    }
}
