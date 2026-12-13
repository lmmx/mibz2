// Appended to `src/open/endpoint.rs` inside the scratch build directory ONLY.
// Provides `Kernel::induced_short_dict<const SHORT_MODE: u8>`:
//   SHORT_MODE == 1 (`SD0`): keep LONG lazy DAG + LONG `Dictionary::contents` (43.5 KiB L2-hot
//                            spelling, 39.2% LONG dedup), bypass `pairs` + `spelling_hash` +
//                            `contents` completely on short (2..16 B) bands, and skip `pairs`
//                            (1.1% hit rate) on LONG bands.
//   SHORT_MODE == 2 (`SD1`): keep LONG lazy DAG + LONG `Dictionary::contents`, keep cheap
//                            1-multiply direct-mapped `pairs` cache on short (2..16 B) bands
//                            (19.8% hit rate), bypass `spelling_hash` + `contents` on short bands.

impl Dictionary<'_> {
    #[inline(always)]
    fn code_short_bypass<L: Links, const SHORT_MODE: u8>(
        &mut self,
        e: &mut Elim<L>,
        handle: u32,
        byte: u8,
    ) -> u32 {
        if handle == 0 {
            return u32::from(byte);
        }
        let id = handle & ID_MASK;
        let height = (handle >> ID_BITS) as usize;
        if height < INLINE {
            if SHORT_MODE == 2 && !self.pairs.is_empty() {
                let key = (id << 8) | u32::from(byte);
                let slot = 2 * (key.wrapping_mul(0x9e37_79b9) >> 22) as usize;
                if self.pairs[slot] == key {
                    return self.pairs[slot + 1];
                }
                let mut bytes = e.short_payload(id).to_le_bytes();
                bytes[height] = byte;
                let code = self.insert(bytes, (height + 1) as u8);
                self.pairs[slot] = key;
                self.pairs[slot + 1] = code;
                return code;
            }
            let mut bytes = e.short_payload(id).to_le_bytes();
            bytes[height] = byte;
            return self.insert(bytes, (height + 1) as u8);
        }

        // LONG (>= 17 B): preserve exact stock lazy DAG expansion + `contents` deduplication
        // (skipping `pairs`, whose LONG hit rate is only 1.1%).
        let start = self.spelling.len();
        let memoized = e.a[e.rule(id) + 3] != u32::MAX;
        e.append(id, self.stack, self.spelling);
        self.spelling.push(byte);
        let entry = super::long_slot(start as u32, self.spelling.len() as u32);
        if self.contents.is_empty() {
            return self.insert(entry, LONG);
        }
        let bytes = &self.spelling[start..];
        let index = spelling_hash(&entry, LONG, bytes) as usize & (self.contents.len() - 1);
        let old = self.contents[index] as usize;
        let same = old != 0
            && self.lens[old] == LONG
            && super::long_word(&self.inline16[old], self.spelling) == bytes;
        if same {
            if memoized {
                self.spelling.truncate(start);
            } else {
                self.spelling.pop();
            }
            old as u32
        } else {
            let code = self.insert(entry, LONG);
            self.contents[index] = code;
            code
        }
    }
}

impl Kernel {
    pub(super) fn induced_short_dict<const SHORT_MODE: u8>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
    ) -> [usize; 256] {
        let most = Self::nodes_most(ns);
        if self.wide(ns) {
            self.induced_short_dict_with::<Wide, SHORT_MODE>(ns, n, thin, stats, most)
        } else {
            self.induced_short_dict_with::<Narrow, SHORT_MODE>(ns, n, thin, stats, most)
        }
    }

    fn induced_short_dict_with<L: Links, const SHORT_MODE: u8>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
    ) -> [usize; 256] {
        let Kernel {
            endpoint,
            bands,
            spelling,
            edges,
            inline16,
            lens,
            ..
        } = self;
        let nodes_words = L::STRIDE * most;
        assert!(edges.len() >= 4 * ns + nodes_words);
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let mut e = Elim::<L> {
            a: arena,
            base: 0,
            top: 0,
            nodes: 0,
            _links: std::marker::PhantomData,
        };
        e.node(0, 0);
        let mut widest = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width, literal(s.byte));
            widest = widest.max(s.width);
        }
        let (mut terminals, mut order) = ([(0, 0); 2], [(0, 0); 2]);
        let mut x = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            if x < s.from {
                widest = widest.max(s.from - x);
                let id = e.node(s.from - x, 0);
                e.append_to(&mut order[0], id, 0);
                e.append_to(&mut terminals[1], id, 1);
            }
            e.append_to(&mut order[0], i as u32 + 1, 0);
            x = s.from + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x, 0);
            e.append_to(&mut order[0], id, 0);
            e.append_to(&mut terminals[1], id, 1);
        }
        x = 0;
        for &i in image_order.iter() {
            let idx = i as usize;
            let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
            if x < s.to {
                widest = widest.max(s.to - x);
                let id = e.node(s.to - x, 0);
                e.append_to(&mut order[1], id, 1);
                e.append_to(&mut terminals[0], id, 0);
            }
            e.append_to(&mut order[1], i + 1, 1);
            x = s.to + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x, 0);
            e.append_to(&mut order[1], id, 1);
            e.append_to(&mut terminals[0], id, 0);
        }
        stats.open_nodes = e.nodes as usize - 1;
        for side in 0..2 {
            e.close(side, terminals[side], order[side]);
        }
        e.base = L::STRIDE * e.nodes as usize;
        e.top = e.base;
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        while !if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps)
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps)
        } {
            let (base, top, nodes) = (e.base, e.top, e.nodes);
            grow(edges, 4 * ns + top + RULE);
            e = Elim {
                a: &mut edges[4 * ns..],
                base,
                top,
                nodes,
                _links: std::marker::PhantomData,
            };
        }
        stats.steps = steps;
        stats.rules = (e.top - e.base) / RULE;

        e.assign_bottom(stats.retained as u32);
        const PAIR_WORDS: usize = 2 * 1024;
        const CONT_WORDS: usize = 4096;
        let need_words = if SHORT_MODE == 1 {
            CONT_WORDS
        } else {
            PAIR_WORDS + CONT_WORDS
        };
        let (base, top, nodes) = (e.base, e.top, e.nodes);
        let (header, arena) = edges.split_at_mut(4 * ns);
        let (live, tail) = arena.split_at_mut(top);
        let cache = if header.len() >= need_words {
            header
        } else {
            tail
        };
        let (pairs, contents) = if cache.len() >= need_words {
            cache[..need_words].fill(0);
            if SHORT_MODE == 1 {
                (&mut [][..], &mut cache[..CONT_WORDS])
            } else {
                cache[..need_words].split_at_mut(PAIR_WORDS)
            }
        } else {
            (&mut [][..], &mut [][..])
        };
        let mut e = Elim::<L> {
            a: live,
            base,
            top,
            nodes,
            _links: std::marker::PhantomData,
        };
        begin_inline(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
        let mut dictionary = Dictionary {
            pairs,
            contents,
            inline16,
            lens,
            spelling,
            stack: &mut endpoint.stack,
        };
        let mut cursors = [0; 256];
        let mut id = L::next(e.a, 0, 0);
        let mut in_node = 0;
        let mut k = 0;
        for a in 0..256 {
            cursors[a] = bands.len();
            let end = k + thin[a];
            while k < end {
                let node_width = e.width(id);
                let node_word = e.word(id);
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = e.bottom(id) + in_node;
                if node_word != 0 {
                    let grade = node_word >> ID_BITS;
                    let height = if grade == SATURATED {
                        e.len(node_word & ID_MASK)
                    } else {
                        grade
                    } as usize;
                    stats.words += 1;
                    stats.copies += width as usize;
                    stats.traced += height;
                    stats.thick_area += width as usize * height;
                    stats.unit_work += usize::from(width == 1) * height;
                    stats.longest = stats.longest.max(height);
                }
                let code = dictionary.code_short_bypass::<L, SHORT_MODE>(&mut e, node_word, a as u8);
                bands.push(Band::new(k + width, dst, code));
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = L::next(e.a, id, 0);
                    in_node = 0;
                }
            }
        }
        assert_eq!(id, 0);
        cursors
    }
}
