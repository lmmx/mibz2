const SPACE: usize = 1 << 19;
const MASK: u32 = SPACE as u32 - 1;
const ESC: usize = 8191;
const ALIGN: usize = 16;
fn atom(c: u8) -> u32 {
    SPACE as u32 | u32::from(c)
}

#[derive(Default)]
struct Account {
    sum: usize,
    added: usize,
    ties: usize,
    products: usize,
    moved: usize,
    used_left: usize,
    used_right: usize,
    single: usize,
    amount: usize,
    spans: usize,
}
struct Flat<'a> {
    v: &'a mut [u8],
    stop: usize,
    failed: bool,
    audit: Account,
}

impl<'a> Flat<'a> {
    fn create(v: &'a mut Vec<u8>) -> Self {
        if v.len() < SPACE + 32 {
            v.resize(SPACE + 32, 0);
            for (x, b) in v[..256].iter_mut().enumerate() {
                *b = x as u8;
            }
        }
        Self {
            v,
            stop: 256,
            failed: false,
            audit: Account::default(),
        }
    }
    #[inline(always)]
    fn get(&self, x: u32) -> (usize, usize) {
        let p = (x & MASK) as usize;
        let n = (x >> 19) as usize;
        if n >= ESC {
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
    fn put(&mut self, x: u32, y: u32, take_x: bool, take_y: bool) -> u32 {
        let (a, m) = self.get(x);
        let (b, n) = self.get(y);
        #[cfg(audit)]
        {
            self.audit.products += usize::from(m > 0 && n > 0);
            self.audit.ties += usize::from(take_x && take_y);
            self.audit.added += if take_x { 0 } else { m };
            self.audit.added += if take_y { 0 } else { n };
            self.audit.sum += m + n;
        }
        // Shared literal addresses are the only immutable exception.
        if x == 0 && (!cfg!(unique) || take_y || n <= 1) {
            return y;
        }
        if y == 0 && (!cfg!(unique) || take_x || m <= 1) {
            return x;
        }
        let len = m + n;
        if cfg!(unique) && len < ESC {
            // Only a consumed interval may annex its own spare space.
            // Its first/last used byte always identifies the boundary page.
            if take_x && m >= 2 && ((a + m - 1) ^ (a + len - 1)) < ALIGN {
                self.v.copy_within(b..b + n, a + m);
                #[cfg(audit)]
                {
                    self.audit.used_left += 1;
                    self.audit.moved += n;
                }
                return ((len as u32) << 19) | a as u32;
            }
            if take_y && n >= 2 && m <= b % ALIGN {
                self.v.copy_within(a..a + m, b - m);
                #[cfg(audit)]
                {
                    self.audit.used_right += 1;
                    self.audit.moved += m;
                }
                return ((len as u32) << 19) | (b - m) as u32;
            }
        }
        let prefix = if len >= ESC { 4 } else { 0 };
        let bytes = len + prefix;
        let alloc = if cfg!(unique) {
            (bytes + ALIGN - 1) & !(ALIGN - 1)
        } else {
            bytes
        };
        let stop = self.stop + alloc;
        if stop > SPACE {
            return self.fail();
        }
        let p = self.stop + prefix + ((alloc - bytes) >> 1);
        self.stop = stop;
        if prefix != 0 {
            self.v[p - 4..p].copy_from_slice(&(len as u32).to_le_bytes());
        }
        if m <= 16 && n <= 16 {
            // The guards are inside v. A later allocation will overwrite
            // any unowned suffix. Extensions may use only the reserved slack.
            let u: [u8; 16] = self.v[a..a + 16].try_into().unwrap();
            let w: [u8; 16] = self.v[b..b + 16].try_into().unwrap();
            self.v[p..p + 16].copy_from_slice(&u);
            self.v[p + m..p + m + 16].copy_from_slice(&w);
        } else {
            self.v.copy_within(a..a + m, p);
            self.v.copy_within(b..b + n, p + m);
        }
        #[cfg(audit)]
        {
            self.audit.moved += len;
            self.audit.single += usize::from(m == 0 || n == 0);
        }
        ((len.min(ESC) as u32) << 19) | p as u32
    }

    fn seal(&mut self, x: u32, c: u8, slots: &mut Vec<[u8; 16]>, lens: &mut Vec<u8>) -> u32 {
        let (p, n) = self.get(x);
        if n == 0 {
            return c as u32;
        }
        #[cfg(audit)]
        {
            self.audit.spans += 1;
            self.audit.amount += n;
        }
        let code = lens.len();
        if n < 16 {
            let mut arr: [u8; 16] = self.v[p..p + 16].try_into().unwrap();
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
