use std::arch::x86_64::*;

#[repr(align(64))]
struct Queue {
    slots: [[u8; 16]; 32],
    ends: __m256i,
    base: usize,
    ticker: u8,
    head: u8,
}

const fn shift_table() -> [[u8; 16]; 16] {
    let mut table = [[0u8; 16]; 16];
    let mut r = 0;
    while r < 16 {
        let mut j = 0;
        while j < 16 {
            table[r][j] = if j == 0 {
                0x80
            } else if j <= r {
                (j - 1) as u8
            } else {
                j as u8
            };
            j += 1;
        }
        r += 1;
    }
    table
}
static SHIFTS: [[u8; 16]; 16] = shift_table();

// SAFETY: All bit patterns are valid in both directions. Each array
// is exactly the width of its integer vector. No memory is borrowed.
#[inline(always)]
fn lanes(x: __m256i) -> [u8; 32] {
    unsafe { std::mem::transmute(x) }
}
#[inline(always)]
fn union(x: [u8; 32]) -> __m256i {
    unsafe { std::mem::transmute(x) }
}

impl Queue {
    fn init(a: &[u8; 256]) -> Self {
        let mut q = Self {
            slots: [[0; 16]; 32],
            ends: Self::empty(),
            base: 15,
            ticker: 0,
            head: a[0],
        };
        for (i, r) in a.chunks_exact(16).enumerate() {
            q.slots[16 + i].copy_from_slice(r);
        }
        q
    }
    #[inline(always)]
    fn empty() -> __m256i {
        union(std::array::from_fn(|i| match i {
            0 => 128,
            1..=16 => ((i * 16 - 1) as u8) ^ 128,
            _ => 127,
        }))
    }
    #[inline(never)]
    fn rebase(&mut self) {
        let p = lanes(self.ends);
        let mut hi = 512usize;
        for j in (0..32).rev() {
            let len = (p[j] ^ 128) - if j == 0 { 0 } else { p[j - 1] ^ 128 };
            let part = self.slots[j];
            self.slots.as_flattened_mut()[hi - 16..hi].copy_from_slice(&part);
            hi -= len as usize;
        }
        debug_assert_eq!(hi, 257);
        self.base = 15;
        self.ends = Self::empty();
    }
    #[inline(always)]
    fn advance(&mut self) {
        self.ticker = self.ticker.wrapping_add(1);
        if self.ticker & 15 == 0 {
            if self.ticker == 0 {
                self.rebase();
                return;
            }
            self.base -= 1;
            let mut p = lanes(self.ends);
            p.copy_within(..31, 1);
            p[0] = 128;
            self.ends = union(p);
        }
    }
    #[inline(always)]
    fn shift(&mut self, rank: u8) -> u8 {
        debug_assert!(rank > 0);
        // SAFETY: all probe builds require AVX2. Integer-array casts
        // preserve widths. The three array indices are checked.
        unsafe {
            let before = self.ends;
            let inc = _mm256_cmpgt_epi8(_mm256_set1_epi8((rank ^ 128) as i8), before);
            self.ends = _mm256_sub_epi8(before, inc);
            let j = _mm256_movemask_epi8(inc).trailing_ones() as usize;
            let pos = 15 + rank as usize - (lanes(before)[j] ^ 128) as usize;
            let part = &mut self.slots[self.base + j];
            let next = part[pos];
            let mask = std::mem::transmute::<[u8; 16], __m128i>(SHIFTS[pos]);
            let v = std::mem::transmute::<[u8; 16], __m128i>(*part);
            *part = std::mem::transmute::<__m128i, [u8; 16]>(_mm_shuffle_epi8(v, mask));
            let front = 16 - (lanes(self.ends)[0] ^ 128) as usize;
            self.slots[self.base][front] = self.head;
            self.head = next;
            self.advance();
            next
        }
    }
}
