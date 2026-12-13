// Immediate flat spelling arena (adapted from 0fd17c492740:research/synthesis/widths/arena.rs).
// Append-only 512 KiB + 32 B guarded tape per worker; no expression store, expansion stack,
// or dictionary hashing. Overrun latches `failed` and falls back to Segmented on pristine runs.

const FLAT_SPACE: usize = 1 << 19;
const FLAT_MASK: u32 = FLAT_SPACE as u32 - 1;
const FLAT_ESC: usize = 8191;

#[inline(always)]
fn flat_atom(c: u8) -> u32 {
    FLAT_SPACE as u32 | u32::from(c)
}

struct Flat<'a> {
    v: &'a mut [u8],
    stop: usize,
    failed: bool,
}

impl<'a> Flat<'a> {
    fn create(v: &'a mut Vec<u8>) -> Self {
        if v.len() < FLAT_SPACE + 32 {
            v.resize(FLAT_SPACE + 32, 0);
            for (x, b) in v[..256].iter_mut().enumerate() {
                *b = x as u8;
            }
        }
        Self {
            v,
            stop: 256,
            failed: false,
        }
    }

    #[inline(always)]
    fn get(&self, x: u32) -> (usize, usize) {
        let p = (x & FLAT_MASK) as usize;
        let n = (x >> 19) as usize;
        if n >= FLAT_ESC {
            let big = u32::from_le_bytes(self.v[p - 4..p].try_into().unwrap());
            (p, big as usize)
        } else {
            (p, n)
        }
    }

    #[inline(always)]
    fn fail(&mut self) -> u32 {
        self.failed = true;
        0
    }

    #[inline(always)]
    fn put(&mut self, x: u32, y: u32) -> u32 {
        if x == 0 {
            return y;
        }
        if y == 0 {
            return x;
        }
        let (a, m) = self.get(x);
        let (b, n) = self.get(y);
        let len = m + n;
        let prefix = if len >= FLAT_ESC { 4 } else { 0 };
        let stop = self.stop + len + prefix;
        if stop > FLAT_SPACE {
            return self.fail();
        }
        let p = self.stop + prefix;
        self.stop = stop;
        if prefix != 0 {
            self.v[p - 4..p].copy_from_slice(&(len as u32).to_le_bytes());
        }
        if m <= 16 && n <= 16 {
            let u: [u8; 16] = self.v[a..a + 16].try_into().unwrap();
            let w: [u8; 16] = self.v[b..b + 16].try_into().unwrap();
            self.v[p..p + 16].copy_from_slice(&u);
            self.v[p + m..p + m + 16].copy_from_slice(&w);
        } else {
            self.v.copy_within(a..a + m, p);
            self.v.copy_within(b..b + n, p + m);
        }
        ((len.min(FLAT_ESC) as u32) << 19) | p as u32
    }

    #[inline(always)]
    fn seal(&mut self, x: u32, c: u8, slots: &mut Vec<[u8; INLINE]>, lens: &mut Vec<u8>) -> u32 {
        let (p, n) = self.get(x);
        if n == 0 {
            return c as u32;
        }
        let code = lens.len();
        if n < INLINE {
            let mut arr: [u8; INLINE] = self.v[p..p + INLINE].try_into().unwrap();
            arr[n] = c;
            slots.push(arr);
            lens.push((n + 1) as u8);
        } else {
            let mut arr = super::long_slot(p as u32, (p + n) as u32);
            arr[8] = c;
            slots.push(arr);
            lens.push(LONG);
        }
        code as u32
    }
}
