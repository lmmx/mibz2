//! Optimistic constructive screen A for strict rises.
//! Supply labels form an append-only DAG with depth at most 255.
//! Consumers without a dictionary may recover every run by expanding paths.
//! Tag 0 is empty. Otherwise the low 24 bits refer to a parent span,
//! and the high 8 bits are the appended byte. At most n nonempty spans.
#![forbid(unsafe_code)]

#[derive(Default, Clone, Copy)]
struct Cursor {
    pos: u32,
    next: u32,
}
#[derive(Default, Clone, Copy)]
struct Span {
    end: u32,
    origin_end: u32,
    path: u32,
}
#[derive(Clone, Copy)]
struct Fragment {
    width: u32,
    path: u32,
}

#[derive(Default)]
pub struct Zipper {
    spans: Vec<Span>,
    demand: Vec<u16>,
    out: Vec<Fragment>,
    anchor: (u32, u32),
}
impl Zipper {
    /// Caller supplies validated run records and their existing counts,
    /// 0 <= p < n <= 900000. All accesses here are bounds checked.
    #[inline(never)]
    pub fn build(&mut self, records: &[u16], counts: &[u32; 256], p: u32) {
        let Self {
            spans,
            demand,
            out,
            anchor,
        } = self;
        spans.clear();
        spans.push(Span::default());
        demand.clear();
        out.clear();
        let mut tail = [Cursor::default(); 256];
        let mut head = [Cursor::default(); 256];
        let mut kept = 0;
        let mut base = 0;
        let (mut i, mut left, mut a) = (0, 0, 0);
        for b in 0..256 {
            let len = counts[b];
            if len == 0 {
                continue;
            }
            let begin = spans.len();
            let mut j = 0;
            let mut hole = false;
            while j < len {
                if left == 0 {
                    let r = records[i];
                    i += 1;
                    a = usize::from(r >> 8);
                    left = u32::from(r & 255);
                }
                let width = left.min(len - j);
                left -= width;
                let c = &mut tail[a];
                let end = c.pos + width;
                if a >= b {
                    kept += width;
                    j += width;
                    c.pos = end;
                    demand.push(((a as u16) << 8) | width as u16);
                    hole = true;
                } else {
                    if hole {
                        spans.push(Span {
                            end: j,
                            origin_end: kept,
                            path: 0,
                        });
                        hole = false;
                    }
                    loop {
                        let t = spans[c.next as usize];
                        let stop = t.end.min(end);
                        j += stop - c.pos;
                        let path = ((a as u32) << 24) | c.next;
                        spans.push(Span {
                            end: j,
                            origin_end: t.origin_end - (t.end - stop),
                            path,
                        });
                        c.pos = stop;
                        c.next += u32::from(t.end == stop);
                        if stop == end {
                            break;
                        }
                    }
                }
            }
            if hole {
                spans.push(Span {
                    end: j,
                    origin_end: kept,
                    path: 0,
                });
            }
            head[b].next = begin as u32;
            let skip = tail[b].pos;
            tail[b].next = (begin + spans[begin..].partition_point(|s| s.end <= skip)) as u32;
            if p.wrapping_sub(base) < len {
                let at = p - base;
                let s = spans[begin + spans[begin..].partition_point(|s| s.end <= at)];
                let mut path = s.path;
                let mut depth = 0;
                while path != 0 {
                    depth += 1;
                    path = spans[(path & 0xff_ffff) as usize].path;
                }
                *anchor = (s.origin_end - (s.end - at), depth);
            }
            base += len;
        }
        for &r in demand.iter() {
            let a = usize::from(r >> 8);
            let c = &mut head[a];
            let end = c.pos + u32::from(r & 255);
            loop {
                let t = spans[c.next as usize];
                let stop = t.end.min(end);
                let path = ((a as u32) << 24) | c.next;
                out.push(Fragment {
                    width: stop - c.pos,
                    path,
                });
                c.pos = stop;
                c.next += u32::from(t.end == stop);
                if stop == end {
                    break;
                }
            }
        }
        std::hint::black_box((&*spans, &*out, *anchor));
    }

    pub fn occupied(&self) -> [usize; 4] {
        [
            self.spans.len() - 1,
            self.demand.len(),
            self.out.len(),
            self.spans.len() * size_of::<Span>()
                + self.demand.len() * 2
                + self.out.len() * size_of::<Fragment>(),
        ]
    }
    pub fn check(&self, p: usize, h: usize, mut visit: impl FnMut(&[u8], usize)) {
        assert_eq!((self.anchor.0 as usize, self.anchor.1 as usize), (p, h));
        let mut word = [0; 256];
        for f in &self.out {
            let mut i = word.len();
            let mut path = f.path;
            while path != 0 {
                i -= 1;
                word[i] = (path >> 24) as u8;
                path = self.spans[(path & 0xff_ffff) as usize].path;
            }
            assert!(i < word.len());
            visit(&word[i..], f.width as usize);
        }
    }
}
