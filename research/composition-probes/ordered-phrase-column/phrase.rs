//! Exact run constructor, with independent dense checks in oracle.rs.
//! It consumes the front's bounded records. No input LF, parse or phrase table.
use std::collections::HashMap;

#[derive(Clone, Copy, Debug)]
pub struct Parse {
    pub arm: &'static str,
    pub fall: bool,
    pub cuts: &'static [u8],
}
pub const ARMS: [Parse; 9] = {
    const fn parse(arm: &'static str, fall: bool, cuts: &'static [u8]) -> Parse {
        Parse { arm, fall, cuts }
    }
    const DIGITS: &[u8] = &[48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58];
    const FEW: &[u8] = &[48, 53, 58, 97, 103];
    [
        parse("id", false, &[]),
        parse("a+", false, &[0]),
        parse("a-", true, &[0]),
        parse("b+", false, DIGITS),
        parse("b-", true, DIGITS),
        parse("c+", false, FEW),
        parse("c-", true, FEW),
        parse("d+", false, &[53]),
        parse("d-", true, &[53]),
    ]
};
impl Parse {
    pub fn tier(&self, a: u8) -> u8 {
        if self.cuts == [0] {
            a
        } else {
            self.cuts.partition_point(|&cut| cut <= a) as u8
        }
    }
    pub fn delete(&self, last: u8, first: u8) -> bool {
        let (a, b) = (self.tier(last), self.tier(first));
        if self.fall {
            a > b
        } else {
            a < b
        }
    }
}

#[derive(Default, Clone, Copy, Debug)]
pub struct Run {
    pub id: usize,
    pub width: usize,
}
fn emit(runs: &mut Vec<Run>, id: usize, width: usize) -> bool {
    assert!(width > 0);
    if let Some(last) = runs.last_mut() {
        if last.id == id {
            last.width += width;
            return true;
        }
    }
    runs.push(Run { id, width });
    false
}

#[derive(Debug, Default)]
pub struct Work {
    pub input_runs: usize,
    pub letters: usize,
    pub fragments: usize,
    pub holes: usize,
    pub supply: usize,
    pub aligned: usize,
    pub joins_d: usize,
    pub joins_k: usize,
    pub merges: usize,
    pub internal: usize,
    pub dict: usize,
    pub largest: usize,
    pub multi: usize,
}
#[derive(Debug)]
pub struct Column {
    pub n: usize,    // number of tokens
    pub p: usize,    // retained rank of the containing phrase's start
    pub skip: usize, // once, even if the cycle repeats
    pub runs: Vec<Run>,
    pub words: Vec<Vec<u8>>, // in first-column order
    pub work: Work,
}

struct Dict {
    words: Vec<Vec<u8>>,
    edge: HashMap<(usize, u8), usize>,
}
impl Dict {
    fn new() -> Self {
        Self {
            words: vec![vec![]],
            edge: HashMap::new(),
        }
    }
    fn extend(&mut self, prefix: usize, last: u8) -> usize {
        *self.edge.entry((prefix, last)).or_insert_with(|| {
            let id = self.words.len();
            let mut word = self.words[prefix].clone();
            word.push(last);
            self.words.push(word);
            id
        })
    }
}

#[derive(Clone, Copy, Debug)]
struct Span {
    prefix: usize, // 0 is the empty prefix
    origin: usize, // retained ordinal advances linearly
    end: usize,    // exclusive in F_b
}
#[derive(Clone, Copy, Default)]
struct Cursor {
    pos: usize,
    index: usize,
}
impl Cursor {
    // One start per original (L,F) fragment, not per capped input record.
    fn zip(
        &mut self,
        supply: &[Span],
        width: usize,
        work: &mut Work,
        mut f: impl FnMut(usize, usize, usize, usize),
    ) {
        let start = self.pos;
        while self.index < supply.len() && supply[self.index].end <= start {
            self.index += 1;
        }
        if start != 0 && self.index != 0 && supply[self.index - 1].end == start {
            work.aligned += 1;
        }
        while self.pos < start + width {
            let span = supply[self.index];
            let begin = if self.index == 0 {
                0
            } else {
                supply[self.index - 1].end
            };
            let end = span.end.min(start + width);
            assert!(begin <= self.pos && self.pos < end);
            f(
                span.prefix,
                span.origin + (self.pos - begin),
                self.pos - start,
                end - self.pos,
            );
            self.pos = end;
            if end == span.end {
                self.index += 1;
            }
        }
    }
}

/// Reverse both row order and the order of letters for falls, then undo
/// the row reversal on U. Prefix ties in U therefore use a high terminator.
pub fn construct(records: &[u16], mark: usize, parse: Parse) -> Column {
    let mut w = Work::default();
    let mut l = Vec::with_capacity(records.len());
    let mut totals = [0usize; 256];
    let mut n = 0;
    for &record in records {
        let (a, width) = ((record >> 8) as usize, (record & 255) as usize);
        assert!((1..=127).contains(&width));
        emit(&mut l, a, width);
        totals[a] += width;
        n += width;
    }
    assert!(n <= 900000 && mark < n);
    w.input_runs = l.len();
    let mark = if parse.fall {
        l.reverse();
        n - 1 - mark
    } else {
        mark
    };
    let mut dict = Dict::new();
    let mut supply: [Vec<Span>; 256] = std::array::from_fn(|_| vec![]);
    let mut demand = Vec::with_capacity(l.len());
    let mut cursors = [Cursor::default(); 256];
    let mut kept = 0;
    let mut anchor = None;
    let (mut z, mut i, mut offset) = (0, 0, 0);
    // Visit F slices in topological order. For letter a all kept
    // demands precede the deleted suffix, so the position for the
    // first deleted demand is known just by advancing a counter.
    for j in 0..256 {
        let b = if parse.fall { 255 - j } else { j };
        if totals[b] == 0 {
            continue;
        }
        w.letters += 1;
        let mut spans: Vec<Span> = Vec::new();
        let mut consumed = 0;
        while consumed < totals[b] {
            let a = l[i].id;
            let width = (l[i].width - offset).min(totals[b] - consumed);
            w.fragments += 1;
            if parse.delete(a as u8, b as u8) {
                w.internal += width;
                let mut joined = 0;
                cursors[a].zip(&supply[a], width, &mut w, |prefix, origin, off, len| {
                    let id = dict.extend(prefix, a as u8);
                    if (z + off..z + off + len).contains(&mark) {
                        assert!(anchor.is_none());
                        anchor = Some((origin + (mark - (z + off)), dict.words[id].len()));
                    }
                    assert!(spans.last().is_none_or(|s| s.prefix != id));
                    spans.push(Span {
                        prefix: id,
                        origin,
                        end: consumed + off + len,
                    });
                    joined += 1;
                });
                w.joins_d += joined;
            } else {
                if (z..z + width).contains(&mark) {
                    assert!(anchor.is_none());
                    anchor = Some((kept + (mark - z), 0));
                }
                if let Some(s) = spans.last_mut().filter(|s| s.prefix == 0) {
                    s.end += width;
                } else {
                    w.holes += 1;
                    spans.push(Span {
                        prefix: 0,
                        origin: kept,
                        end: consumed + width,
                    });
                }
                demand.push(Run { id: a, width });
                kept += width;
                cursors[a].pos += width;
            }
            z += width;
            consumed += width;
            offset += width;
            if offset == l[i].width {
                i += 1;
                offset = 0;
            }
        }
        w.supply += spans.len();
        supply[b] = spans;
    }
    assert_eq!((z, i, kept + w.internal), (n, l.len(), n));
    let (p, skip) = anchor.unwrap();
    assert!(p < kept);
    let p = if parse.fall { kept - 1 - p } else { p };
    let mut runs = Vec::with_capacity(demand.len());
    let mut head = [Cursor::default(); 256];
    for Run { id: a, width } in demand {
        let (mut joined, mut merges) = (0, 0);
        head[a].zip(&supply[a], width, &mut w, |prefix, _, _, len| {
            let id = dict.extend(prefix, a as u8);
            joined += 1;
            merges += usize::from(emit(&mut runs, id, len));
        });
        w.joins_k += joined;
        w.merges += merges;
    }
    assert_eq!(cursors.map(|c| c.pos), totals);
    assert_eq!(w.joins_d + w.holes, w.supply);
    assert_eq!(
        w.joins_k + w.joins_d + w.letters + w.aligned,
        w.fragments + w.supply
    );
    assert_eq!(
        runs.len() + w.merges + w.letters + w.aligned,
        w.fragments + w.holes
    );
    w.dict = dict.words.len() - 1;
    let mut ids: Vec<usize> = runs.iter().map(|r| r.id).collect();
    if parse.fall {
        runs.reverse();
        ids.sort_unstable_by(|&i, &j| {
            let (a, b) = (&dict.words[i], &dict.words[j]);
            let k = a.len().min(b.len());
            a[..k].cmp(&b[..k]).then(b.len().cmp(&a.len()))
        });
    } else {
        ids.sort_unstable_by(|&i, &j| dict.words[i].cmp(&dict.words[j]));
    }
    ids.dedup();
    let mut ranks = vec![usize::MAX; dict.words.len()];
    let words: Vec<_> = ids
        .into_iter()
        .enumerate()
        .map(|(rank, id)| {
            ranks[id] = rank;
            std::mem::take(&mut dict.words[id])
        })
        .collect();
    let mut spelled = 0;
    for run in &mut runs {
        run.id = ranks[run.id];
        let len = words[run.id].len();
        w.largest = w.largest.max(len);
        if len > 1 {
            w.multi += run.width;
        }
        spelled += run.width * len;
    }
    assert_eq!(spelled, n);
    assert!(w.largest <= 256);
    Column {
        n: kept,
        p,
        skip,
        runs,
        words,
        work: w,
    }
}
