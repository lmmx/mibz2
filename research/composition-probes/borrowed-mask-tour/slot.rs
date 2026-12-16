
// Same Slot8 and thin counts used in construct_first_slot8. Here the
// producer names a full width, so take_thick has no continuation to read.
struct Complete<'a> {
    out: &'a mut [u8],
    st: StripState<'a>,
    meta: outq::OutQMeta<'a, { outq::CHUNK }, { outq::STRIDE }>,
    slots: [outq::Slot8; 256],
    m: u32,
    pos: u32,
    p: u32,
    runs: usize,
    rejected: bool,
    previous: Option<u8>,
}

impl Complete<'_> {
    #[inline(never)]
    fn write<const SIMPLE: bool>(&mut self, batch: &[u32]) -> u64 {
        let mut m = self.m;
        let mut pos = self.pos;
        let p = self.p;
        let out = &mut *self.out;
        let slots = &mut self.slots;
        let meta = &mut self.meta;
        let st = &mut self.st;
        for &v in batch {
            let a = (v >> 24) as usize;
            let w = v & 0xffffff;
            if w <= LIMIT {
                if !SIMPLE && p.wrapping_sub(pos) < w {
                    st.mark = m + (p - pos);
                    st.mark_byte = a as u8;
                }
                let s = slots[a];
                let next = s.cur + 2*w;
                if next <= s.end && (SIMPLE || (m & (outq::EPOCH - 1))+w < outq::EPOCH) {
                    let i = s.cur as usize;
                    outq::write_iota16(&mut out[i..i+32], m as u16);
                    slots[a].cur = next;
                } else {
                    meta.push_slow(out, slots, a, m, w);
                }
                m += w;
                pos += w;
            } else {
                (_,m,pos) = take_thick(&[],0,0,w,a,p,out,slots,meta,st,m,pos);
            }
        }
        self.m = m;
        self.runs += batch.len();
        let rows = pos - self.pos;
        self.pos = pos;
        rows.into()
    }
}

impl crate::runs::fold::Sink for Complete<'_> {
    fn batch(&mut self, batch: &[u32], injective: bool) -> u64 {
        if !injective || self.rejected {
            self.rejected = true;
            return batch.iter().map(|&v| (v & 0xffffff) as u64).sum();
        }
        self.previous = batch.last().map(|&v| (v >> 24) as u8);
        // No later mark if already past p. An empty tight bound is
        // unnecessary because the ordinary loop checks p otherwise.
        if self.pos > self.p && (self.m & (outq::EPOCH-1)) + batch.len() as u32 * LIMIT < outq::EPOCH {
            self.write::<true>(batch)
        } else {
            self.write::<false>(batch)
        }
    }

    fn run(&mut self, byte: u8, width: u32) {
        if width == 0 { return; }
        if width >= 1<<24 || self.previous == Some(byte) || self.rejected {
            self.rejected = true;
            return;
        }
        self.previous = Some(byte);
        self.write::<false>(&[(u32::from(byte)<<24) | width]);
    }
}
