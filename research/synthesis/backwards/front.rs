/// Log the local names while MTF has the byte and width in hand.
/// Keep the normal records too. They are still owed on refusal.
#[derive(Default)]
pub(crate) struct Opening {
    local: Tape,
    strips: Vec<u32>,
    first: First,
    p: u32,
    wide: u32,
    previous: u16,
    strict: bool,
    pub(crate) ready: bool,
}
impl Opening {
    pub(crate) fn start(&mut self, p: u32) {
        self.ready = false;
        self.first = First::default();
        self.first.mark = p;
        self.p = p;
        self.wide = 0;
        self.strips.clear();
        self.previous = 256;
        self.strict = true;
    }
    #[inline(always)]
    fn thin(&mut self, c: u8, w: u32) -> bool {
        let a = c as usize;
        let f = &mut self.first;
        if f.m >= 900000 {
            return false;
        }
        self.local.put(f.m, (a as u32) << 24 | f.thin[a], w);
        f.thin[a] += w;
        f.m += w;
        true
    }
    #[inline(always)]
    fn strip(&mut self, c: u8, w: u32) {
        let a = c as usize;
        let f = &mut self.first;
        self.strips.extend_from_slice(&[
            f.m + self.wide,
            f.thin[a] + f.thick_rows[a],
            (w << 8) | c as u32,
        ]);
        self.wide += w;
        f.thick[a] += 1;
        f.thick_rows[a] += w;
    }
    #[cold]
    #[inline(never)]
    fn long(&mut self, c: u8, w: u32) -> bool {
        if w > 900000 || self.wide > 900000 {
            return false;
        }
        let pos = self.first.m + self.wide;
        let p = self.p;
        if p.wrapping_sub(pos) >= w {
            self.strip(c, w);
            if pos < p {
                self.first.mark = p - self.wide;
            }
        } else {
            if pos < p {
                self.strip(c, p - pos);
            }
            self.first.mark = self.first.m;
            if !self.thin(c, 1) {
                return false;
            }
            if p + 1 < pos + w {
                self.strip(c, pos + w - p - 1);
            }
        }
        true
    }
    #[inline(always)]
    pub(crate) fn record(&mut self, c: u8, w: u32) -> bool {
        self.strict &= self.previous != c as u16;
        self.previous = c as u16;
        self.first.runs += 1;
        if w <= LIMIT {
            self.thin(c, w)
        } else {
            self.long(c, w)
        }
    }
    pub(crate) fn counts(&self) -> [u32; 256] {
        std::array::from_fn(|a| self.first.thin[a] + self.first.thick_rows[a])
    }
    pub(super) fn applies(&self, n: usize, p: u32) -> bool {
        self.ready && self.strict && n == (self.first.m + self.wide) as usize && self.p == p
    }
}
