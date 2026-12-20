// Independent full-coordinate reference. The linear scans here establish
// counts, not an implementation cost or a side index for the decoder.
pub const K: [usize; 7] = [2, 3, 4, 6, 8, 12, 16];

#[derive(Clone, Copy, Debug)]
pub struct Span {
    pub v: usize,
    pub len: usize,
    pub pair: u16,
}

pub struct Table {
    pub keep: Vec<bool>,
    pub lf: Vec<usize>,
    pub fl: Vec<usize>,
    pub spans: Vec<Span>,
    pub widths: Vec<usize>,
    pub m: usize,
    pub p: usize,
}

impl Table {
    pub fn new(l: &[u8], p: usize, limit: usize) -> Self {
        let n = l.len();
        assert!(p < n);
        let mut cnt = [0; 256];
        let mut keep = vec![false; n];
        let mut i = 0;
        while i < n {
            let mut j = i + 1;
            while j < n && l[i] == l[j] {
                j += 1;
            }
            if j - i <= limit {
                keep[i..j].fill(true);
            }
            cnt[l[i] as usize] += j - i;
            i = j;
        }
        keep[p] = true;
        let m = keep.iter().filter(|v| **v).count();
        let mut cursor = [0; 256];
        for c in 1..256 {
            cursor[c] = cursor[c - 1] + cnt[c - 1];
        }
        let mut lf = vec![0; n];
        let mut fl = vec![0; n];
        for (v, &c) in l.iter().enumerate() {
            let next = &mut cursor[c as usize];
            lf[v] = *next;
            fl[*next] = v;
            *next += 1;
        }
        let mut spans: Vec<Span> = Vec::new();
        for (v, &is_kept) in keep.iter().enumerate() {
            if !is_kept || v == p || !keep[lf[v]] || !keep[fl[v]] {
                continue;
            }
            let pair = u16::from_be_bytes([l[v], l[fl[v]]]);
            if let Some(last) = spans.last_mut() {
                if v == last.v + last.len && last.pair == pair {
                    assert_eq!(lf[v], lf[last.v] + last.len);
                    assert!(fl[v - 1] < fl[v]);
                    last.len += 1;
                    continue;
                }
            }
            spans.push(Span { v, len: 1, pair });
        }
        let mut widths = vec![0; n];
        for s in &spans {
            assert!(s.len <= limit);
            widths[s.v..s.v + s.len].fill(s.len);
        }
        Self {
            keep,
            lf,
            fl,
            spans,
            widths,
            m,
            p,
        }
    }

    // B1 and B2 both compute protection with respect to the same immutable H.
    pub fn select(&self, k: usize, split: bool) -> Vec<Span> {
        let mut out = Vec::new();
        for &s in &self.spans {
            if s.len < k {
                continue;
            }
            let mut from = s.v;
            let mut conflict = false;
            for v in s.v..s.v + s.len {
                if self.widths[self.lf[v]] >= k {
                    conflict = true;
                    if split && v - from >= k {
                        out.push(Span {
                            v: from,
                            len: v - from,
                            pair: s.pair,
                        });
                    }
                    from = v + 1;
                }
            }
            let end = s.v + s.len;
            if (split || !conflict) && end - from >= k {
                out.push(Span {
                    v: from,
                    len: end - from,
                    pair: s.pair,
                });
            }
        }
        out
    }

    pub fn check(&self, k: usize, chosen: &[Span]) {
        let mut end = 0;
        for s in chosen {
            assert!(s.v >= end && s.len >= k);
            end = s.v + s.len;
            for v in s.v..end {
                let u = self.lf[v];
                let w = self.fl[v];
                assert!(self.keep[v] && self.keep[u] && self.keep[w] && v != self.p);
                assert_eq!(self.fl[u], v);
                assert_eq!(self.lf[w], v);
                assert!(self.widths[v] >= k && self.widths[u] < k);
                assert_eq!(u, self.lf[s.v] + v - s.v);
            }
        }
    }
}

pub fn cost<'a>(groups: impl Iterator<Item = &'a Span>) -> [usize; 3] {
    let mut labels = [0u64; 1024];
    let (mut count, mut rows, mut pairs) = (0, 0, 0);
    for s in groups {
        count += 1;
        rows += s.len;
        let b = &mut labels[(s.pair >> 6) as usize];
        let bit = 1 << (s.pair & 63);
        pairs += usize::from(*b & bit == 0);
        *b |= bit;
    }
    [count, rows, pairs]
}
