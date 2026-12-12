use super::{long_word, outq, Band, INLINE, LONG};

const BITS: usize = 18;
const MASK: u64 = (1 << BITS) - 1;
const SHIFT: usize = 10;
const STEP: usize = 1 << SHIFT;
const MAX: usize = 1 << (BITS - SHIFT);
const K: usize = 8;
const B: usize = 32;
#[derive(Default)]
struct List {
    ids: Vec<u16>,
    packets: Vec<u64>,
    count: usize,
    used: usize,
}
pub(super) struct Book {
    table: Vec<u64>,
    seed: [u64; MAX],
    list: [List; MAX],
    order: [usize; MAX],
    residue: usize,
    num: usize,
    pub(super) ready: bool,
}
impl Default for Book {
    fn default() -> Self {
        Self {
            table: Vec::new(),
            seed: [0; MAX],
            list: std::array::from_fn(|_| List::default()),
            order: [0; MAX],
            residue: 0,
            num: 0,
            ready: false,
        }
    }
}
#[inline(always)]
fn width(p: u64) -> usize {
    // Nonzero, ceil log capacity included in the record.
    ((63 - p.leading_zeros()) * 3 >> 5) as usize
}
#[inline(always)]
fn unpack(p: u64) -> [u16; 4] {
    #[cfg(all(target_arch = "x86_64", target_feature = "bmi2"))]
    {
        // SAFETY: BMI2 is required by this experimental build. No memory operands.
        let v = unsafe { core::arch::x86_64::_pdep_u64(p, 0x07ff07ff07ff07ff) };
        [
            v as u16,
            (v >> 16) as u16,
            (v >> 32) as u16,
            (v >> 48) as u16,
        ]
    }
    #[cfg(not(all(target_arch = "x86_64", target_feature = "bmi2")))]
    {
        std::array::from_fn(|j| ((p >> (j * 11)) & 2047) as u16)
    }
}
impl List {
    #[inline(always)]
    fn accept(&mut self, p: &[u64; B], last: bool) -> usize {
        let len = if last {
            p.iter().position(|v| *v == 1).unwrap_or(B)
        } else {
            B
        };
        let old = self.count;
        self.used += len;
        if cfg!(late) {
            self.packets.extend_from_slice(&p[..len]);
            self.count += p[..len].iter().map(|x| width(*x)).sum::<usize>();
        } else {
            let need = old + 4 * B;
            if self.ids.len() < need {
                self.ids.resize(need.max(2 * self.ids.len()), 0);
            }
            let mut pos = old;
            for &x in &p[..len] {
                self.ids[pos..pos + 4].copy_from_slice(&unpack(x));
                pos += width(x);
            }
            self.count = pos;
        }
        self.count - old
    }
}
impl Book {
    #[inline(always)]
    pub(super) fn put(&mut self, mut dst: usize, src: &[u8], epoch: usize, w: u32) {
        let b = w as u64;
        for z in src.chunks_exact(2) {
            let u = epoch + u16::from_le_bytes([z[0], z[1]]) as usize;
            let mut r = self.table[u];
            if cfg!(idle) || r >= (1u64 << (BITS + 44)) {
                r = (1 << BITS) | u as u64;
            }
            let payload = ((r >> BITS) << 11) | b;
            let next = (payload << BITS) | (r & MASK);
            if dst & (STEP - 1) == self.residue {
                self.seed[dst >> SHIFT] = next;
            } else {
                self.table[dst] = next;
            }
            dst += 1;
        }
    }
    #[inline(never)]
    pub(super) fn build<const CHUNK: usize, const STRIDE: usize>(
        &mut self,
        out: &[u8],
        spill: &outq::Spill,
        heads: &outq::Heads,
        bands: &[Band],
        cursors: &[usize; 256],
        m: usize,
        mark: u32,
    ) -> bool {
        if !(STEP * K..=(1 << BITS)).contains(&m) {
            return false;
        }
        self.residue = mark as usize & (STEP - 1);
        self.num = 1 + (m - 1 - self.residue) / STEP;
        self.table.resize(m, 0);
        for (i, e) in self.table.iter_mut().enumerate() {
            *e = (1 << BITS) | i as u64;
        }
        let mut t = 0;
        for a in 0..256 {
            let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
            let rows = &bands[cursors[a]..end];
            if rows.is_empty() {
                continue;
            }
            let mut cursor = outq::ReaderOf::<CHUNK, STRIDE>::new(out, spill, heads, a);
            for &b in rows {
                let h = b.end() as usize;
                cursor.extend_packets(self, b.dst() as usize, h - t, b.code());
                t = h;
            }
        }
        self.segments(m, mark as usize)
    }
    #[inline(never)]
    fn segments(&mut self, m: usize, mark: usize) -> bool {
        let mut finish = [MAX; MAX];
        let mut cursor: [u64; K] = std::array::from_fn(|j| self.seed[j]);
        let mut lane: [usize; K] = std::array::from_fn(|j| j);
        let mut next = K;
        let (mut total, mut left, mut advances) = (0, self.num, 0usize);
        let mut tile = [[0u64; B]; K];
        for q in &mut self.list[..self.num] {
            q.packets.clear();
            q.count = 0;
            q.used = 0;
        }
        while left > 0 && total <= m {
            advances += K * B;
            for j in 0..B {
                for h in 0..K {
                    let r = cursor[h];
                    tile[h][j] = r >> BITS;
                    cursor[h] = self.table[(r & MASK) as usize];
                }
            }
            for h in 0..K {
                let i = lane[h];
                if i == MAX {
                    continue;
                }
                let done = (cursor[h] >> BITS) == 1;
                total += self.list[i].accept(&tile[h], done);
                if done {
                    let j = (cursor[h] & MASK) as usize;
                    if j & (STEP - 1) != self.residue || j >= m {
                        return false;
                    }
                    finish[i] = j >> SHIFT;
                    left -= 1;
                    if next < self.num {
                        cursor[h] = self.seed[next];
                        lane[h] = next;
                        next += 1;
                    } else {
                        lane[h] = MAX;
                    }
                }
            }
        }
        if total != m || left != 0 {
            return false;
        }
        let first = mark >> SHIFT;
        let mut i = first;
        for j in 0..self.num {
            self.order[j] = i;
            i = finish[i];
            if i == first && j + 1 < self.num {
                return false;
            }
        }
        if i != first {
            return false;
        }
        #[cfg(audit)]
        {
            let used = self
                .list
                .iter()
                .map(|v| v.used)
                .take(self.num)
                .sum::<usize>();
            let hold = self
                .list
                .iter()
                .map(|v| 2 * v.ids.capacity() + 8 * v.packets.capacity())
                .sum::<usize>();
            eprintln!(
                "packet {m} {mark} {} {used} {advances} {hold} {}",
                self.num,
                8 * self.table.capacity()
            );
        }
        self.ready = true;
        true
    }
    pub(super) fn render(
        &mut self,
        slots: &[[u8; INLINE]],
        lens: &[u8],
        spelling: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) {
        self.ready = false;
        out.resize(n + 16, 0);
        let mut pos = 0;
        let mut emit = |i: usize| {
            let len = lens[i] as usize;
            if (1..=16).contains(&len) {
                out[pos..pos + 16].copy_from_slice(&slots[i]);
                pos += len;
            } else {
                let x = if len == LONG as usize {
                    long_word(&slots[i], spelling)
                } else {
                    &slots[i][..len]
                };
                out[pos..pos + x.len()].copy_from_slice(x);
                pos += x.len();
            }
        };
        for &i in &self.order[..self.num] {
            let x = &self.list[i];
            if cfg!(late) {
                for &p in &x.packets {
                    let mut z = p;
                    while z > 1 {
                        emit((z & 2047) as usize);
                        z >>= 11;
                    }
                }
            } else {
                for &id in &x.ids[..x.count] {
                    emit(id as usize);
                }
            }
        }
        assert_eq!(pos, n);
        out.truncate(pos);
    }
}
