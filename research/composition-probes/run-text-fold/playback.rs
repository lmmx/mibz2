//! M3. A cut only records a terminal ordinal. It need not know any text
//! position. Recover cyclic order with sticky endpoints, then spell once.
use super::*;

const STOP: u32 = 1 << 31;
const LANES: usize = 4;
const BATCH: usize = 16;
const CUTS: usize = 32;

#[derive(Clone, Copy, Default)]
struct Piece {
    lane: usize,
    start: usize,
    end: usize,
    next: usize,
}
#[derive(Default)]
pub struct Playback {
    tapes: [Vec<u16>; LANES],
    pieces: [Piece; CUTS],
    order: [usize; CUTS],
    batches: usize,
}
impl Playback {
    pub fn space(&self) -> usize {
        self.tapes.iter().map(mem).sum::<usize>() + std::mem::size_of::<Self>()
    }
    pub fn batches(&self) -> usize {
        self.batches
    }
    // The next pointer of a marker is its own physical address. Thus
    // absorption during a batch is detectable in its final state alone.
    #[inline(always)]
    fn batch(&mut self, prog: &[u32], cur: &mut [u32; LANES]) {
        let mut codes = [[0u16; BATCH]; LANES];
        for i in 0..BATCH {
            for a in 0..LANES {
                let x = cur[a];
                codes[a][i] = (x >> 18) as u16;
                cur[a] = prog[(x & DST) as usize];
            }
        }
        for a in 0..LANES {
            self.tapes[a].extend_from_slice(&codes[a])
        }
    }
    #[inline(never)]
    pub fn walk<const S: usize>(&mut self, b: &mut Book<16>) -> bool {
        assert!((LANES..=CUTS).contains(&S));
        let m = b.m as usize;
        if m < S || b.words.len() > 8192 {
            return false;
        }
        for t in &mut self.tapes {
            t.clear();
            t.reserve(m.div_ceil(LANES))
        }
        self.batches = 0;
        let mut saved = [0u32; CUTS];
        let mut positions = [0usize; CUTS];
        for j in 0..S {
            let y = ((b.initial.y as usize + j * m / S) % m) as u32;
            let c = b.group.partition_point(|&a| a <= y) as u32 - 1;
            let addr = y + 15 * c;
            positions[j] = addr as usize;
            saved[j] =
                std::mem::replace(&mut b.prog[addr as usize], STOP | ((j as u32) << 18) | addr);
        }
        let mut cur = [0; LANES];
        cur.copy_from_slice(&saved[..LANES]);
        let mut runs = [0, 1, 2, 3];
        let mut issued = LANES;
        let mut done = 0;
        let mut total = 0;
        for i in 0..LANES {
            self.pieces[i] = Piece {
                lane: i,
                ..Piece::default()
            }
        }
        while done < S && self.batches < m / BATCH + S {
            self.batch(&b.prog, &mut cur);
            self.batches += 1;
            if cur.iter().fold(0, |x, y| x | y) & STOP == 0 {
                continue;
            }
            for a in 0..LANES {
                let j = runs[a];
                if j == S || cur[a] & STOP == 0 {
                    continue;
                }
                let t = &self.tapes[a];
                let mut end = t.len();
                while end > t.len() - BATCH && t[end - 1] >= 8192 {
                    end -= 1
                }
                let p = &mut self.pieces[j];
                p.end = end;
                p.next = (cur[a] >> 18) as usize & 8191;
                total += end - p.start;
                done += 1;
                if issued < S {
                    runs[a] = issued;
                    self.pieces[issued] = Piece {
                        lane: a,
                        start: t.len(),
                        ..Piece::default()
                    };
                    cur[a] = saved[issued];
                    issued += 1;
                } else {
                    runs[a] = S
                }
            }
        }
        for j in 0..S {
            b.prog[positions[j]] = saved[j]
        }
        if done != S || total != m {
            return false;
        }
        let mut k = 0;
        for i in 0..S {
            self.order[i] = k;
            k = self.pieces[k].next;
            if k == 0 && i + 1 < S {
                return false;
            }
        }
        k == 0
    }
    #[inline(never)]
    pub fn emit<const S: usize>(&self, b: &mut Book<16>, out: &mut Vec<u8>) -> bool {
        let n = b.n as usize;
        let h = b.initial.word.len as usize;
        let (_, c) = b.entry();
        let tape = b.text.len();
        let seed = b.initial.word.at as usize;
        debug_assert_eq!(tape, seed + h);
        b.text.resize(tape + 16, 0);
        out.clear();
        out.resize(n + h + 1 + 16, 0);
        out[..h].copy_from_slice(&b.text[seed..tape]);
        out[h] = c;
        let mut pos = h + 1;
        // Every terminal command is emitted once, so the full length
        // following the seed is exactly n. The last (h+1) bytes repeat it.
        for &idx in &self.order[..S] {
            let p = self.pieces[idx];
            for &code in &self.tapes[p.lane][p.start..p.end] {
                if code < 256 {
                    out[pos] = code as u8;
                    pos += 1;
                    continue;
                }
                let z = b.words[code as usize];
                let k = z.word.len as usize;
                let j = z.word.at as usize;
                if k <= 16 {
                    out[pos..pos + 16].copy_from_slice(&b.text[j..j + 16]);
                } else {
                    out[pos..pos + k].copy_from_slice(&b.text[j..j + k]);
                }
                pos += k;
                out[pos] = z.c;
                pos += 1
            }
        }
        b.text.truncate(tape);
        if pos != n + h + 1 {
            out.clear();
            return false;
        }
        out.truncate(n);
        true
    }
    pub fn spell(&mut self, b: &mut Book<16>, out: &mut Vec<u8>) -> bool {
        self.walk::<CUTS>(b) && self.emit::<CUTS>(b, out)
    }
}

#[derive(Default)]
pub struct Decoder {
    book: Book<16>,
    reader: Playback,
}
impl Decoder {
    pub fn build(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        self.book.starts(r, n, p)
    }
    pub fn spell(&mut self, out: &mut Vec<u8>) -> bool {
        self.reader.spell(&mut self.book, out)
    }
}
impl Book<16> {
    pub fn program(&self) -> &[u32] {
        &self.prog
    }
    pub fn playback_counts(&self) -> [usize; 5] {
        let mut exact = 0;
        let mut positive = 0;
        let mut long = 0;
        let mut deep = 0;
        for c in 0..256 {
            for q in self.group[c]..self.group[c + 1] {
                let id = self.prog[q as usize + 15 * c] >> 18;
                if id >= 256 {
                    let w = self.words[id as usize].word.len as usize;
                    exact += w.max(16) - w;
                    positive += 1;
                    if w > 16 {
                        long += 1;
                        deep += w
                    }
                }
            }
        }
        [
            self.initial.word.len as usize + 1,
            exact,
            positive,
            long,
            deep,
        ]
    }
}
