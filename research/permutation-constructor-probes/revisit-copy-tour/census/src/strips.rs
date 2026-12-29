use std::vec::Vec;

const LIMIT: u32 = 16;

pub struct Strip {
    pub from: u32,
    pub to: u32,
    pub w: u32,
    pub byte: u8,
}

/// Strips of a last column `l` with primary row `p`
pub fn strips(l: &[u8], p: u32) -> Vec<Strip> {
    let mut at = [0u32; 256];
    for &b in l {
        at[b as usize] += 1;
    }
    let mut acc = 0;
    for a in at.iter_mut() {
        let c = *a;
        *a = acc;
        acc += c;
    }
    let mut v = Vec::new();
    let mut i = 0;
    while i < l.len() {
        let c = l[i];
        let mut j = i + 1;
        while j < l.len() && l[j] == c {
            j += 1;
        }
        let (from, w) = (i as u32, (j - i) as u32);
        let to = at[c as usize];
        at[c as usize] += w;
        if w > LIMIT {
            if (from..from + w).contains(&p) {
                let k = p - from;
                if k > 0 {
                    v.push(Strip { from, to, w: k, byte: c });
                }
                if k + 1 < w {
                    v.push(Strip { from: p + 1, to: to + k + 1, w: w - k - 1, byte: c });
                }
            } else {
                v.push(Strip { from, to, w, byte: c });
            }
        }
        i = j;
    }
    v
}

