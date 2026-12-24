//! F1. Flat queues, with cyclic dependencies cut while visiting them.
//! No dictionary search or absolute output coordinates. A part is immutable.
const EXT: u32 = 1 << 31;
const NIL: u32 = u32::MAX;
#[derive(Clone, Copy, Default)]
struct Wide {
    code: u32,
    left: u32,
    right: u32,
}
#[derive(Clone, Copy, Default)]
struct Piece {
    src: u32,
    w: u32,
    tag: u32,
}
#[derive(Clone, Copy, Default)]
struct Place {
    id: u32,
    w: u32,
    ordinal: u32,
}
#[derive(Clone, Copy, Default)]
struct Span {
    begin: u32,
    end: u32,
    receive: u32,
}
#[derive(Clone, Copy, Default)]
struct Edge {
    to: u32,
    w: u32,
    head: u32,
}
#[derive(Clone, Copy, Default)]
struct Equation {
    src: u32,
    dst: u32,
    w: u32,
    start: u32,
    len: u32,
}

#[derive(Default)]
pub struct Dag {
    wide: Vec<Wide>,
    sorted: Vec<Place>,
    pub terms: Vec<u32>,
    spans: Vec<Span>,
    edges: Vec<Edge>,
    color: Vec<u8>,
    stack: Vec<(u32, u32, u32)>,
    order: Vec<u32>,
    parts: Vec<Piece>,
    eq: Vec<Equation>,
    tape: Vec<u8>,
    mark: (u32, i32),
    wide_mark: (u32, u32),
    pub count: Stats,
}
#[derive(Clone, Copy, Default, Debug)]
pub struct Stats {
    pub cuts: u32,
    pub feedback: u32,
    pub arrival: u32,
}
impl Dag {
    pub fn memory(&self) -> usize {
        fn size<T>(v: &Vec<T>) -> usize {
            v.capacity() * std::mem::size_of::<T>()
        }
        size(&self.wide)
            + size(&self.sorted)
            + size(&self.terms)
            + size(&self.spans)
            + size(&self.edges)
            + size(&self.color)
            + size(&self.stack)
            + size(&self.order)
            + size(&self.parts)
            + size(&self.eq)
            + size(&self.tape)
    }
    pub fn fingerprint(&self) -> [usize; 7] {
        [
            self.wide.len(),
            self.terms.len(),
            self.edges.len(),
            self.order.len(),
            self.parts.len(),
            self.eq.len(),
            self.tape.len(),
        ]
    }
    #[inline(never)]
    pub fn prepare(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if n > 900000 || p >= n || r.len() > n as usize {
            return false;
        }
        self.wide.resize(r.len(), Wide::default());
        self.terms.resize(r.len(), 0);
        self.order.clear();
        self.stack.clear();
        self.eq.clear();
        self.tape.clear();
        self.parts.clear();
        self.count = Stats::default();
        self.mark = (NIL, 0);
        self.wide_mark = (NIL, 0);
        let mut seen = [0u64; 256];
        let (mut s, mut i, mut k, mut u) = (0u32, 0, 0, 0);
        while i < r.len() {
            let a = r[i];
            i += 1;
            let c = (a >> 8) as usize;
            let mut w = (a & 255) as u32;
            while i < r.len() && r[i] >> 8 == a >> 8 {
                w += (r[i] & 255) as u32;
                i += 1
            }
            if w == 0 || s + w > n {
                return false;
            }
            let ctr = seen[c];
            let rank = ctr as u32;
            self.wide[k] = Wide {
                code: w << 8 | c as u32,
                left: u as u32,
                right: rank,
            };
            self.terms[u] = rank << 8 | c as u32;
            let unit = usize::from(w == 1);
            seen[c] = ctr + if unit == 1 { 1 } else { 1 << 32 };
            if p.wrapping_sub(s) < w {
                if unit == 1 {
                    self.mark = (u as u32, -1)
                } else {
                    self.wide_mark = (k as u32, p - s)
                }
            }
            u += unit;
            k += 1 - unit;
            s += w;
        }
        if s != n {
            return false;
        }
        self.wide.truncate(k);
        self.terms.truncate(u);
        self.sorted.resize(k, Place::default());
        let (mut a, mut b) = (0u32, 0u32);
        let (mut terminals, mut runs) = ([0u32; 256], [0u32; 256]);
        for (i, &x) in seen.iter().enumerate() {
            terminals[i] = a;
            runs[i] = b;
            a += x as u32;
            b += (x >> 32) as u32
        }
        for q in &mut self.terms {
            *q += terminals[*q as u8 as usize] << 8;
        }
        if self.mark.1 < 0 {
            self.mark.0 = self.terms[self.mark.0 as usize] >> 8
        }
        for (i, z) in self.wide.iter().enumerate() {
            let c = z.code as u8 as usize;
            let j = runs[c];
            runs[c] += 1;
            self.sorted[j as usize] = Place {
                id: i as u32,
                w: z.code >> 8,
                ordinal: z.right + terminals[c],
            };
        }
        true
    }
    #[inline(never)]
    pub fn zip(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if !self.prepare(r, n, p) {
            return false;
        }
        self.edges.clear();
        self.spans.resize(self.wide.len(), Span::default());
        let u = self.terms.len() as u32;
        let k = self.wide.len();
        let (mut i, mut j, mut a, mut b, mut x, mut y, mut e, mut f) = (0, 0, 0, 0, 0, 0, 0, 0);
        let mut pos = 0;
        while pos < n {
            let ordinal = self.edges.len() as u32;
            if a == 0 {
                let now = if i < k { self.sorted[i].ordinal } else { u };
                if now > e {
                    x = e | EXT;
                    a = now - e;
                    e = now
                } else {
                    x = self.sorted[i].id;
                    a = self.sorted[i].w;
                    self.spans[x as usize].begin = ordinal;
                    i += 1
                }
            }
            if b == 0 {
                let now = if j < k { self.wide[j].left } else { u };
                if now > f {
                    y = f | EXT;
                    b = now - f;
                    f = now
                } else {
                    y = j as u32;
                    b = self.wide[j].code >> 8;
                    self.spans[j].receive = ordinal;
                    j += 1
                }
            }
            let h = a.min(b);
            self.edges.push(Edge {
                to: y,
                w: h,
                head: x,
            });
            if x >= EXT {
                if y >= EXT {
                    self.eq.push(Equation {
                        src: x - EXT,
                        dst: y - EXT,
                        w: h,
                        start: 0,
                        len: 0,
                    })
                }
                x += h
            } else if a == h {
                self.spans[x as usize].end = ordinal + 1
            }
            if y >= EXT {
                y += h
            }
            a -= h;
            b -= h;
            pos += h
        }
        true
    }
    #[inline(never)]
    pub fn schedule(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if !self.zip(r, n, p) {
            return false;
        }
        self.color.clear();
        self.color.resize(self.wide.len(), 0);
        let units = self.terms.len() as u32;
        for root in 0..self.wide.len() {
            if self.color[root] != 0 {
                continue;
            }
            let mut u = root as u32;
            self.color[root] = 1;
            let z = self.spans[root];
            let (mut i, mut end) = (z.begin, z.end);
            loop {
                if i == end {
                    self.color[u as usize] = 2;
                    self.order.push(u);
                    if let Some((v, h, b)) = self.stack.pop() {
                        u = v;
                        i = h;
                        end = b;
                        continue;
                    }
                    break;
                }
                let x = &mut self.edges[i as usize];
                i += 1;
                let v = x.to;
                if v >= EXT {
                    continue;
                }
                let seen = &mut self.color[v as usize];
                if *seen == 0 {
                    *seen = 1;
                    self.stack.push((u, i, end));
                    let y = self.spans[v as usize];
                    u = v;
                    i = y.begin;
                    end = y.end;
                } else if *seen == 1 {
                    x.to = EXT + units + self.count.feedback;
                    x.head = x.to;
                    self.count.feedback += x.w;
                    self.count.cuts += 1;
                }
            }
        }
        true
    }
    #[inline(always)]
    fn length(parts: &[Piece], mut pos: u32) -> i32 {
        let mut count = 0;
        while pos != 0 {
            count += 1;
            pos = parts[pos as usize].tag >> 8
        }
        count
    }
    #[inline(never)]
    pub fn build(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if !self.schedule(r, n, p) {
            return false;
        }
        self.parts.push(Piece::default());
        let mut mass = self.terms.len() as u32;
        for &v in self.order.iter().rev() {
            let span = self.spans[v as usize];
            let mut receive = span.receive as usize;
            let mut send = span.begin as usize;
            let mut out = self.edges[send];
            let mut offset = 0;
            let mut lane = 0;
            let code = self.wide[v as usize].code;
            loop {
                let mut input = self.edges[receive];
                receive += 1;
                while input.w > 0 {
                    let (mut src, mut size, prev) = if input.head >= EXT {
                        (input.head - EXT, input.w, 0)
                    } else {
                        let x = self.parts[input.head as usize];
                        (x.src, x.w, input.head)
                    };
                    debug_assert!(size > 0 && size <= input.w);
                    input.w -= size;
                    input.head += 1;
                    self.count.arrival += 1;
                    if v == self.wide_mark.0 && self.wide_mark.1.wrapping_sub(lane) < size {
                        self.mark = (
                            src + self.wide_mark.1 - lane,
                            Self::length(&self.parts, prev),
                        )
                    }
                    lane += size;
                    let tag = prev << 8 | (code & 255);
                    while size > 0 {
                        let w = size.min(out.w - offset);
                        if out.to >= EXT {
                            let start = self.tape.len() as u32;
                            let mut link = tag;
                            loop {
                                self.tape.push(link as u8);
                                let j = link >> 8;
                                if j == 0 {
                                    break;
                                }
                                link = self.parts[j as usize].tag;
                            }
                            let len = self.tape.len() as u32 - start;
                            mass += w * len;
                            self.eq.push(Equation {
                                src,
                                dst: out.to - EXT + offset,
                                w,
                                start,
                                len,
                            });
                        } else {
                            if offset == 0 {
                                self.edges[send].head = self.parts.len() as u32
                            }
                            self.parts.push(Piece { src, w, tag });
                        }
                        offset += w;
                        size -= w;
                        src += w;
                        if offset == out.w {
                            send += 1;
                            if send < span.end as usize {
                                out = self.edges[send]
                            }
                            offset = 0;
                        }
                    }
                }
                if send == span.end as usize {
                    break;
                }
            }
            debug_assert_eq!(lane, code >> 8)
        }
        mass == n
            && self.mark.0 != NIL
            && self.parts.len() <= 1 + n as usize
            && self.tape.len() <= n as usize
    }

    // Untimed equivalence check. The indexed array below is NOT supplied
    // at any stage of constructing the grammar.
    pub fn check(&self, n: usize) -> Vec<u8> {
        let units = self.terms.len() as u32;
        let mut map = vec![None; (units + self.count.feedback) as usize];
        for &q in &self.eq {
            for h in 0..q.w {
                assert!(map[(q.src + h) as usize]
                    .replace((q.dst + h, q.start, q.len))
                    .is_none())
            }
        }
        assert!(map.iter().all(Option::is_some));
        let mut cycle = Vec::new();
        let (mut x, off) = self.mark;
        loop {
            let (y, start, len) = map[x as usize].unwrap();
            cycle.extend(
                self.tape[start as usize..(start + len) as usize]
                    .iter()
                    .rev()
                    .copied(),
            );
            x = if y < units {
                let t = self.terms[y as usize];
                cycle.push(t as u8);
                t >> 8
            } else {
                y
            };
            if x == self.mark.0 {
                break;
            }
            assert!(cycle.len() < n)
        }
        let h = off.rem_euclid(cycle.len() as i32) as usize;
        cycle.rotate_left(h);
        cycle.reverse();
        cycle.iter().copied().cycle().take(n).collect()
    }
}
