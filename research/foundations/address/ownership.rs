// Final placement from public header predicates. The results are only hints.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Rule {
    Allow,
    Exact,
    Left,
    Right,
    Fail,
}
#[derive(Clone, Copy)]
struct Slot {
    base: usize,
    width: usize,
    rule: Rule,
}
impl Slot {
    fn destination(&self, i: usize, len: usize, lens: &[Len]) -> Option<usize> {
        if self.rule == Rule::Fail || len > self.width || len == 0 {
            return None;
        }
        match self.rule {
            Rule::Exact if len != self.width => return None,
            Rule::Left | Rule::Right => {
                // The second arriving size must prove no gap or overlap *before* it can write.
                let other = if self.rule == Rule::Left {
                    i + 1
                } else {
                    i - 1
                };
                match lens[other] {
                    Len::Pending => {}
                    Len::Bytes(n) if n == self.width - len => {}
                    _ => return None,
                }
            }
            _ => {}
        }
        if self.rule == Rule::Right {
            Some(self.base + self.width - len)
        } else {
            Some(self.base)
        }
    }
    fn stride(&self, len: usize) -> usize {
        if self.rule == Rule::Allow {
            self.width
        } else {
            len
        }
    }
}

fn big(data: &[u8], c: u64) -> bool {
    let mut r = Bits::at(data, c);
    r.bits(24);
    r.bits(24);
    r.bits(32);
    r.bit();
    r.bits(24);
    for _ in 0..r.bits(16).count_ones() {
        r.bits(16);
    }
    r.bits(3);
    r.bits(9) != 0
}

fn prefix(
    data: &[u8],
    bit: u64,
    level: u32,
    k: Kernels,
    s: &mut Scratch<bwt::OpenCells>,
    v: &mut Vec<u8>,
) -> Option<usize> {
    if read48(data, bit) != Some(BLOCK_MAGIC) {
        return None;
    }
    let mut r = Bits::at(data, bit);
    let Item::Block(b) = block::read_item(&mut r, level, vec![]).ok()? else {
        return None;
    };
    if r.overran() {
        return None;
    }
    v.clear();
    crate::decode_block(&b, k, s, v).ok()?;
    Some(v.len())
}

fn layout(
    data: &[u8],
    bits: &[u64],
    levels: &[u32],
    pairing: bool,
) -> (Vec<Slot>, u64, usize, usize) {
    let t = Instant::now();
    let n = bits.len();
    let large: Vec<_> = bits.iter().map(|&c| big(data, c)).collect();
    let mut slots = Vec::with_capacity(n);
    let mut preview = (0usize, 0usize);
    let mut scratch = None;
    let mut v = Vec::new();
    let mut i = 0;
    let mut base = 0usize;
    let k = Kernels::detect();
    while i < n {
        let m = 100_000 * levels[i] as usize;
        let (width, rule) = if !pairing {
            (
                if large[i] {
                    m.div_ceil(4096) * 4096
                } else {
                    4096
                },
                Rule::Allow,
            )
        } else if large[i] {
            if i + 1 < n && !large[i + 1] && header_level(data, bits[i + 1]).is_none() {
                (m, Rule::Left)
            } else {
                (m, Rule::Exact)
            }
        } else {
            let s = scratch.get_or_insert_with(Scratch::<bwt::OpenCells>::default);
            let size = catch_unwind(AssertUnwindSafe(|| {
                prefix(data, bits[i], levels[i], k, s, &mut v)
            }))
            .ok()
            .flatten();
            preview.0 += 1;
            preview.1 = preview.1.saturating_add(size.unwrap_or(0));
            match size {
                Some(z) if z > 0 => (z, Rule::Exact),
                _ => (0, Rule::Fail),
            }
        };
        // A failed hint is never accepted. Stop planning the rest on address overflow.
        let Some(end) = base.checked_add(width) else {
            slots.resize(
                n,
                Slot {
                    base: 0,
                    width: 0,
                    rule: Rule::Fail,
                },
            );
            break;
        };
        slots.push(Slot { base, width, rule });
        i += 1;
        if rule == Rule::Left {
            slots.push(Slot {
                base,
                width,
                rule: Rule::Right,
            });
            i += 1;
        }
        base = end;
    }
    (slots, t.elapsed().as_nanos() as u64, preview.0, preview.1)
}
