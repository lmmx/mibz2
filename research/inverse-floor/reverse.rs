// Algebra as in AN. Cold exceptional paths remain ordinary Open.
const STOPS: usize = 96;
#[derive(Clone, Copy, Default)]
struct Span {
    cur: u32,
    end: u32,
}
#[derive(Default)]
struct Slab {
    used: u32,
    next: u32,
}
pub struct Rename {
    r: Vec<u32>,
    slot: [Span; 256],
    thin: [u32; 256],
    head: [u32; 256],
    slabs: Vec<Slab>,
}
impl Default for Rename {
    fn default() -> Self {
        Self {
            r: vec![],
            slot: [Span::default(); 256],
            thin: [0; 256],
            head: [0; 256],
            slabs: vec![],
        }
    }
}
impl Rename {
    pub fn bytes(&self) -> (usize, usize) {
        (
            self.r.len() * 4 + self.slabs.len() * 8 + std::mem::size_of::<Self>(),
            self.r.capacity() * 4 + self.slabs.capacity() * 8 + std::mem::size_of::<Self>(),
        )
    }
    fn reset(&mut self) {
        self.slot.fill(Span::default());
        self.thin.fill(0);
        self.head.fill(0);
        self.slabs.clear();
        self.slabs.push(Slab::default());
    }
    #[inline(always)]
    fn size<const K: u32>(&self, a: usize) -> u32 {
        let p = self.slot[a];
        self.thin[a]
            + if K == 0 || p.cur == 0 {
                0
            } else {
                K - (p.end - p.cur)
            }
    }
    #[inline(always)]
    fn seal<const K: u32>(&mut self, a: usize, next: u32) {
        let p = self.slot[a];
        if p.cur == 0 {
            self.head[a] = next;
        } else {
            let used = K - (p.end - p.cur);
            self.thin[a] += used;
            self.slabs[(p.end / K) as usize] = Slab { used, next };
        }
    }
    #[cold]
    #[inline(never)]
    fn open<const K: u32>(&mut self, a: usize, w: u32) -> u32 {
        let id = self.slabs.len() as u32;
        self.seal::<K>(a, id);
        self.slabs.push(Slab::default());
        let x = (id - 1) * K;
        self.slot[a] = Span {
            cur: x + w,
            end: x + K,
        };
        x
    }
    #[inline(always)]
    fn mint<const K: u32>(&mut self, a: usize, w: u32, m: u32) {
        let (x, d) = if K == 0 {
            let x = (self.thin[a] << 8) | a as u32;
            self.thin[a] += w;
            (x, 256)
        } else {
            let p = self.slot[a];
            let next = p.cur + w;
            let x = if next <= p.end {
                self.slot[a].cur = next;
                p.cur
            } else {
                self.open::<K>(a, w)
            };
            (x, 1)
        };
        let ramp: [u32; 16] = std::array::from_fn(|j| x + d * j as u32);
        self.r[m as usize..m as usize + 16].copy_from_slice(&ramp);
    }
    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn thick<const K: u32>(
        &mut self,
        r: &[u16],
        i: &mut usize,
        mut w: u32,
        a: usize,
        pos: u32,
        p: u32,
        m: &mut u32,
        st: &mut StripState<'_>,
    ) -> u32 {
        if w == 127 {
            while *i < r.len() && (r[*i] >> 8) as usize == a {
                w += u32::from(r[*i] & 255);
                *i += 1;
                st.merged += 1;
            }
        }
        let seen = self.size::<K>(a);
        if p.wrapping_sub(pos) >= w {
            st.push_strip(a as u8, pos, w, seen);
        } else {
            if pos < p {
                st.push_strip(a as u8, pos, p - pos, seen);
            }
            st.mark = *m;
            st.mark_byte = a as u8;
            self.mint::<K>(a, 1, *m);
            *m += 1;
            if p + 1 < pos + w {
                st.push_strip(a as u8, p + 1, pos + w - p - 1, seen + 1);
            }
        }
        pos + w
    }
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn batch<const K: u32, const NO_MARK: bool>(
        &mut self,
        r: &[u16],
        end: usize,
        mut i: usize,
        mut m: u32,
        mut pos: u32,
        p: u32,
        st: &mut StripState<'_>,
    ) -> (usize, u32, u32) {
        let chunk = &r[..end];
        while i < chunk.len() {
            let rec = chunk[i];
            i += 1;
            let a = (rec >> 8) as usize;
            let w = u32::from(rec & 255);
            if w <= LIMIT {
                if !NO_MARK && p.wrapping_sub(pos) < w {
                    st.mark = m + p.wrapping_sub(pos);
                    st.mark_byte = a as u8;
                }
                self.mint::<K>(a, w, m);
                m += w;
                pos += w;
            } else {
                pos = self.thick::<K>(r, &mut i, w, a, pos, p, &mut m, st);
            }
        }
        (i, m, pos)
    }
    fn first<const K: u32>(&mut self, k: &mut Kernel, r: &[u16], n: u32, p: u32) -> (First, usize) {
        self.reset();
        let mut st = StripState {
            edges: &mut k.edges,
            ns: 0,
            cap_strips: Cap::NONE.strips,
            thick: [0; 256],
            thick_rows: [0; 256],
            mark: 0,
            mark_byte: 0,
            merged: 0,
        };
        let (mut i, mut m, mut pos) = (0usize, 0u32, 0u32);
        while i < r.len() {
            let end = (i + 256).min(r.len());
            let nrec = (end - i) as u32;
            let need = ((m + nrec * LIMIT).min(n) + 16) as usize;
            if self.r.len() < need {
                self.r.resize(need, 0);
            }
            (i, m, pos) = if pos > p || p - pos >= 127 * nrec {
                self.batch::<K, true>(r, end, i, m, pos, p, &mut st)
            } else {
                self.batch::<K, false>(r, end, i, m, pos, p, &mut st)
            };
        }
        if K > 0 {
            for a in 0..256 {
                self.seal::<K>(a, 0);
            }
        }
        assert_eq!(pos, n);
        (
            First {
                m,
                thin: self.thin,
                thick: st.thick,
                thick_rows: st.thick_rows,
                mark: st.mark,
                mark_byte: st.mark_byte,
                runs: r.len() - st.merged,
            },
            st.ns,
        )
    }
    #[inline(always)]
    fn permute<const K: u32>(&self, i: usize, base: &[u32; 256]) -> u32 {
        let x = self.r[i];
        if K == 0 {
            base[(x & 255) as usize] + (x >> 8)
        } else {
            x
        }
    }
    #[inline(never)]
    fn copy<const K: u32>(&self, k: &mut Kernel, bits: u32, base: &[u32; 256]) {
        let dst = &mut k.edges;
        if K == 0 {
            let mut v = 0usize;
            for &b in &k.bands {
                let end = b.end() as usize;
                let from = b.dst() as usize;
                let tag = b.code() << bits;
                for (y, &x) in dst[v..end].iter_mut().zip(&self.r[from..from + (end - v)]) {
                    *y = tag | (base[(x & 255) as usize] + (x >> 8));
                }
                v = end;
            }
        } else {
            let mut bi = 0usize;
            let mut v = 0;
            let mut before = 0;
            for mut id in self.head {
                while id != 0 {
                    let x = &self.slabs[id as usize];
                    let stop = v + x.used;
                    let mut dst_pos = ((id - 1) * K) as usize;
                    while v < stop {
                        let b = k.bands[bi];
                        let src = (b.dst() + (v - before)) as usize;
                        let tag = b.code() << bits;
                        let len = (stop.min(b.end()) - v) as usize;
                        for (y, &x) in dst[dst_pos..dst_pos + len]
                            .iter_mut()
                            .zip(&self.r[src..src + len])
                        {
                            *y = tag | x;
                        }
                        dst_pos += len;
                        v += len as u32;
                        if v == b.end() {
                            before = v;
                            bi += 1;
                        }
                    }
                    id = x.next;
                }
            }
            assert_eq!(bi, k.bands.len());
        }
    }
}
impl Supply {
    pub fn price(&self) -> [u128; 2] {
        self.kernel.price
    }
    pub fn reverse<const K: u32>(
        &mut self,
        r: &mut Rename,
        p: u32,
    ) -> Option<(usize, [usize; STOPS])> {
        let records = self.runs.records();
        if !records_injective(records) {
            return None;
        }
        let (m, space, root, bits, anchors) =
            self.kernel.backwards::<K>(r, records, self.n as u32, p)?;
        self.m = space + STOPS;
        self.mark = root;
        self.bits = bits;
        Some((m, anchors))
    }
    pub fn reverse_test<const K: u32>(
        &mut self,
        r: &mut Rename,
        col: &[u8],
        p: u32,
    ) -> Option<(usize, [usize; STOPS])> {
        self.n = col.len();
        let mut rec: Vec<u16> = vec![];
        for &x in col {
            let b = u16::from(x) << 8;
            if let Some(i) = rec.last_mut() {
                if *i & 0xff00 == b && *i & 255 < 127 {
                    *i += 1;
                    continue;
                }
            }
            rec.push(b + 1);
        }
        let (m, space, root, bits, anchors) =
            self.kernel.backwards::<K>(r, &rec, self.n as u32, p)?;
        self.m = space + STOPS;
        self.mark = root;
        self.bits = bits;
        Some((m, anchors))
    }
}
impl Kernel {
    fn backwards<const K: u32>(
        &mut self,
        r: &mut Rename,
        records: &[u16],
        n: u32,
        p: u32,
    ) -> Option<(usize, usize, u32, u32, [usize; STOPS])> {
        assert!(K == 0 || (16..=1024).contains(&K));
        let (f, ns) = r.first::<K>(self, records, n, p);
        let t = std::time::Instant::now();
        self.price_induction::<true>(&f, ns, n);
        self.price[0] = t.elapsed().as_nanos();
        let t = std::time::Instant::now();
        let m = f.m as usize;
        let space = if K == 0 {
            m
        } else {
            (r.slabs.len() - 1) * K as usize
        };
        let bits = (usize::BITS - (space + STOPS - 1).leading_zeros()).max(1);
        let stop = (u32::MAX >> bits).min(65535);
        if self.lens.len() > stop as usize {
            return None;
        }
        if self.edges.len() < space + STOPS {
            self.edges.resize(space + STOPS, 0);
        }
        self.extra.clear();
        self.predecessor = None;
        let base = if K == 0 { starts(f.thin) } else { [0; 256] };
        r.copy::<K>(self, bits, &base);
        let root = r.permute::<K>(f.mark as usize, &base);
        let mut anchors = [0; STOPS];
        if m >= STOPS {
            for i in 0..STOPS {
                self.edges[space + i] = (stop << bits) | (space + i) as u32;
                anchors[i] = r.permute::<K>((f.mark as usize + i * m / STOPS) % m, &base) as usize;
            }
        }
        self.price[1] = t.elapsed().as_nanos();
        Some((m, space, root, bits, anchors))
    }
}
