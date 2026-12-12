// Reconstruct the witness partition independently from last-column run
// numbers. The two traversals share every site, including the primary break.
use crate::{cursor::Cursor, lap::Lap, tape::Tape};
use mibz2::{block::Symbols, Kernels};
use std::ops::Range;

pub struct Pieces {
    // Physical intervals. Witnesses use increasing row order.
    pub(crate) spans: Vec<Range<usize>>,
    pub order: [Vec<u16>; 2],
}

pub fn selections() -> Vec<Vec<usize>> {
    let mut choices = vec![Vec::new(); 431];
    for line in include_str!("selections.tsv").lines().skip(1) {
        let (id, values) = line.split_once('\t').unwrap();
        let i = id.parse::<usize>().unwrap();
        assert!(choices[i].is_empty());
        choices[i] = values.split(',').map(|x| x.parse().unwrap()).collect();
    }
    assert_eq!(choices.iter().filter(|v| !v.is_empty()).count(), 233);
    choices
}

impl Pieces {
    pub fn from(b: &Symbols, selected: &[usize]) -> (Lap, Self) {
        let mut l = Vec::new();
        let mut counts = [0; 256];
        mibz2::mtf::mtf(b, &mut l, &mut counts, Kernels::detect()).unwrap();
        let n = l.len();
        let primary = b.orig_ptr as usize;
        let lap = Lap::column(&l, counts, primary);
        if selected.is_empty() {
            return (
                lap,
                Self {
                    spans: std::iter::once(0..n).collect(),
                    order: [vec![0], vec![0]],
                },
            );
        }
        let mut head = 0;
        for slot in &mut counts {
            let width = *slot;
            *slot = head;
            head += width;
        }
        let mut psi = vec![0u32; n];
        let mut runs = Vec::new();
        for (i, &letter) in l.iter().enumerate() {
            let pos = &mut counts[letter as usize];
            psi[*pos as usize] = i as u32;
            *pos += 1;
            if i == 0 || letter != l[i - 1] {
                runs.push(i);
            }
        }
        let mut when = vec![usize::MAX; n];
        let mut x = primary;
        for i in 0..n {
            assert_eq!(when[x], usize::MAX);
            when[x] = i;
            x = psi[x] as usize;
            assert_eq!(l[x], lap.bytes[i]);
        }
        assert_eq!(x, primary);

        // The alternative crosses the incoming edges of each triple
        // in original traversal order (not row order).
        let mut sites = vec![primary];
        let mut triples = Vec::new();
        for &i in selected {
            let s = runs[i];
            assert_eq!(runs[i + 2], s + 2);
            assert_eq!(runs.get(i + 3).copied().unwrap_or(n), s + 3);
            let mut triple = [s, s + 1, s + 2];
            sites.extend(triple);
            triple.sort_by_key(|&row| when[row]);
            triples.push(triple);
        }
        sites.sort_unstable();
        assert!(sites.windows(2).all(|w| w[0] < w[1]));
        let num = sites.len();
        let mut original: Vec<_> = (0..u16::try_from(num).unwrap()).collect();
        original.sort_by_key(|&i| when[sites[i as usize]]);
        let mut spans = vec![0..0; num];
        let mut next = vec![0; num];
        for i in 0..num {
            let here = original[i] as usize;
            let start = when[sites[here]];
            let end = if i + 1 == num {
                n
            } else {
                when[sites[original[i + 1] as usize]]
            };
            assert!(start < end);
            spans[here] = start..end;
            next[here] = original[(i + 1) % num];
        }
        let mut cross: Vec<_> = (0..num as u16).collect();
        for triple in triples {
            let ids = triple.map(|row| sites.binary_search(&row).unwrap());
            for i in 0..3 {
                cross[ids[i]] = ids[(i + 1) % 3] as u16;
            }
        }
        let mut alternate = Vec::with_capacity(num);
        let mut at = original[0];
        for _ in 0..num {
            alternate.push(at);
            at = cross[next[at as usize] as usize];
        }
        assert_eq!(at, original[0]);
        let mut check = alternate.clone();
        check.sort_unstable();
        assert!(check.into_iter().enumerate().all(|(i, x)| i == x as usize));
        (
            lap,
            Self {
                spans,
                order: [original, alternate],
            },
        )
    }

    // Form the ONE spelling in physical order. Recognise counts inside
    // each piece, never across the artificial joins of unrelated pieces.
    pub fn spelling(&self, lap: &Lap, crc: u32) -> Spelling {
        let mut supply = Lap {
            bytes: Vec::with_capacity(lap.bytes.len()),
            widths: Vec::with_capacity(lap.widths.len()),
        };
        let mut stops = Vec::new();
        let mut ends = Vec::new();
        for span in &self.spans {
            let chunk = &lap.bytes[span.clone()];
            let base = supply.bytes.len();
            stops.extend(Cursor::classify(chunk).into_iter().map(|i| base + i));
            supply.bytes.extend_from_slice(chunk);
            supply.widths.extend_from_slice(&lap.widths[span.clone()]);
            ends.push(supply.bytes.len() as u32);
        }
        let mut tape = Tape::from(&supply, 2, crc);
        let cursor = Cursor::attach(&mut tape, &stops);
        let raw_counts = stops.into_iter().map(|n| n as u32).collect();
        Spelling {
            tape,
            cursor,
            raw_counts,
            ends,
        }
    }
}

#[derive(Clone)]
pub struct Spelling {
    pub tape: Tape,
    pub cursor: Cursor,
    // Original command and count data, plus raw positions in this oracle.
    // Expanded end addresses are intentionally absent.
    raw_counts: Vec<u32>,
    ends: Vec<u32>,
}

impl Spelling {
    pub fn render(&self, out: &mut Vec<u8>, offsets: &mut Vec<usize>) {
        self.cursor.direct(&self.tape, out);
        offsets.clear();
        offsets.push(0);
        let mut count = 0;
        let mut delta = 0isize;
        for &end in &self.ends {
            while count < self.raw_counts.len() && self.raw_counts[count] < end {
                let (_, i) = self.cursor.stops[count];
                delta += isize::from(self.tape.pool[i as usize]) - 1;
                count += 1;
            }
            offsets.push((end as isize + delta).try_into().unwrap());
        }
        assert_eq!(count, self.cursor.stops.len());
        assert_eq!(offsets.last().copied(), Some(out.len()));
    }
}
