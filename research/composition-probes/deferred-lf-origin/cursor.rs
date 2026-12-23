// Lives inside bwt::pages::carry after the 16-bit version of Queue.
use super::{Input, Pages, BASES, PAGES, TILE, WORDS};

const GAP: u32 = 1 << 16;

struct Table<'a> {
    dir: &'a mut [u32],
    free: usize,
}

impl Table<'_> {
    // Crossing the end of one page consumes a new tag. This happens
    // at most 256 times per tile, counting the last empty page too.
    #[cold]
    #[inline(never)]
    fn spill(&mut self, v: u16) -> u16 {
        let next = (self.free << 7) as u16;
        let row = self.dir[(v >> 7) as usize] + v as u32 + 1;
        self.dir[self.free] = row - next as u32;
        self.free += 1;
        next
    }
    #[inline(always)]
    fn emit(&mut self, head: &mut u16, target: &mut u16) {
        let v = *head;
        *target = v;
        *head = if v & 127 == 127 { self.spill(v) } else { v + 1 };
    }
}
impl Queue {
    // A partial chronological group has one bits in its future.
    // Only the prefix of occupied positions participates in packing.
    fn collect(&mut self, data: &mut Storage) {
        let end = self.next;
        let group = end >> 6;
        data.live[group] &= (1u64 << (end & 63)) - 1;
        data.live[group + 1..].fill(0);
        Self::pack(&mut data.values, &data.live);
        data.live = [!0; 32];
        data.live[0] = !1;
        self.ends = Self::reset();
        self.next = 256;
    }
    #[inline(never)]
    fn close(&mut self, data: &mut Storage, dir: &[u32], current: &mut [u32; 256]) {
        self.collect(data);
        data.values[0] = self.head;
        for v in &mut data.values[..256] {
            let row = dir[(*v >> 7) as usize] + *v as u32;
            let sym = (row >> 24) as usize;
            current[sym] = row;
            *v = (sym as u16) << 7;
        }
        self.head = data.values[0];
    }
}

fn open<'a>(table: &'a mut [u32], current: &[u32; 256]) -> Table<'a> {
    for (i, slot) in table[..256].iter_mut().enumerate() {
        *slot = current[i] - ((i as u32) << 7);
    }
    Table {
        dir: table,
        free: 256,
    }
}

#[cold]
#[inline(never)]
fn digits(span: &mut &[u8]) -> Result<usize, ErrorKind> {
    let (mut run, mut weight) = (0, 1u32);
    while let Some(&s @ 0..=1) = span.first() {
        if weight >= MAX_RUN_WEIGHT {
            return Err(ErrorKind::RunTooLong);
        }
        run += (s as u32 + 1) * weight;
        weight <<= 1;
        *span = &span[1..];
    }
    Ok(run as usize)
}

// SAFETY: requires AVX2 and BMI2. No validity or alphabet assumption.
#[target_feature(enable = "avx2,bmi2")]
unsafe fn emit(
    b: &crate::block::CompactSymbols,
    words: &mut [u16],
    base: &mut [u32],
) -> Result<(usize, [u32; 256]), ErrorKind> {
    let (mut q, mut data) = Queue::new();
    let mut current = std::array::from_fn(|i| ((i as u32) << 24) + GAP);
    let bytes = &b.syms.bytes;
    let mut dirs = base.chunks_exact_mut(PAGES);
    let mut table = open(dirs.next().unwrap(), &current);
    let mut end = b.max_len.min(TILE);
    let (mut cursor, mut n) = (0, 0);
    macro_rules! change {
        () => {{
            if n == b.max_len {
                return Err(ErrorKind::BlockTooLong);
            }
            q.close(&mut data, table.dir, &mut current);
            table = open(dirs.next().unwrap(), &current);
            end = (end + TILE).min(b.max_len);
        }};
    }
    for at in b
        .syms
        .pos256
        .iter()
        .map(|&x| Some(x as usize))
        .chain([None])
    {
        let stop = at.unwrap_or(bytes.len());
        if at.is_some() && (stop >= bytes.len() || stop < cursor) {
            return Err(ErrorKind::Internal("unsorted pos256".into()));
        }
        let mut span = &bytes[cursor..stop];
        while let Some((&s, tail)) = span.split_first() {
            if s <= 1 {
                let run = digits(&mut span)?;
                if run > b.max_len - n {
                    return Err(ErrorKind::BlockTooLong);
                }
                let next = n + run;
                while n < next {
                    if n == end {
                        change!();
                    }
                    let count = next.min(end);
                    for slot in &mut words[n..count] {
                        table.emit(&mut q.head, slot);
                    }
                    n = count;
                }
            } else {
                if n == end {
                    change!();
                }
                // SAFETY: caller supplies the ISA and s>=2.
                unsafe {
                    q.shift(&mut data, s - 1);
                }
                table.emit(&mut q.head, &mut words[n]);
                n += 1;
                span = tail;
            }
        }
        if at.is_some() {
            if n == end {
                change!();
            }
            // SAFETY: same target features. This patch denotes rank 255.
            unsafe {
                q.shift(&mut data, 255);
            }
            table.emit(&mut q.head, &mut words[n]);
            n += 1;
            cursor = stop + 1;
        }
    }
    q.close(&mut data, table.dir, &mut current);
    Ok((n, current))
}

impl Pages {
    #[inline(never)]
    pub(crate) fn direct(&mut self, b: &crate::block::CompactSymbols) -> Result<usize, ErrorKind> {
        assert!(b.max_len <= 900000);
        assert!(is_x86_feature_detected!("avx2") && is_x86_feature_detected!("bmi2"));
        self.words.resize(WORDS, 0);
        self.base.resize(BASES, 0);
        self.n = 0;
        // SAFETY: both target features checked above.
        let (n, ends) = unsafe { emit(b, &mut self.words, &mut self.base) }?;
        let mut counts = [0u32; 256];
        let mut duplicate = false;
        for (&e, &c) in ends.iter().zip(&b.seq_to_unseq) {
            let freq = (e & 0x00ff_ffff) - GAP;
            let old = &mut counts[c as usize];
            duplicate |= freq != 0 && *old != 0;
            *old += freq;
        }
        if duplicate {
            // Two names map to one used byte. Reconstruct its stable
            // order with explicit bytes, including the tiny block case.
            let mut ll = Vec::new();
            // SAFETY: both target features checked above.
            unsafe { super::column(b, &mut ll, &mut counts) }?;
            if n >= 131072 {
                assert!(self.construct(n, &counts, Input::Column(&ll)));
            } else {
                let mut t = crate::bwt::TVector::new();
                assert!(crate::bwt::build_lf(&ll, &counts, &mut t));
                *self = Self::from_lf(&t.0);
            }
            return Ok(n);
        }
        let mut sum = 0u32;
        let starts = counts.map(|k| {
            let a = sum;
            sum += k;
            a
        });
        let delta: [u32; 256] = std::array::from_fn(|i| {
            let byte = b.seq_to_unseq[i] as u32;
            ((byte << 24) | starts[byte as usize]).wrapping_sub(((i as u32) << 24) + GAP)
        });
        for v in &mut self.base[..n.div_ceil(TILE) * PAGES] {
            *v = v.wrapping_add(delta[(*v >> 24) as usize]);
        }
        self.n = n;
        Ok(n)
    }
}
