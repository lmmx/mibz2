//! The tables from the format's definition, one entry at a time: the reference of both layouts, and the fast
//! builder's way out for length sets it does not take (over-subscribed, or more second-level cells than fit).
use crate::{Layout, Tab, ROOT};

/// The canonical ranges as the shipped builder reads them, over-subscribed sets included: a length's codes are
/// `lo..=hi`, cut at the length's last pattern, and each length starts past what the shorter ones took
pub struct Ranges {
    pub min: u32,
    pub max: u32,
    pub limit: [i32; 24],
    pub base: [i32; 24],
    pub perm: Vec<u16>,
    pub lo: [i64; 21],
    pub hi: [i64; 21],
}

impl Ranges {
    pub fn new(lens: &[u8]) -> Ranges {
        let n = |l: u32| lens.iter().filter(|&&x| u32::from(x) == l).count() as i32;
        let min = u32::from(*lens.iter().min().unwrap());
        let max = u32::from(*lens.iter().max().unwrap());
        let mut r = Ranges { min, max, limit: [0; 24], base: [0; 24], perm: Vec::new(), lo: [0; 21], hi: [-1; 21] };
        let (mut before, mut code) = (0i32, 0i32);
        for l in 1..24u32 {
            // outside the lengths in use the shipped arrays hold 0 and the number of shorter codes
            r.base[l as usize] = if l > min && l <= max { code - before } else { before };
            before += n(l);
            code += n(l);
            if l >= min && l <= max {
                r.limit[l as usize] = code - 1;
                code <<= 1;
            }
            r.perm.extend((0..lens.len()).filter(|&s| u32::from(lens[s]) == l).map(|s| s as u16));
        }
        let mut a = 0i64;
        for l in min..=max {
            (r.lo[l as usize], r.hi[l as usize]) = (a, i64::from(r.limit[l as usize]).min((1 << l) - 1));
            a = 2 * a.max(r.hi[l as usize] + 1);
        }
        r
    }

    fn symbol(&self, l: u32, p: i64) -> Option<u16> {
        usize::try_from(p - i64::from(self.base[l as usize])).ok().and_then(|i| self.perm.get(i).copied())
    }

    /// The first code of a pattern of `bits` bits: its length and symbol (`None`: a pattern the length claims and no
    /// symbol has, which only over-subscribed sets have)
    fn first(&self, x: u32, bits: u32) -> Option<(u32, Option<u16>)> {
        (self.min..=bits.min(self.max)).find_map(|l| {
            let p = i64::from(x >> (bits - l));
            (self.lo[l as usize] <= p && p <= self.hi[l as usize]).then(|| (l, self.symbol(l, p)))
        })
    }
}

pub fn build<L: Layout>(t: &mut Tab<L>, lens: &[u8], pairs: bool, triples: bool) {
    let r = Ranges::new(lens);
    let end = (lens.len() - 1) as u16;
    let most = 1 + u32::from(pairs) + u32::from(pairs && triples);
    let ordinary = |s: Option<u16>| s.filter(|&s| s != end && s < 256);
    t.lens = [0; 288];
    t.lens[..lens.len()].copy_from_slice(lens);
    if let Some((outside, count)) = L::ARRAYS {
        (t.limit, t.base) = (r.limit, r.base);
        for l in (0..24).filter(|&l| l < r.min as usize || l > r.max as usize) {
            t.limit[l] = outside;
            if !count {
                t.base[l] = 0;
            }
        }
        t.perm[..lens.len()].copy_from_slice(&r.perm);
    }
    (t.cells, t.min, t.alpha, t.slow) = (0, r.min, lens.len() as u32, true);
    let mut filled = 0;
    for x in 0..ROOT as u32 {
        let Some((l, s)) = r.first(x, 10) else { continue };
        filled = x as usize + 1;
        let Some(a) = ordinary(s) else {
            t.root[x as usize] = match s {
                None => L::BAD,
                Some(s) => {
                    if let Some((a, b)) = L::PAIRS {
                        let at = if s == end { a } else { b };
                        t.sub[at..at + 2].fill(L::bare(L::special(s == end, l)));
                    }
                    if s == end { L::end(l) } else { L::s256(l) }
                }
            };
            continue;
        };
        let mut e = L::literal(0, a, l);
        let mut used = l;
        for k in 1..most as usize {
            let left = 10 - used;
            match r.first(x & ((1 << left) - 1), left) {
                Some((l, s)) if ordinary(s).is_some() => {
                    e += L::literal(k, s.unwrap(), l);
                    used += l;
                }
                _ => break,
            }
        }
        t.root[x as usize] = e;
    }
    // patterns past the last short code: no code at all, or the first ten bits of longer ones
    t.root[filled..ROOT].fill(if r.max <= 10 { L::BAD } else { L::NONE });
    if r.max <= 10 {
        return;
    }
    // each root entry's second level is as deep as its longest code
    let mut depth = vec![0u32; ROOT];
    for l in 11.max(r.min)..=r.max {
        for p in r.lo[l as usize]..=r.hi[l as usize] {
            depth[(p >> (l - 10)) as usize] = l - 10;
        }
    }
    let mut used = 0usize;
    for w in filled..ROOT {
        let d = depth[w];
        if d != 0 && used + (1 << d) <= L::CELLS {
            t.root[w] = L::pointer(d, used as u32);
            for c in 0..1u32 << d {
                let x = (w as u32) << d | c;
                let long = (11.max(r.min)..=10 + d).find_map(|l| {
                    let p = i64::from(x >> (10 + d - l));
                    (r.lo[l as usize] <= p && p <= r.hi[l as usize]).then(|| (l, r.symbol(l, p)))
                });
                t.sub[L::FIRST_CELL + used + c as usize] = match long {
                    Some((l, Some(s))) if L::MARKED && s == end => L::bare(L::special(true, l)),
                    Some((l, Some(256))) if L::MARKED => L::bare(L::special(false, l)),
                    Some((l, Some(s))) => L::cell(s, l),
                    _ => L::NO_CELL,
                };
            }
            used += 1 << d;
        }
    }
    t.cells = used as u32;
}
