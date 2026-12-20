//! Ordered RLE1 + CRC summaries, corresponding to Decoder.Lane.Summary.
//! The raw prefix is unbounded. Only finalization may reject a pending count.
#![forbid(unsafe_code)]

use crate::{crc, rle, Kernels};

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Phase {
    last: u8,
    streak: u8,
}

impl Phase {
    pub fn pending(self) -> bool {
        self.streak == 4
    }

    fn extend(&mut self, raw: &[u8], out: &mut Vec<u8>) {
        for &c in raw {
            if self.pending() {
                out.resize(out.len() + usize::from(c), self.last);
                *self = Phase::default();
            } else {
                self.streak = if self.last == c { self.streak + 1 } else { 1 };
                self.last = c;
                out.push(c);
            }
        }
    }
}

type Map = [u32; 32];

fn linear(m: &Map, mut x: u32) -> u32 {
    let mut y = 0;
    while x != 0 {
        y ^= m[x.trailing_zeros() as usize];
        x &= x - 1;
    }
    y
}

pub struct Shift([Map; 32]);

impl Shift {
    pub fn new() -> Self {
        // Column i is the effect on bit i of appending 2^j zero bytes.
        let mut m = [[0; 32]; 32];
        m[0] = std::array::from_fn(|i| crc::update_bytewise(1u32 << i, &[0]));
        for j in 1..32 {
            m[j] = m[j - 1].map(|x| linear(&m[j - 1], x));
        }
        Self(m)
    }

    fn by(&self, mut x: u32, n: usize) -> u32 {
        let mut len = u32::try_from(n).unwrap();
        while len != 0 {
            x = linear(&self.0[len.trailing_zeros() as usize], x);
            len &= len - 1;
        }
        x
    }
}

fn reset(t: &[u8]) -> bool {
    t[0] != t[1] && t[1] != t[2]
}

#[derive(Default)]
enum Payload {
    #[default]
    Replay,
    Clean,
    Expanded(std::ops::Range<usize>),
}

#[derive(Default)]
pub struct Summary {
    pub raw: Vec<u8>,
    pub len: usize,
    pub head: usize,
    tail: Payload,
    exit: Phase,
    contribution: u32,
}

impl Summary {
    pub fn prepare(&mut self, expanded: &mut Vec<u8>, k: Kernels) {
        let all = &self.raw[..self.len];
        let Some(i) = all.windows(3).position(reset) else {
            self.head = self.len;
            self.tail = Payload::Replay;
            return;
        };
        // The third byte z is emitted as a fresh literal whatever came before x,y.
        self.head = i + 2;
        let tail = &all[self.head..];
        if let Some(c) = crc::try_update_clean_rle1_with(0, tail, k) {
            self.contribution = c;
            self.tail = Payload::Clean;
            let last = tail[tail.len() - 1];
            self.exit = Phase {
                last,
                streak: tail.iter().rev().take_while(|&&v| v == last).count() as u8,
            };
            debug_assert!((1..=3).contains(&self.exit.streak));
            return;
        }
        let start = expanded.len();
        // The second reset is optional. It gives the outgoing phase of
        // the vectorized prefix without guessing from its trailing bytes.
        let mut exit = Phase::default();
        let mut end = 0;
        if let Some(j) = tail.windows(3).rposition(reset) {
            end = j + 3;
            rle::unrle(&tail[..end], expanded, k).unwrap();
            exit = Phase {
                last: tail[end - 1],
                streak: 1,
            };
        }
        exit.extend(&tail[end..], expanded);
        self.exit = exit;
        self.contribution = crc::update_with(0, &expanded[start..], k);
        self.tail = Payload::Expanded(start..expanded.len());
    }

    pub fn join(
        &self,
        reg: &mut u32,
        q: &mut Phase,
        dst: &mut Vec<u8>,
        expanded: &[u8],
        shift: &Shift,
    ) {
        let start = dst.len();
        q.extend(&self.raw[..self.head], dst);
        *reg = crc::update_bytewise(*reg, &dst[start..]);
        let bytes = match &self.tail {
            Payload::Replay => return,
            Payload::Clean => &self.raw[self.head..self.len],
            Payload::Expanded(span) => &expanded[span.clone()],
        };
        dst.extend_from_slice(bytes);
        *q = self.exit;
        *reg = shift.by(*reg, bytes.len()) ^ self.contribution;
    }
}
