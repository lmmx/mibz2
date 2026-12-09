#![forbid(unsafe_code)]

//! Independent scalar right-end Cells simulator for step-by-step geometry and spelling parity checks.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BandSnapshot {
    pub width: u32,
    pub marked: bool,
    pub word: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeometrySnapshot {
    pub top: Vec<BandSnapshot>,
    pub bot: Vec<BandSnapshot>,
}

/// Initial letter decomposition matching `src/cells.rs` (`census` / `slots`) byte-for-byte.
#[allow(dead_code)]
pub struct InitialLetters {
    pub n: usize,
    pub bytes: Vec<u8>,      // top order bytes, len r
    pub widths: Vec<u32>,    // top order widths, len r
    pub marked_t: usize,     // top index of the unique width-1 marked letter
    pub b_to_t: Vec<u32>,    // bottom index -> top index (stable sort by byte)
    pub t_to_b: Vec<u32>,    // top index -> bottom index
}

pub fn build_initial_letters(recs: &[u16], n: usize, p: u32) -> InitialLetters {
    let mut cnt = [0u32; 257];
    let mut prev = 256usize;
    let mut row = 0u32;
    let mut start = 0u32;
    let mut at = 0usize;
    let mut at_start = 0u32;
    for (i, &rec) in recs.iter().enumerate() {
        let c = (rec >> 8) as usize;
        let len = (rec & 0xFF) as u32;
        if c != prev {
            cnt[c + 1] += 1;
            start = row;
        }
        prev = c;
        if p.wrapping_sub(row) < len {
            at = i;
            at_start = start;
        }
        row += len;
    }
    assert_eq!(row as usize, n);
    let cz = (recs[at] >> 8) as usize;
    let mut ia = at;
    let mut ib = at + 1;
    while ia > 0 && (recs[ia - 1] >> 8) as usize == cz {
        ia -= 1;
    }
    while ib < recs.len() && (recs[ib] >> 8) as usize == cz {
        ib += 1;
    }
    let total: u32 = recs[ia..ib].iter().map(|&x| (x & 0xFF) as u32).sum();
    let off = p - at_start;
    cnt[cz + 1] += u32::from(off > 0) + u32::from(total - off > 1);
    for k in 0..256 {
        cnt[k + 1] += cnt[k];
    }
    let r = cnt[256] as usize;
    let mut bytes = Vec::with_capacity(r);
    let mut widths = Vec::with_capacity(r);
    let mut b_to_t = vec![0u32; r];
    let mut t_to_b = vec![0u32; r];
    let mut marked_t = 0usize;

    let mut push_letter = |lam: u32, c: usize, is_mark: bool| {
        let t = bytes.len();
        let b = cnt[c] as usize;
        cnt[c] += 1;
        bytes.push(c as u8);
        widths.push(lam);
        b_to_t[b] = t as u32;
        t_to_b[t] = b as u32;
        if is_mark {
            marked_t = t;
        }
    };

    let nrec = recs.len();
    let mut i = 0;
    while i < nrec {
        if i == ia {
            if off > 0 {
                push_letter(off, cz, false);
            }
            push_letter(1, cz, true);
            if total - off > 1 {
                push_letter(total - off - 1, cz, false);
            }
            i = ib;
            continue;
        }
        let rec = recs[i];
        let c = (rec >> 8) as usize;
        let mut lam = (rec & 0xFF) as u32;
        i += 1;
        while i < nrec && (recs[i] >> 8) as usize == c {
            lam += (recs[i] & 0xFF) as u32;
            i += 1;
        }
        push_letter(lam, c, false);
    }
    assert_eq!(bytes.len(), r);

    InitialLetters {
        n,
        bytes,
        widths,
        marked_t,
        b_to_t,
        t_to_b,
    }
}

/// Scalar comparator preserving explicit top and bottom band orders and byte spellings.
pub struct ScalarSim {
    pub top: Vec<usize>, // band IDs in top order (left to right; rightmost is last)
    pub bot: Vec<usize>, // band IDs in bottom order (left to right; rightmost is last)
    pub widths: Vec<u32>,
    pub marked: Vec<bool>,
    pub words: Vec<Vec<u8>>,
    pub cuts: usize,
    pub closed_unmarked: usize,
    pub done_word: Option<Vec<u8>>,
}

impl ScalarSim {
    pub fn new(init: &InitialLetters) -> Self {
        let r = init.bytes.len();
        let top = (0..r).collect();
        let bot = init.b_to_t.iter().map(|&t| t as usize).collect();
        let widths = init.widths.clone();
        let mut marked = vec![false; r];
        marked[init.marked_t] = true;
        let words = init.bytes.iter().map(|&c| vec![c]).collect();
        Self {
            top,
            bot,
            widths,
            marked,
            words,
            cuts: 0,
            closed_unmarked: 0,
            done_word: None,
        }
    }

    /// Advance by one elementary action (either one self-closure or one cut).
    /// Returns true if done (marked band closed).
    pub fn step_one(&mut self) -> bool {
        if self.done_word.is_some() {
            return true;
        }
        let a = *self.top.last().unwrap();
        let b = *self.bot.last().unwrap();
        if a == b {
            if self.marked[a] {
                self.done_word = Some(self.words[a].clone());
                return true;
            }
            self.top.pop();
            self.bot.pop();
            self.closed_unmarked += 1;
            return false;
        }
        let ra = self.widths[a];
        let rb = self.widths[b];
        let mut cw = Vec::with_capacity(self.words[a].len() + self.words[b].len());
        cw.extend_from_slice(&self.words[a]);
        cw.extend_from_slice(&self.words[b]);
        let cm = self.marked[a] || self.marked[b];
        self.cuts += 1;

        if ra == rb {
            // Tie: a disappears from top, b disappears from bot; new cell sits at b's top place & a's bot place.
            self.top.pop();
            self.bot.pop();
            let pos_a_bot = self.bot.iter().position(|&id| id == a).unwrap();
            self.bot[pos_a_bot] = b;
            self.widths[b] = ra;
            self.marked[b] = cm;
            self.words[b] = cw;
        } else if ra > rb {
            // Top wins: b moves from end of bot to immediately after a in bot.
            self.widths[a] = ra - rb;
            self.bot.pop();
            let pos_a_bot = self.bot.iter().position(|&id| id == a).unwrap();
            self.bot.insert(pos_a_bot + 1, b);
            self.marked[b] = cm;
            self.words[b] = cw;
        } else {
            // Bottom wins: a moves from end of top to immediately after b in top.
            self.widths[b] = rb - ra;
            self.top.pop();
            let pos_b_top = self.top.iter().position(|&id| id == b).unwrap();
            self.top.insert(pos_b_top + 1, a);
            self.marked[a] = cm;
            self.words[a] = cw;
        }
        false
    }

    pub fn snapshot(&self) -> GeometrySnapshot {
        let top = self
            .top
            .iter()
            .map(|&id| BandSnapshot {
                width: self.widths[id],
                marked: self.marked[id],
                word: self.words[id].clone(),
            })
            .collect();
        let bot = self
            .bot
            .iter()
            .map(|&id| BandSnapshot {
                width: self.widths[id],
                marked: self.marked[id],
                word: self.words[id].clone(),
            })
            .collect();
        GeometrySnapshot { top, bot }
    }
}
