// Appended to the archived program.rs under its existing forbid(unsafe_code).
#[derive(Clone, Copy, Default)]
struct Descriptor {
    key: u64,
    count: u32,
    at: u32,
    len: u32,
    z: u32,
}

// table[n][i][d] = d * x^(8n+4i) mod IEEE, 0 <= d < 16.
static SHIFT: [[[u32; 16]; 8]; 1025] = {
    let mut table = [[[0; 16]; 8]; 1025];
    let mut n = 0;
    let mut start = 1u32;
    while n <= 1024 {
        let mut base = start;
        let mut i = 0;
        while i < 8 {
            let mut bit = 1;
            while bit < 16 {
                let mut d = 0;
                while d < bit {
                    table[n][i][bit + d] = base ^ table[n][i][d];
                    d += 1;
                }
                base = if base >> 31 == 1 {
                    (base << 1) ^ 0x04c11db7
                } else {
                    base << 1
                };
                bit *= 2;
            }
            if i == 1 {
                start = base;
            }
            i += 1;
        }
        n += 1;
    }
    table
};

fn shift(mut x: u32, mut n: usize) -> u32 {
    while n != 0 {
        let step = n.min(1024);
        let mut y = 0;
        for t in &SHIFT[step] {
            y ^= t[(x & 15) as usize];
            x >>= 4;
        }
        x = y;
        n -= step;
    }
    x
}

impl Program {
    // Consume each same-page pair once. On a miss the spelling of the pair
    // belongs to both the ordinary CRC span and a new standalone residue.
    #[inline(never)]
    fn replay(&self, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {
        let mut tab = [Descriptor::default(); 1024];
        let (mut d, mut at, mut tile, mut sum) = (0, 0, 0, !0u32);
        for &(first, last, count) in &self.segments {
            let mut p = first;
            loop {
                let n = if p == last {
                    count as usize
                } else {
                    PAGE_CODES
                };
                let offset = page_start(scratch.len(), p, U16_PAGE_BYTES);
                let page = scratch.get(offset..offset + 2 * n)?;
                let word = |i: usize| u16::from_le_bytes([page[2 * i], page[2 * i + 1]]) as usize;
                let spell = |a: usize, b: usize, dst: &mut [u8]| {
                    super::spell_program_page(
                        &page[2 * a..2 * b],
                        dst,
                        &self.slots,
                        &self.widths,
                        &self.long,
                        k.avx2,
                    )
                };
                let (mut i, mut begin) = (0, 0);
                'walk: while i < n {
                    let w = word(i);
                    if self.widths[w] == super::LONG && w < self.clean_limit {
                        let mut key = w as u64;
                        for j in i + 1..n.min(i + 4) {
                            let x = word(j);
                            if x >= self.clean_limit {
                                break;
                            }
                            key |= (x as u64) << (16 * (j - i));
                            if self.widths[x] != super::LONG {
                                continue;
                            }
                            if begin < i {
                                d += spell(begin, i, dst.get_mut(d..)?)?;
                            }
                            let count = (j - i + 1) as u32;
                            let entry =
                                &mut tab[(key.wrapping_mul(0x9e3779b97f4a7c15) >> 54) as usize];
                            if entry.key == key && entry.count == count {
                                if at < d {
                                    sum = crc::update_with(sum, &dst[at..d], k);
                                }
                                let len = entry.len as usize;
                                let src = entry.at as usize;
                                let (prefix, after) = dst.split_at_mut(d);
                                after
                                    .get_mut(..len)?
                                    .copy_from_slice(prefix.get(src..src + len)?);
                                d += len;
                                at = d;
                                sum = shift(sum, len) ^ entry.z;
                            } else {
                                let len = spell(i, j + 1, dst.get_mut(d..)?)?;
                                *entry = Descriptor {
                                    key,
                                    count,
                                    at: d as u32,
                                    len: len as u32,
                                    z: crc::update_with(0, &dst[d..d + len], k),
                                };
                                d += len;
                            }
                            i = j + 1;
                            begin = i;
                            continue 'walk;
                        }
                    }
                    i += 1;
                }
                if begin < n {
                    d += spell(begin, n, dst.get_mut(d..)?)?;
                }
                if d - tile >= TILE {
                    sum = crc::update_with(sum, &dst[at..d], k);
                    tile = d;
                    at = d;
                }
                if p == last {
                    break;
                }
                p = self.arena.next_page[p as usize];
            }
        }
        sum = crc::update_with(sum, &dst[at..d], k);
        (d == self.len).then_some(!sum)
    }
}
