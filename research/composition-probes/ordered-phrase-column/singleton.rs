//! C. A single interior F bucket can be transplanted, provided
//! stopped copies on its left and right have distinct ranks.
use crate::phrase::{Column, Run, Work};

pub const TARGET: u8 = 52;
#[derive(Debug, Default)]
pub struct Balance {
    pub exterior_thin: usize,
    pub unchanged_runs: usize,
    pub middle_runs: usize,
    pub quotas: usize,
    pub aligned: usize,
    pub joins: usize,
    pub deleted: usize,
}
fn put(v: &mut Vec<Run>, id: usize, width: usize) {
    if width == 0 {
        return;
    }
    if let Some(r) = v.last_mut().filter(|r| r.id == id) {
        r.width += width;
    } else {
        v.push(Run { id, width });
    }
}
pub fn transplant(records: &[u16], p: usize, b: u8) -> (Column, Balance) {
    let mut m = Balance::default();
    let mut counts = [0usize; 256];
    let mut l = Vec::new();
    for &r in records {
        let a = usize::from(r >> 8);
        let w = usize::from(r & 255);
        counts[a] += w;
        put(&mut l, a, w);
    }
    let b = usize::from(b);
    let lo: usize = counts[..b].iter().sum();
    let hi = lo + counts[b];
    let mut x = 0;
    let mut y = vec![];
    let mut quotas = vec![];
    let mut seen = [0; 256];
    let mut orig = p;
    let mut skip = 0;
    let mut prior = 0;
    let mut inside = 0;
    const TAKE: usize = 768;
    for r in l {
        let a = r.id;
        let end = x + r.width;
        if x <= p && p < end && (lo..hi).contains(&p) && a != b {
            orig = counts[..a].iter().sum::<usize>() + seen[a] + p - x;
            skip = 1;
        }
        let left = end.min(lo).saturating_sub(x);
        let right = end.saturating_sub(x.max(hi));
        let inner = r.width - left - right;
        if a == b {
            // Quotas within the contracted middle concatenate into one,
            // including a possible b at the boundary of X or Z.
            put(&mut quotas, TAKE, r.width);
            inside += inner;
            m.exterior_thin += usize::from(left <= 16) * left + usize::from(right <= 16) * right;
        } else {
            put(&mut quotas, 3 * a, left);
            put(&mut quotas, 3 * a + 2, right);
            prior += end.min(hi).min(p).saturating_sub(x.max(lo));
        }
        put(&mut y, 3 * a + 1, inner);
        seen[a] += r.width;
        x = end;
    }
    m.deleted = counts[b] - inside;
    m.middle_runs = y.len();
    let start = if skip == 0 {
        p - prior
    } else if orig < lo {
        orig
    } else {
        assert!(orig >= hi);
        orig - m.deleted
    };
    let mut runs = vec![];
    let (mut i, mut off) = (0, 0);
    let mut active = [false; 768];
    for r in quotas {
        if r.id != TAKE {
            m.unchanged_runs += 1;
            active[r.id] = true;
            put(&mut runs, r.id, r.width);
        } else {
            m.aligned += usize::from(m.quotas > 0 && off == 0);
            m.quotas += 1;
            let mut width = r.width;
            while width > 0 {
                let a = y[i];
                let len = width.min(a.width - off);
                active[a.id] = true;
                put(&mut runs, a.id, len);
                m.joins += 1;
                width -= len;
                off += len;
                if off == a.width {
                    i += 1;
                    off = 0;
                }
            }
        }
    }
    assert_eq!((i, off), (y.len(), 0));
    assert_eq!(
        m.joins + usize::from(hi != lo) + m.aligned,
        y.len() + m.quotas
    );
    assert_eq!(runs.len(), m.unchanged_runs + m.joins);
    let mut words = Vec::new();
    let mut rank = [0; 768];
    for (id, &yes) in active.iter().enumerate() {
        if !yes {
            continue;
        }
        let a = id / 3;
        rank[id] = words.len();
        words.push(if a != b && id % 3 == 1 {
            vec![a as u8, b as u8]
        } else {
            vec![a as u8]
        });
    }
    let mut bytes = 0;
    for r in &mut runs {
        r.id = rank[r.id];
        bytes += r.width * words[r.id].len();
    }
    assert_eq!(bytes, x);
    (
        Column {
            n: x - m.deleted,
            p: start,
            skip,
            runs,
            words,
            work: Work::default(),
        },
        m,
    )
}

pub fn check(o: &crate::Original, u: &Column, target: u8) {
    let deleted: Vec<_> =
        o.l.iter()
            .zip(&o.f)
            .map(|(&a, &b)| b == target && a != target)
            .collect();
    o.check_edges(u, &deleted);
}
