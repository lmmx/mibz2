impl Pages {
    #[inline]
    fn epoch(&self, m: u32) -> usize {
        let mut e = 0;
        while m >= self.ends[e] {
            e += 1;
        }
        e
    }
    fn physical(&self, m: u32) -> u32 {
        ((self.epoch(m) as u32) << 16) + u32::from(self.names[m as usize])
    }
    fn dense(&self, n: usize) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(n);
        let mut i = 0;
        for s in 0..=self.first.m {
            while i < self.rods.len() && self.rods[i] as usize == bytes.len() {
                let v = self.rods[i + 2];
                bytes.resize(bytes.len() + (v >> 8) as usize, v as u8);
                i += 3;
            }
            if s < self.first.m {
                bytes.push(self.shelf[self.physical(s) as usize / P] as u8);
            }
        }
        assert_eq!(n, bytes.len());
        bytes
    }
    fn by_letter(&self, v: &mut Vec<u32>) {
        let mut counts = [0; 256];
        for &z in &self.shelf {
            counts[z as u8 as usize] += u32::from(z >= 256);
        }
        let mut w = starts(counts);
        if v.len() < self.shelf.len() {
            v.resize(self.shelf.len(), 0);
        }
        for (i, &z) in self.shelf.iter().enumerate() {
            if z >= 256 {
                let pos = &mut w[z as u8 as usize];
                v[*pos as usize] = ((i as u32) * P as u32) | (u32::from(z >> 8) << 24);
                *pos += 1;
            }
        }
    }
    #[inline(never)]
    fn wire(&self, bands: &[Band], edges: &mut [u32], bits: u32, order: &mut Vec<u32>) {
        self.by_letter(order);
        let mut page = 0;
        let mut x = 0;
        let mut end = 0;
        let mut i = 0;
        for &b in bands {
            let mut source = b.dst();
            let mut e = self.epoch(source);
            let code = b.code() << bits;
            while i < b.end() {
                if x == end {
                    let value = order[page];
                    page += 1;
                    x = value & 0xffffff;
                    end = x + (value >> 24);
                }
                let n = (b.end() - i).min(end - x).min(self.ends[e] - source);
                let a = &self.names[source as usize..(source + n) as usize];
                let d = &mut edges[x as usize..(x + n) as usize];
                let word = code | ((e as u32) << 16);
                for (to, &z) in d.iter_mut().zip(a) {
                    *to = word | u32::from(z);
                }
                x += n;
                source += n;
                i += n;
                e += usize::from(source == self.ends[e]);
            }
        }
        assert_eq!(i, self.first.m);
        assert_eq!(x, end);
    }
    #[cfg(confirm)]
    fn check(&self, n: usize, p: u32, k: &Kernel, bits: u32) {
        let last = self.dense(n);
        let mut start = starts(std::array::from_fn(|a| {
            self.first.thin[a] + self.first.thick_rows[a]
        }));
        let mut psi = vec![0; n];
        for (i, &c) in last.iter().enumerate() {
            let q = &mut start[c as usize];
            psi[*q as usize] = i;
            *q += 1;
        }
        let mut live = vec![false; n];
        let mut j = 0;
        while j < n {
            let mut h = j + 1;
            while h < n && last[h] == last[j] {
                h += 1;
            }
            if h - j <= 16 {
                live[j..h].fill(true);
            }
            j = h;
        }
        live[p as usize] = true;
        let mut inv = vec![n; self.shelf.len() * P];
        let mut t = 0;
        for (j, &ok) in live.iter().enumerate() {
            if ok {
                let y = self.physical(t) as usize;
                assert_eq!(inv[y], n);
                inv[y] = j;
                t += 1;
            }
        }
        assert_eq!(t, self.first.m);
        assert_eq!(inv[self.physical(self.first.mark) as usize], p as usize);
        let mask = (1 << bits) - 1;
        for (x, &end) in inv.iter().enumerate() {
            if end == n {
                continue;
            }
            let v = k.edges[x];
            let mut z = inv[(v & mask) as usize];
            let id = (v >> bits) as usize;
            let len = k.lens[id];
            let word = if len == LONG {
                long_word(&k.inline16[id], &k.spelling)
            } else {
                &k.inline16[id][..len as usize]
            };
            assert!(!word.is_empty());
            for (i, &b) in word.iter().enumerate() {
                assert_eq!(i == 0, live[z]);
                z = psi[z];
                assert_eq!(b, last[z]);
            }
            assert_eq!(z, end);
        }
    }
    pub(super) fn invert(&self, k: &mut Kernel, n: usize, p: u32, out: &mut Vec<u8>) {
        let m = self.first.m as usize;
        let extent = self.shelf.len() * P;
        let bits = u32::BITS - ((extent - 1) as u32).leading_zeros();
        if k.edges.len() < self.rods.len() {
            k.edges.resize(self.rods.len(), 0);
        }
        k.edges[..self.rods.len()].copy_from_slice(&self.rods);
        k.backward_induction(&self.first, self.rods.len() / 3, n as u32);
        if k.lens.len() <= (u32::MAX >> bits).min(65535) as usize && extent < 1 << 24 {
            if k.edges.len() < extent {
                k.edges.resize(extent, 0);
            }
            self.wire(&k.bands, &mut k.edges[..extent], bits, &mut k.page_order);
            #[cfg(confirm)]
            self.check(n, p, k, bits);
            let anchors = std::array::from_fn(|i| {
                self.physical(((self.first.mark as usize + i * m / 96) % m) as u32) as usize
            });
            if tour::sparse(
                &mut k.edges[..extent],
                &k.spelling,
                &k.inline16,
                &k.lens,
                n,
                bits,
                m,
                anchors,
                &mut k.segments,
                out,
            ) {
                #[cfg(audit)]
                eprintln!(
                    "sparse {n} {m} {extent} {bits} {} {} {} {} {} {} {}",
                    self.rods.len() / 3,
                    k.bands.len(),
                    k.segments.advances,
                    self.hot,
                    self.names.capacity(),
                    self.shelf.capacity(),
                    k.page_order.capacity()
                );
                return;
            }
        }
        #[cfg(audit)]
        eprintln!("dense {n} {m}");
        let last = self.dense(n);
        let counts = std::array::from_fn(|j| self.first.thin[j] + self.first.thick_rows[j]);
        let mut fallback = Segmented::default();
        fallback.invert(&last, &counts, p, out);
    }
}
