//! An alternative construction in a scratch archive of the real decoder.
#![forbid(unsafe_code)]
use super::*;

#[derive(Default)]
pub(super) struct Tape {
    words: Vec<u32>,
}

impl Tape {
    #[cold]
    #[inline(never)]
    fn grow(&mut self, n: usize) {
        self.words.resize(n.max(2 * self.words.len()).max(4096), 0);
    }
    #[inline(always)]
    fn put(&mut self, m: u32, z: u32, width: u32) {
        let i = m as usize;
        if i + 16 > self.words.len() {
            self.grow(i + 16);
        }
        let block = &mut self.words[i..i + 16];
        if cfg!(short) && width <= 4 {
            block[..4].copy_from_slice(&[z, z + 1, z + 2, z + 3]);
        } else {
            block.copy_from_slice(&std::array::from_fn::<_, 16, _>(|j| z + j as u32));
        }
    }

    #[cold]
    #[inline(never)]
    fn long(
        &mut self,
        st: &mut StripState<'_>,
        thin: &mut [u32; 256],
        i: &mut usize,
        rec: u16,
        records: &[u16],
        p: u32,
        m: &mut u32,
        pos: &mut u32,
    ) {
        let a = usize::from(rec >> 8);
        let mut w = u32::from(rec & 255);
        if w == 127 {
            while *i < records.len() && records[*i] >> 8 == rec >> 8 {
                w += u32::from(records[*i] & 255);
                *i += 1;
                st.merged += 1;
            }
        }
        let x = *pos;
        *pos += w;
        if p.wrapping_sub(x) >= w {
            st.push_strip(a as u8, x, w, thin[a]);
            return;
        }
        if x < p {
            st.push_strip(a as u8, x, p - x, thin[a]);
        }
        st.mark = *m;
        st.mark_byte = a as u8;
        self.put(*m, (a as u32) << 24 | thin[a], 1);
        *m += 1;
        thin[a] += 1;
        if p + 1 < x + w {
            st.push_strip(a as u8, p + 1, x + w - p - 1, thin[a]);
        }
    }

    fn scan(
        &mut self,
        edges: &mut Vec<u32>,
        records: &[u16],
        p: u32,
        cap: Cap,
    ) -> Option<(First, usize)> {
        let mut st = StripState {
            edges,
            ns: 0,
            cap_strips: cap.strips,
            thick: [0; 256],
            thick_rows: [0; 256],
            mark: 0,
            mark_byte: 0,
            merged: 0,
        };
        let mut thin = [0u32; 256];
        let (mut i, mut pos, mut m) = (0, 0, 0);
        while i < records.len() {
            let rec = records[i];
            let w = u32::from(rec & 255);
            let a = usize::from(rec >> 8);
            i += 1;
            if w <= LIMIT {
                if p.wrapping_sub(pos) < w {
                    st.mark = m + (p - pos);
                    st.mark_byte = a as u8;
                }
                self.put(m, (a as u32) << 24 | thin[a], w);
                thin[a] += w;
                m += w;
                pos += w;
            } else {
                self.long(
                    &mut st, &mut thin, &mut i, rec, records, p, &mut m, &mut pos,
                );
            }
        }
        if m > cap.m || st.ns > cap.strips {
            return None;
        }
        Some((
            First {
                thick_rows: st.thick_rows,
                thin,
                thick: st.thick,
                m,
                mark: st.mark,
                mark_byte: st.mark_byte,
                runs: records.len() - st.merged,
            },
            st.ns,
        ))
    }

    fn wire(&self, bands: &[Band], edges: &mut [u32], f: &First, bits: u32) -> u32 {
        let mut base = starts(f.thin);
        for (j, x) in base.iter_mut().enumerate() {
            *x = (*x).wrapping_sub((j as u32) << 24);
        }
        let resolve = |z: u32| z.wrapping_add(base[(z >> 24) as usize]);
        let mut i = 0;
        for &b in bands {
            let j = b.end() as usize;
            let start = b.dst() as usize;
            let src = &self.words[start..start + (j - i)];
            let dest = &mut edges[i..j];
            let code = b.code() << bits;
            for (to, &name) in dest.iter_mut().zip(src) {
                *to = code | resolve(name);
            }
            i = j;
        }
        assert_eq!(i, f.m as usize);
        resolve(self.words[f.mark as usize])
    }
}

impl Kernel {
    // Same induction as the real path. Strip x endpoints and their sorted
    // list are the only data it needs from scan besides the histogram.
    fn backward_induction(&mut self, f: &First, ns: usize, n: u32) -> Counts {
        let m = f.m as usize;
        let all = std::array::from_fn(|i| f.thin[i] + f.thick_rows[i]);
        let first = starts(all);
        let mut write = starts(f.thick);
        let need = self.arena_words(ns, m);
        if self.edges.len() < need {
            self.edges.reserve_exact(need - self.edges.len());
            self.edges.resize(need, 0);
        }
        let (strips, tail) = self.edges.split_at_mut(3 * ns);
        for (i, strip) in strips.chunks_exact_mut(3).enumerate() {
            let c = (strip[2] & 255) as usize;
            strip[1] += first[c];
            tail[write[c] as usize] = i as u32;
            write[c] += 1;
        }
        self.bands.clear();
        self.spelling.clear();
        self.spelling.reserve_exact(48 * 1024);
        self.offsets.clear();
        let mut stats = Counts {
            n: n as usize,
            runs: f.runs,
            retained: m,
            thick: ns,
            ..Counts::default()
        };
        self.induced(ns, n, &f.thin, &mut stats);
        stats.bands = self.bands.len();
        stats.table_bytes = 4 * m;
        stats
    }

    // Outer None means retry with the original constructor. An inner
    // None is a real cap refusal and keeps the original dense fallback.
    pub(super) fn backward(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        cap: Cap,
        out: &mut Vec<u8>,
    ) -> Option<Option<Counts>> {
        let Some((f, ns)) = self.local.scan(&mut self.edges, records, p, cap) else {
            return Some(None);
        };
        let stats = self.backward_induction(&f, ns, n as u32);
        let m = f.m as usize;
        let bits = (u32::BITS - (f.m - 1).leading_zeros()).max(1);
        if self.lens.len() > (u32::MAX >> bits).min(65535) as usize || (m < 96 && !cfg!(confirm)) {
            return None;
        }
        if self.edges.len() < m {
            self.edges.resize(m, 0);
        }
        let mark = self.local.wire(&self.bands, &mut self.edges[..m], &f, bits);
        #[cfg(confirm)]
        check(records, n, p, self, &f, bits, mark);
        if !tour::back(
            &mut self.edges[..m],
            &self.spelling,
            &self.inline16,
            &self.lens,
            n,
            mark,
            bits,
            &mut self.segments,
            out,
        ) {
            return None;
        }
        #[cfg(audit)]
        eprintln!(
            "reverse {n} {m} {ns} {} {} {} {}",
            self.bands.len(),
            self.local.words.len(),
            self.local.words.capacity(),
            self.segments.advances
        );
        Some(Some(stats))
    }
}
