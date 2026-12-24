//! Ordered external forests. All offsets and labels are regenerated from Runs.
//! The external ordinal space is distinct from both row and text coordinates.
const NIL: u32 = u32::MAX;
const END: u32 = 1 << 31;
const VAL: u32 = 1 << 30;
const MASK: u32 = VAL - 1;
#[derive(Clone, Copy, Debug)]
struct Text {
    pos: u32,
    len: u32,
    mark: u32,
    lane: u32,
}
const EMPTY: Text = Text {
    pos: 0,
    len: 0,
    mark: NIL,
    lane: 0,
};
impl Text {
    #[inline]
    fn cut(mut self, skip: u32, w: u32) -> Self {
        self.lane = self.lane.wrapping_sub(skip);
        if self.lane >= w {
            self.mark = NIL
        }
        self
    }
    #[inline]
    fn cat<const WRITE: bool>(self, y: Self, tape: &mut Vec<u8>) -> Self {
        if self.len == 0 {
            return y;
        }
        if y.len == 0 {
            return self;
        }
        let mut z = self;
        if y.mark != NIL {
            debug_assert_eq!(z.mark, NIL);
            z.mark = self.len + y.mark;
            z.lane = y.lane
        }
        if WRITE && self.pos + self.len != y.pos {
            if self.pos + self.len != tape.len() as u32 {
                z.pos = tape.len() as u32;
                tape.extend_from_within(self.pos as usize..(self.pos + self.len) as usize)
            }
            tape.extend_from_within(y.pos as usize..(y.pos + y.len) as usize)
        }
        z.len += y.len;
        z
    }
}
#[derive(Clone, Copy)]
struct Arc {
    w: u32,
    text: Text,
    next: u32,
}
#[derive(Clone, Copy, Default)]
struct Pair {
    input: u32,
    output: u32,
    extent: u32,
}
#[derive(Clone, Copy)]
struct Group {
    ins: u32,
    outs: u32,
    ni: u32,
    no: u32,
}
#[derive(Clone, Copy)]
struct Wire {
    w: u32,
    text: Text,
    up: u32,
    down: u32,
}
#[derive(Clone, Copy)]
struct Leaf {
    port: u32,
    w: u32,
    text: Text,
}
#[derive(Clone, Copy)]
struct Eqn {
    src: u32,
    dst: u32,
    w: u32,
    text: Text,
}
#[derive(Default)]
struct Layer {
    edges: Vec<Arc>,
    pairs: Vec<Pair>,
    heads: Vec<(u32, u32)>,
}
impl Layer {
    fn reset(&mut self) {
        self.edges.clear();
        self.pairs.clear();
        self.heads.clear()
    }
    #[inline]
    fn edge(&mut self, src: u32, dst: u32, w: u32, text: Text) {
        let id = self.edges.len() as u32;
        if src >= END {
            self.heads.push((id, src))
        }
        self.edges.push(Arc { w, text, next: dst });
    }
}
#[derive(Default)]
pub struct Builder {
    tape: Vec<u8>,
    input: Vec<u32>,
    output: Vec<u32>,
    wide: Vec<(u32, u32)>,
    raw_units: Vec<u8>,
    pub terms: Vec<u32>,
    a: Layer,
    b: Layer,
    groups: Vec<Group>,
    inwire: Vec<(u32, u32)>,
    wires: Vec<Wire>,
    peaks: Vec<(u32, u32, Text)>,
    stack: Vec<(u32, Text)>,
    lhs: Vec<Leaf>,
    rhs: Vec<Leaf>,
    eqs: Vec<Eqn>,
    start: Option<(bool, u32, u32)>,
    pub rounds: usize,
    pub arcs: usize,
    pub overlays: usize,
    pub material: usize,
}
impl Builder {
    pub fn memory(&self) -> usize {
        fn mem<T>(v: &Vec<T>) -> usize {
            v.capacity() * std::mem::size_of::<T>()
        }
        let layer = |z: &Layer| mem(&z.edges) + mem(&z.heads) + mem(&z.pairs);
        mem(&self.tape)
            + mem(&self.input)
            + mem(&self.output)
            + mem(&self.wide)
            + mem(&self.raw_units)
            + mem(&self.terms)
            + layer(&self.a)
            + layer(&self.b)
            + mem(&self.groups)
            + mem(&self.inwire)
            + mem(&self.wires)
            + mem(&self.peaks)
            + mem(&self.stack)
            + mem(&self.lhs)
            + mem(&self.rhs)
            + mem(&self.eqs)
    }
    pub fn fingerprint(&self) -> (usize, usize, usize, usize, usize, usize) {
        (
            self.rounds,
            self.arcs,
            self.overlays,
            self.material,
            self.eqs.len(),
            self.tape.len(),
        )
    }
    #[inline(never)]
    pub fn prepare(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if p >= n || n > 900000 {
            return false;
        }
        self.start = None;
        self.a.reset();
        self.b.reset();
        self.tape.clear();
        self.tape.extend(0..=255);
        self.eqs.clear();
        self.input.clear();
        self.output.clear();
        self.raw_units.clear();
        self.rounds = 0;
        self.arcs = 0;
        self.overlays = 0;
        self.material = 0;
        let mut freq = [0u32; 256];
        let mut single = [0u32; 256];
        let mut count = [0usize; 256];
        let mut i = 0;
        let mut pos = 0;
        let mut hole = 0;
        while i < r.len() {
            let x = r[i];
            i += 1;
            let c = (x >> 8) as usize;
            let mut w = (x & 255) as u32;
            while i < r.len() && (r[i] >> 8) as usize == c {
                w += (r[i] & 255) as u32;
                i += 1
            }
            if w == 0 || pos + w > n {
                return false;
            }
            if w == 1 {
                if pos == p {
                    self.start = Some((true, self.raw_units.len() as u32, 0))
                }
                self.raw_units.push(c as u8);
                single[c] += 1;
                hole += 1;
            } else {
                if hole > 0 {
                    let j = self.raw_units.len() as u32 - hole;
                    self.output.push(self.a.edges.len() as u32);
                    self.a.edge(0, END | VAL | j, hole, EMPTY);
                    hole = 0
                }
                let text = Text {
                    pos: c as u32,
                    len: 1,
                    mark: if p.wrapping_sub(pos) < w { 0 } else { NIL },
                    lane: p.wrapping_sub(pos),
                };
                self.output.push(self.a.edges.len() as u32);
                self.a.edge(0, freq[c], w, text);
                count[c] += 1;
            }
            freq[c] += w;
            pos += w;
        }
        if pos != n || self.raw_units.is_empty() {
            return false;
        }
        if hole > 0 {
            let j = self.raw_units.len() as u32 - hole;
            self.output.push(self.a.edges.len() as u32);
            self.a.edge(0, END | VAL | j, hole, EMPTY)
        }
        let (mut a, mut b, mut q) = (0, 0, 0);
        for j in 0..256 {
            let z = freq[j];
            freq[j] = a;
            a += z;
            let z = single[j];
            single[j] = b;
            b += z;
            let z = count[j];
            count[j] = q;
            q += z;
        }
        self.terms.clear();
        self.terms.reserve(self.raw_units.len());
        for &c in &self.raw_units {
            let t = &mut single[c as usize];
            self.terms.push((*t << 8) | c as u32);
            *t += 1;
        }
        self.wide.resize(q, (0, 0));
        for (id, e) in self.a.edges.iter().enumerate() {
            if e.next < END {
                let c = e.text.pos as usize;
                self.wide[count[c]] = (freq[c] + e.next, id as u32);
                count[c] += 1
            }
        }
        let mut at = 0;
        let mut port = 0;
        for &(s, id) in &self.wide {
            if at < s {
                self.input.push(self.a.edges.len() as u32);
                self.a.edge(END | port, 0, s - at, EMPTY);
                port += s - at;
            }
            self.input.push(id);
            at = s + self.a.edges[id as usize].w;
        }
        if at < n {
            self.input.push(self.a.edges.len() as u32);
            self.a.edge(END | port, 0, n - at, EMPTY)
        }
        self.a.pairs.push(Pair {
            input: 0,
            output: 0,
            extent: n,
        });
        true
    }
    // First round uses two explicit orders. Other rounds inherit contiguous
    // left and right slices of the preceding peak's overlay, one per valley.
    #[inline(never)]
    fn zip<const FIRST: bool>(&mut self) {
        self.groups.clear();
        self.inwire.clear();
        self.wires.clear();
        self.peaks.clear();
        self.b.reset();
        let input = |i: u32| if FIRST { self.input[i as usize] } else { i };
        let output = |i: u32| if FIRST { self.output[i as usize] } else { i };
        let e = &mut self.a.edges;
        for pair in &self.a.pairs {
            let (mut a, mut b, mut size) = (pair.input, pair.output, pair.extent);
            while size > 0 {
                let x = input(a) as usize;
                let y = output(b);
                let mut u = e[x].w;
                let mut v = e[y as usize].w;
                if u == v {
                    e[x].next = y;
                    a += 1;
                    b += 1;
                } else {
                    let g = self.groups.len() as u32;
                    let fi = self.inwire.len() as u32;
                    let fo = self.a.heads.len() as u32;
                    let start = a;
                    let top = b;
                    a += 1;
                    b += 1;
                    while u != v {
                        if u < v {
                            u += e[input(a) as usize].w;
                            a += 1
                        } else {
                            v += e[output(b) as usize].w;
                            b += 1
                        }
                    }
                    for k in start..a {
                        e[input(k) as usize].next = END | self.inwire.len() as u32;
                        self.inwire.push((g, 0));
                    }
                    for k in top..b {
                        self.a.heads.push((output(k), g))
                    }
                    self.groups.push(Group {
                        ins: fi,
                        outs: fo,
                        ni: a - start,
                        no: b - top,
                    });
                    if a - start > 1 && b - top > 1 {
                        self.peaks.push((g, g, EMPTY))
                    }
                }
                size -= u;
            }
        }
    }
    #[inline]
    fn settle(&mut self, s: u32, t: u32, w: u32, text: Text) {
        debug_assert!(s >= END && t >= END);
        self.eqs.push(Eqn {
            src: s & MASK,
            dst: t & MASK,
            w,
            text,
        });
        if text.mark != NIL {
            self.start = Some((false, (s & MASK) + text.lane, text.mark))
        }
    }
    #[inline(never)]
    fn compress<const WRITE: bool>(&mut self) -> bool {
        let mut used = 0;
        self.wires.reserve(self.a.heads.len());
        for id in 0..self.a.heads.len() {
            let (first, src) = self.a.heads[id];
            let mut x = self.a.edges[first as usize];
            used += 1;
            while x.next < END {
                let y = self.a.edges[x.next as usize];
                x.text = x.text.cat::<WRITE>(y.text, &mut self.tape);
                x.next = y.next;
                used += 1
            }
            // Distinguish external targets (END|ordinal) from a group slot
            // by marking external targets with the VAL bit before the zip.
            let dst = if x.next & VAL != 0 {
                x.next & !VAL
            } else {
                let place = &mut self.inwire[(x.next & MASK) as usize];
                place.1 = id as u32;
                place.0
            };
            let mut up = src;
            let mut down = dst;
            if src >= END && dst >= END {
                self.settle(src, dst, x.w, x.text)
            } else {
                let split = src < END && self.groups[src as usize].no > 1;
                let merge = dst < END && self.groups[dst as usize].ni > 1;
                if split && merge {
                    up = VAL | self.b.pairs.len() as u32;
                    down = up;
                    self.b.pairs.push(Pair {
                        extent: x.w,
                        ..Pair::default()
                    });
                } else if !split && !merge {
                    self.peaks.push((src, dst, x.text))
                }
            }
            self.wires.push(Wire {
                w: x.w,
                text: x.text,
                up,
                down,
            })
        }
        used == self.a.edges.len()
    }
    #[inline(never)]
    fn leaves<const UP: bool, const WRITE: bool>(&mut self, root: u32, other: u32, peak: Text) {
        let list = if UP { &mut self.lhs } else { &mut self.rhs };
        list.clear();
        let ctx = if UP { peak } else { EMPTY };
        if root >= END {
            let g = self.groups[other as usize];
            let i = if UP {
                self.inwire[g.ins as usize].1
            } else {
                g.outs
            };
            list.push(Leaf {
                port: root,
                w: self.wires[i as usize].w,
                text: ctx,
            });
            return;
        }
        self.stack.push((root, ctx));
        while let Some((z, c)) = self.stack.pop() {
            if z >= END {
                let x = self.wires[(z & MASK) as usize];
                list.push(Leaf {
                    port: if UP { x.up } else { x.down },
                    w: x.w,
                    text: c,
                });
                continue;
            }
            let g = self.groups[z as usize];
            let (base, len) = if UP { (g.ins, g.ni) } else { (g.outs, g.no) };
            let mut off = 0;
            let bottom = self.stack.len();
            for j in base..base + len {
                let i = if UP { self.inwire[j as usize].1 } else { j };
                let x = self.wires[i as usize];
                let port = if UP { x.up } else { x.down };
                let q = c.cut(off, x.w);
                let text = if UP {
                    x.text.cat::<WRITE>(q, &mut self.tape)
                } else if port < VAL || port >= END {
                    q.cat::<WRITE>(x.text, &mut self.tape)
                } else {
                    q
                };
                self.stack
                    .push((if port >= VAL { END | i } else { port }, text));
                off += x.w;
            }
            self.stack[bottom..].reverse()
        }
    }
    #[inline(never)]
    fn overlay<const WRITE: bool>(&mut self) {
        for k in 0..self.peaks.len() {
            let (g, h, word) = self.peaks[k];
            self.leaves::<true, WRITE>(g, h, word);
            self.leaves::<false, WRITE>(h, g, word);
            let (mut a, mut b, mut l, mut r) = (0, 0, 0, 0);
            while a < self.lhs.len() {
                let x = self.lhs[a];
                let y = self.rhs[b];
                let w = (x.w - l).min(y.w - r);
                let text = x
                    .text
                    .cut(l, w)
                    .cat::<WRITE>(y.text.cut(r, w), &mut self.tape);
                self.material += text.len as usize;
                self.overlays += 1;
                if x.port >= END && y.port >= END {
                    self.settle(x.port + l, y.port + r, w, text)
                } else {
                    let id = self.b.edges.len() as u32;
                    if l == 0 && x.port < END {
                        self.b.pairs[(x.port & MASK) as usize].output = id
                    }
                    if r == 0 && y.port < END {
                        self.b.pairs[(y.port & MASK) as usize].input = id
                    }
                    self.b.edge(
                        if x.port >= END { x.port + l } else { 0 },
                        if y.port >= END { y.port + r | VAL } else { 0 },
                        w,
                        text,
                    )
                }
                l += w;
                r += w;
                if l == x.w {
                    l = 0;
                    a += 1
                }
                if r == y.w {
                    r = 0;
                    b += 1
                }
            }
            debug_assert_eq!(b, self.rhs.len())
        }
    }
    pub fn build<const WRITE: bool>(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if !self.prepare(r, n, p) {
            return false;
        }
        let mut size = n;
        while !self.a.edges.is_empty() {
            if self.rounds == 32 || self.tape.len() > 8 * n as usize + 256 {
                return false;
            }
            self.arcs += self.a.edges.len();
            if self.rounds == 0 {
                self.zip::<true>()
            } else {
                self.zip::<false>()
            }
            self.rounds += 1;
            if !self.compress::<WRITE>() {
                return false;
            }
            self.overlay::<WRITE>();
            let new: u32 = self.b.pairs.iter().map(|x| x.extent).sum();
            if new != 0 && new >= size {
                return false;
            }
            size = new;
            std::mem::swap(&mut self.a, &mut self.b);
        }
        self.start.is_some()
    }
    /// Differential checker only. A binary search per occurrence is not the
    /// proposed consumer. No text-position trace is part of the constructor.
    pub fn check(&mut self, n: usize) -> Vec<u8> {
        let (mut terminal, mut i, off) = self.start.unwrap();
        self.eqs.sort_unstable_by_key(|x| x.src);
        let mut mass = self.terms.len();
        let mut start = 0;
        for x in &self.eqs {
            assert_eq!(start, x.src);
            start += x.w;
            mass += (x.w * x.text.len) as usize
        }
        assert_eq!(mass, n);
        assert_eq!(start as usize, self.terms.len());
        let mut buf = Vec::with_capacity(n);
        let origin = (terminal, i);
        loop {
            if terminal {
                let t = self.terms[i as usize];
                buf.push(t as u8);
                i = t >> 8
            } else {
                let j = self.eqs.partition_point(|x| x.src <= i) - 1;
                let x = self.eqs[j];
                assert!(i - x.src < x.w);
                i = x.dst + (i - x.src);
                buf.extend_from_slice(
                    &self.tape[x.text.pos as usize..(x.text.pos + x.text.len) as usize],
                );
            }
            terminal = !terminal;
            if (terminal, i) == origin {
                break;
            }
        }
        buf.rotate_left(off as usize);
        buf.reverse();
        while buf.len() < n {
            buf.extend_from_within(..buf.len().min(n - buf.len()))
        }
        buf
    }
}
