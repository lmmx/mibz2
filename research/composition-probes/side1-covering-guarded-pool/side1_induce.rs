// Appended to scratch `src/open/endpoint.rs` ONLY (repository `src/` untouched).
// Implements `#![forbid(unsafe_code)]` FlatElim + Zero-Hash Side-1 Monotone-Stack
// Equality & Prefix-Covering Deduplication (both node-level and full band-level Guarded-32).

mod flat_arena;
use flat_arena::{flat_atom, Flat};

/// Reusable per-worker scratch for Side-1 covering (keeps allocations hot across blocks).
#[derive(Default)]
pub(super) struct Side1Scratch {
    flat_buf: Vec<u8>,
    side1_ids: Vec<u32>,
    items: Vec<(u32, usize, usize)>, // (node_id, flat_p, len)
    parent: Vec<u32>,
    stack: Vec<usize>,
    eq_class: Vec<u32>,
    item_off: Vec<u32>,
    node_eq: Vec<u32>,
    node_off: Vec<u32>,
    node_len: Vec<u32>,
    last_of_len: Vec<(u32, u32)>, // (pool_off, eq_id)
    last_a: Vec<u16>,
    last_code: Vec<u32>,
    // Band-level G32 scratch (zero-sort U-order traversal via per-node linked list)
    node_rank: Vec<u32>,
    rank_head: Vec<u32>,
    rank_tail: Vec<u32>,
    raw_bands: Vec<(u32, u32, u32, u8)>, // (end_k, dst, node_id, a)
    band_next: Vec<u32>,
    band_order: Vec<u32>,
    band_code: Vec<u32>,
    // Amendment 1 Mode 8 unique-pair scratch (O(unique_codes), zero raw_bands)
    eq_word: Vec<(u32, u32)>,
    uniq_pairs: Vec<(u32, u32, u8)>, // (code, eq, a)
}

impl Side1Scratch {
    #[allow(dead_code)]
    pub(super) fn capacity_bytes(&self) -> usize {
        self.flat_buf.capacity()
            + self.side1_ids.capacity() * 4
            + self.items.capacity() * std::mem::size_of::<(u32, usize, usize)>()
            + self.parent.capacity() * 4
            + self.stack.capacity() * std::mem::size_of::<usize>()
            + self.eq_class.capacity() * 4
            + self.item_off.capacity() * 4
            + self.node_eq.capacity() * 4
            + self.node_off.capacity() * 4
            + self.node_len.capacity() * 4
            + self.last_of_len.capacity() * 8
            + self.last_a.capacity() * 2
            + self.last_code.capacity() * 4
            + self.node_rank.capacity() * 4
            + self.rank_head.capacity() * 4
            + self.rank_tail.capacity() * 4
            + self.raw_bands.capacity() * std::mem::size_of::<(u32, u32, u32, u8)>()
            + self.band_next.capacity() * 4
            + self.band_order.capacity() * 4
            + self.band_code.capacity() * 4
            + self.eq_word.capacity() * 8
            + self.uniq_pairs.capacity() * std::mem::size_of::<(u32, u32, u8)>()
    }
}

struct FlatElim<'a, L: Links> {
    a: &'a mut [u32],
    tape: Flat<'a>,
    nodes: u32,
    _links: std::marker::PhantomData<L>,
}

impl<'a, L: Links> FlatElim<'a, L> {
    #[inline(always)]
    fn width(&self, id: u32) -> u32 {
        self.a[id as usize * L::STRIDE + L::STRIDE - 2]
    }
    #[inline(always)]
    fn set_width(&mut self, id: u32, w: u32) {
        self.a[id as usize * L::STRIDE + L::STRIDE - 2] = w;
    }
    #[inline(always)]
    fn word(&self, id: u32) -> u32 {
        self.a[id as usize * L::STRIDE + L::STRIDE - 1]
    }
    #[inline(always)]
    fn set_word(&mut self, id: u32, w: u32) {
        self.a[id as usize * L::STRIDE + L::STRIDE - 1] = w;
    }
    #[inline(always)]
    fn bottom(&self, id: u32) -> u32 {
        self.a[id as usize * L::STRIDE + L::BOTTOM]
    }
    #[inline(always)]
    fn set_bottom(&mut self, id: u32, x: u32) {
        self.a[id as usize * L::STRIDE + L::BOTTOM] = x;
    }

    fn assign_bottom_and_collect(&mut self, rows: u32, side1_ids: &mut Vec<u32>) {
        side1_ids.clear();
        let mut cur = L::next(self.a, 0, 1);
        let mut lo = 0u32;
        while cur != 0 {
            let nxt = L::next(self.a, cur, 1);
            let w = self.width(cur);
            self.set_bottom(cur, lo);
            lo += w;
            side1_ids.push(cur);
            cur = nxt;
        }
        assert_eq!(lo, rows);
    }

    fn assign_bottom(&mut self, rows: u32) {
        let mut first = L::next(self.a, 0, 1);
        let mut last = L::prev(self.a, 0, 1);
        let (mut lo, mut hi) = (0, rows);
        while first != last {
            let next = L::next(self.a, first, 1);
            let prev = L::prev(self.a, last, 1);
            let width = self.width(first);
            hi -= self.width(last);
            self.set_bottom(first, lo);
            self.set_bottom(last, hi);
            lo += width;
            if next == last {
                assert_eq!(lo, hi);
                return;
            }
            first = next;
            last = prev;
        }
        if first != 0 {
            self.set_bottom(first, lo);
            lo += self.width(first);
        }
        assert_eq!(lo, hi);
    }

    fn node(&mut self, width: u32, word: u32) -> u32 {
        let id = self.nodes;
        self.nodes += 1;
        self.set_width(id, width);
        self.set_word(id, word);
        id
    }

    #[inline(always)]
    fn append_to(&mut self, list: &mut (u32, u32), id: u32, side: usize) {
        let (head, tail) = list;
        if *tail == 0 {
            *head = id;
        } else {
            L::set_next(self.a, *tail, side, id);
        }
        L::set_prev(self.a, id, side, *tail);
        *tail = id;
    }

    fn close(&mut self, side: usize, first: (u32, u32), second: (u32, u32)) {
        let mut prev = 0;
        for (head, tail) in [first, second] {
            if tail == 0 {
                continue;
            }
            L::set_next(self.a, prev, side, head);
            L::set_prev(self.a, head, side, prev);
            prev = tail;
        }
        L::set_next(self.a, prev, side, 0);
        L::set_prev(self.a, 0, side, prev);
    }

    #[inline(always)]
    fn cut(&mut self, id: u32, side: usize) {
        let (p, n) = (L::prev(self.a, id, side), L::next(self.a, id, side));
        L::set_next(self.a, p, side, n);
        L::set_prev(self.a, n, side, p);
    }

    #[inline(always)]
    fn pop_tail(&mut self, id: u32, side: usize) {
        let prev = L::prev(self.a, id, side);
        L::set_next(self.a, prev, side, 0);
        L::set_prev(self.a, 0, side, prev);
    }

    #[inline(always)]
    fn insert(&mut self, at: u32, id: u32, side: usize) {
        let next = L::next(self.a, at, side);
        L::set_prev(self.a, id, side, at);
        L::set_next(self.a, id, side, next);
        L::set_next(self.a, at, side, id);
        L::set_prev(self.a, next, side, id);
    }

    fn power(&mut self, word: u32, q: u32) -> u32 {
        let (mut acc, mut base, mut e) = (0, word, q);
        loop {
            if e & 1 == 1 {
                acc = self.tape.put(acc, base);
            }
            e >>= 1;
            if e == 0 || self.tape.failed {
                break acc;
            }
            base = self.tape.put(base, base);
            if self.tape.failed {
                break 0;
            }
        }
    }

    fn eliminate<const SPIRALS: bool>(&mut self, remaining: &mut u32, steps: &mut usize) {
        let (mut left, mut taken) = (*remaining, *steps);
        while left != 0 && !self.tape.failed {
            let (x, y) = (L::prev(self.a, 0, 0), L::prev(self.a, 0, 1));
            let (aw, bw) = (self.width(x), self.width(y));
            if SPIRALS && x != y {
                if aw > bw && L::prev(self.a, y, 1) == x && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    assert!(q * bw < aw && q * bw <= left);
                    let head = self.power(self.word(x), q);
                    let word = self.tape.put(head, self.word(y));
                    self.set_word(y, word);
                    self.set_width(x, aw - q * bw);
                    left -= q * bw;
                    taken += q as usize;
                    continue;
                }
                if aw < bw && L::prev(self.a, x, 0) == y && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    assert!(q * aw < bw && q * aw <= left);
                    let tail = self.power(self.word(y), q);
                    let word = self.tape.put(self.word(x), tail);
                    self.set_word(x, word);
                    self.set_width(y, bw - q * aw);
                    left -= q * aw;
                    taken += q as usize;
                    continue;
                }
            }
            let w = aw.min(bw);
            assert!(w > 0 && w <= left);
            left -= w;
            taken += 1;
            if x == y {
                self.pop_tail(x, 0);
                self.pop_tail(x, 1);
                continue;
            }
            let word = self.tape.put(self.word(x), self.word(y));
            if aw <= bw {
                self.pop_tail(x, 0);
                self.insert(y, x, 0);
                self.set_word(x, word);
                if aw == bw {
                    self.cut(y, 0);
                    self.pop_tail(y, 1);
                } else {
                    self.set_width(y, bw - w);
                }
            } else {
                self.pop_tail(y, 1);
                self.insert(x, y, 1);
                self.set_word(y, word);
                self.set_width(x, aw - w);
            }
        }
        (*remaining, *steps) = (left, taken);
    }
}

/// Compare full band `(W_1 || a_1)` (length `h_1 + 1`) against the length-`(h_1 + 1)` prefix of `(W_2 || a_2)` (`h_2 >= h_1`).
#[inline(always)]
fn band_prefix_eq(buf: &[u8], p1: usize, h1: usize, a1: u8, p2: usize, h2: usize, a2: u8) -> bool {
    let tail_match = if h1 == h2 {
        a1 == a2
    } else {
        a1 == buf[p2 + h1]
    };
    tail_match && (h1 == 0 || buf[p1..p1 + h1] == buf[p2..p2 + h1])
}

impl Kernel {
    pub(super) fn arena_words_flat(&self, ns: usize, m: usize) -> usize {
        let stride = if self.wide(ns) {
            Wide::STRIDE
        } else {
            Narrow::STRIDE
        };
        (4 * ns + stride * Self::nodes_most(ns)).max(m)
    }

    /// Run Flat induction in mode:
    /// 1 = FlatOnly (no dedup, spelling = 512 KiB flat tape)
    /// 2 = Side1Eq (zero-hash Side-1 equality + O(1) last_a band dedup -> compact spelling + inline16)
    /// 3 = Side1Cover (frozen; zero-hash Side-1 prefix covering + O(1) last_a -> covered spelling + inline16)
    /// 4 = Side1CoverG32 (frozen; full band-level Side-1 covering -> covered pool + 4B/code desc)
    /// 5 = FlatG32 (Amendment 1: zero Side-1 pass, direct surviving-band guarded-32 pool)
    /// 6 = Side1EqG32 (Amendment 1: zero-copy Side-1 last_of_len equality + O(1) last_a direct guarded-32 pool)
    /// 7 = Side1CoverFix (Amendment 1: fixed stack-drop equality in node-level Side-1 covering -> inline16)
    /// 8 = Side1CoverFixG32 (Amendment 1: zero-copy Side-1 eq + unique-pair O(codes) prefix covering -> guarded-32 pool)
    pub(super) fn induced_mode(
        &mut self,
        mode: u8,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
    ) -> Option<([usize; 256], usize)> {
        let most = Self::nodes_most(ns);
        if self.wide(ns) {
            self.induced_mode_with::<Wide>(mode, ns, n, thin, stats, most)
        } else {
            self.induced_mode_with::<Narrow>(mode, ns, n, thin, stats, most)
        }
    }

    fn induced_mode_with<L: Links>(
        &mut self,
        mode: u8,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
    ) -> Option<([usize; 256], usize)> {
        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            side1,
            g32_desc,
            g32_long,
            ..
        } = self;
        let nodes_words = L::STRIDE * most;
        assert!(edges.len() >= 4 * ns + nodes_words);
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);

        let Side1Scratch {
            flat_buf: scratch_flat_buf,
            side1_ids,
            items,
            parent,
            stack,
            eq_class,
            item_off,
            node_eq,
            node_off,
            node_len,
            last_of_len,
            last_a,
            last_code,
            node_rank,
            rank_head,
            rank_tail,
            raw_bands,
            band_next,
            band_order,
            band_code,
            eq_word,
            uniq_pairs,
        } = side1;

        let flat_cap = super::side1_control::flat_cap();
        let run_elim = |arena: &mut [u32], tape_vec: &mut Vec<u8>, stats: &mut Counts| -> Option<(u32, usize)> {
            let mut e = FlatElim::<L> {
                a: arena,
                tape: Flat::create(tape_vec, flat_cap),
                nodes: 0,
                _links: std::marker::PhantomData,
            };
            e.node(0, 0);
            let mut widest = 0;
            for i in 0..ns {
                let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
                e.node(s.width, flat_atom(s.byte));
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
            let (mut remaining, mut steps) = (n, 0);
            let spirals = widest > CERTIFIED_WIDTH;
            stats.spirals = spirals;
            if spirals {
                e.eliminate::<true>(&mut remaining, &mut steps);
            } else {
                e.eliminate::<false>(&mut remaining, &mut steps);
            }
            stats.steps = steps;
            if e.tape.failed {
                return None;
            }
            Some((e.nodes, e.tape.stop))
        };

        // Mode 1: FlatOnly (exact baseline reproduction, writes directly into `spelling`)
        if mode == 1 {
            let (nodes_cnt, stop) = run_elim(arena, spelling, stats)?;
            let mut e = FlatElim::<L> {
                a: arena,
                tape: Flat {
                    v: &mut spelling[..],
                    stop,
                    cap: flat_cap,
                    failed: false,
                },
                nodes: nodes_cnt,
                _links: std::marker::PhantomData,
            };
            e.assign_bottom(stats.retained as u32);
            begin_inline(if n >= 65_536 { 1536 } else { 0 }, inline16, lens);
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
                    let code = e.tape.seal(node_word, a as u8, inline16, lens);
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
            return Some((cursors, stop));
        }

        // Mode 5 (Amendment 1): FlatG32 — zero Side-1 pass, direct surviving-band 32-byte guarded pool!
        if mode == 5 {
            let (nodes_cnt, stop) = run_elim(arena, scratch_flat_buf, stats)?;
            let mut e = FlatElim::<L> {
                a: arena,
                tape: Flat {
                    v: &mut scratch_flat_buf[..],
                    stop,
                    cap: flat_cap,
                    failed: false,
                },
                nodes: nodes_cnt,
                _links: std::marker::PhantomData,
            };
            e.assign_bottom(stats.retained as u32);
            let flat_buf = &e.tape.v;

            spelling.clear();
            spelling.extend(0u8..=255);
            g32_desc.clear();
            g32_desc.extend((0u32..256).map(|c| (c << 6) | 1));
            g32_long.clear();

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
                    let code = if node_word == 0 {
                        a as u32
                    } else {
                        let (p, len) = e.tape.get(node_word);
                        let off = spelling.len();
                        if off >= (1usize << 26) {
                            return None;
                        }
                        spelling.extend_from_slice(&flat_buf[p..p + len]);
                        spelling.push(a as u8);
                        let total_len = len + 1;
                        let c = g32_desc.len() as u32;
                        if total_len <= 32 {
                            g32_desc.push(((off as u32) << 6) | (total_len as u32));
                        } else {
                            let lidx = g32_long.len() as u32;
                            g32_long.push((off as u32, total_len as u32));
                            g32_desc.push(lidx << 6);
                        }
                        c
                    };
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
            let used_spelling = spelling.len();
            spelling.extend_from_slice(&[0u8; 32]);
            inline16.clear();
            lens.clear();
            return Some((cursors, used_spelling));
        }

        // Modes 2, 3, 4, 6, 7, 8: FlatElim writes into `scratch_flat_buf`, leaving `spelling` free for compact output!
        let (nodes_cnt, stop) = run_elim(arena, scratch_flat_buf, stats)?;
        let mut e = FlatElim::<L> {
            a: arena,
            tape: Flat {
                v: &mut scratch_flat_buf[..],
                stop,
                cap: flat_cap,
                failed: false,
            },
            nodes: nodes_cnt,
            _links: std::marker::PhantomData,
        };

        // Fused assign_bottom + Side-1 U-order collection (zero extra walk!)
        let num_nodes = e.nodes as usize;
        e.assign_bottom_and_collect(stats.retained as u32, side1_ids);
        let flat_buf = &e.tape.v;

        // Mode 6 (Amendment 1): Zero-Copy Side-1 Equality + O(1) last_a Direct Guarded-32 Pool!
        if mode == 6 {
            if node_eq.len() < num_nodes {
                node_eq.resize(num_nodes, 0);
            }
            last_of_len.clear();
            let mut uq = 0usize;
            for &id in side1_ids.iter() {
                let h = e.word(id);
                if h == 0 {
                    continue;
                }
                let (p, len) = e.tape.get(h);
                if len >= last_of_len.len() {
                    last_of_len.resize(len + 1, (u32::MAX, 0));
                }
                let (prev_p, prev_eq) = last_of_len[len];
                let eq_id = if prev_p != u32::MAX
                    && flat_buf[prev_p as usize..prev_p as usize + len] == flat_buf[p..p + len]
                {
                    prev_eq
                } else {
                    let eq_id = uq as u32;
                    uq += 1;
                    last_of_len[len] = (p as u32, eq_id);
                    eq_id
                };
                node_eq[id as usize] = eq_id;
            }

            spelling.clear();
            spelling.extend(0u8..=255);
            g32_desc.clear();
            g32_desc.extend((0u32..256).map(|c| (c << 6) | 1));
            g32_long.clear();

            last_a.clear();
            last_a.resize(uq, u16::MAX);
            last_code.resize(uq, 0);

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
                    let code = if node_word == 0 {
                        a as u32
                    } else {
                        let eq = node_eq[id as usize] as usize;
                        if last_a[eq] == a as u16 {
                            last_code[eq]
                        } else {
                            let (p, len) = e.tape.get(node_word);
                            let off = spelling.len();
                            if off >= (1usize << 26) {
                                return None;
                            }
                            spelling.extend_from_slice(&flat_buf[p..p + len]);
                            spelling.push(a as u8);
                            let total_len = len + 1;
                            let c = g32_desc.len() as u32;
                            if total_len <= 32 {
                                g32_desc.push(((off as u32) << 6) | (total_len as u32));
                            } else {
                                let lidx = g32_long.len() as u32;
                                g32_long.push((off as u32, total_len as u32));
                                g32_desc.push(lidx << 6);
                            }
                            last_a[eq] = a as u16;
                            last_code[eq] = c;
                            c
                        }
                    };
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
            let used_spelling = spelling.len();
            spelling.extend_from_slice(&[0u8; 32]);
            inline16.clear();
            lens.clear();
            return Some((cursors, used_spelling));
        }

        // Mode 8 (Amendment 1): Zero-Copy Side-1 Eq + O(unique_codes) Prefix Covering -> Guarded-32 Pool!
        if mode == 8 {
            if node_eq.len() < num_nodes {
                node_eq.resize(num_nodes, 0);
            }
            last_of_len.clear();
            eq_word.clear();
            let mut uq = 0usize;
            for &id in side1_ids.iter() {
                let h = e.word(id);
                if h == 0 {
                    continue;
                }
                let (p, len) = e.tape.get(h);
                if len >= last_of_len.len() {
                    last_of_len.resize(len + 1, (u32::MAX, 0));
                }
                let (prev_p, prev_eq) = last_of_len[len];
                let eq_id = if prev_p != u32::MAX
                    && flat_buf[prev_p as usize..prev_p as usize + len] == flat_buf[p..p + len]
                {
                    prev_eq
                } else {
                    let eq_id = uq as u32;
                    uq += 1;
                    last_of_len[len] = (p as u32, eq_id);
                    eq_word.push((p as u32, len as u32));
                    eq_id
                };
                node_eq[id as usize] = eq_id;
            }

            // Collect ONLY unique multi-byte `(eq, a)` pairs directly while emitting `bands` (ZERO `raw_bands`!)
            last_a.clear();
            last_a.resize(uq, u16::MAX);
            last_code.resize(uq, 0);
            rank_head.clear();
            rank_head.resize(uq, u32::MAX);
            rank_tail.clear();
            rank_tail.resize(uq, u32::MAX);
            uniq_pairs.clear();
            band_next.clear();

            let mut next_code = 256u32;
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
                    let code = if node_word == 0 {
                        a as u32
                    } else {
                        let eq = node_eq[id as usize] as usize;
                        if last_a[eq] == a as u16 {
                            last_code[eq]
                        } else {
                            let c = next_code;
                            next_code += 1;
                            let pidx = uniq_pairs.len() as u32;
                            uniq_pairs.push((c, eq as u32, a as u8));
                            band_next.push(u32::MAX);
                            let tail = rank_tail[eq];
                            if tail == u32::MAX {
                                rank_head[eq] = pidx;
                            } else {
                                band_next[tail as usize] = pidx;
                            }
                            rank_tail[eq] = pidx;
                            last_a[eq] = a as u16;
                            last_code[eq] = c;
                            c
                        }
                    };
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

            // Walk ONLY the ~800 unique `(eq, a)` pairs in ascending `(eq, a)` U-order (zero sorting!)
            let nu = uniq_pairs.len();
            band_order.clear();
            band_order.reserve(nu);
            for eq in 0..uq {
                let mut pidx = rank_head[eq];
                while pidx != u32::MAX {
                    band_order.push(pidx);
                    pidx = band_next[pidx as usize];
                }
            }
            assert_eq!(band_order.len(), nu);

            parent.clear();
            parent.resize(nu, u32::MAX);
            stack.clear();
            items.clear();
            items.reserve(nu);
            for &pidx in band_order.iter() {
                let (_, eq, _) = uniq_pairs[pidx as usize];
                let (p, h) = eq_word[eq as usize];
                items.push((pidx, p as usize, h as usize));
            }

            // Monotone-stack prefix covering over ONLY `nu` unique pairs (`~25x` smaller than `nb`!)
            for i in 0..nu {
                let (pi_idx, pi, hi) = items[i];
                let ai = uniq_pairs[pi_idx as usize].2;
                while let Some(&u) = stack.last() {
                    let (pu_idx, pu, hu) = items[u];
                    if hu >= hi {
                        break;
                    }
                    let au = uniq_pairs[pu_idx as usize].2;
                    stack.pop();
                    if band_prefix_eq(flat_buf, pu, hu, au, pi, hi, ai) {
                        parent[u] = i as u32;
                    }
                }
                if let Some(&u) = stack.last() {
                    let (pu_idx, pu, hu) = items[u];
                    if hu == hi {
                        let au = uniq_pairs[pu_idx as usize].2;
                        if band_prefix_eq(flat_buf, pu, hu, au, pi, hi, ai) {
                            parent[i] = u as u32;
                            continue;
                        } else {
                            stack.pop();
                        }
                    }
                }
                if let Some(&w) = stack.last() {
                    let (pw_idx, pw, hw) = items[w];
                    let aw = uniq_pairs[pw_idx as usize].2;
                    debug_assert!(hw > hi);
                    if band_prefix_eq(flat_buf, pi, hi, ai, pw, hw, aw) {
                        parent[i] = w as u32;
                        continue;
                    }
                }
                stack.push(i);
            }

            spelling.clear();
            spelling.extend(0u8..=255);
            item_off.clear();
            item_off.resize(nu, u32::MAX);
            for i in 0..nu {
                if parent[i] == u32::MAX {
                    let (pi_idx, pi, hi) = items[i];
                    let ai = uniq_pairs[pi_idx as usize].2;
                    let off = spelling.len();
                    if off >= (1usize << 26) {
                        return None;
                    }
                    item_off[i] = off as u32;
                    spelling.extend_from_slice(&flat_buf[pi..pi + hi]);
                    spelling.push(ai);
                }
            }
            let used_spelling = spelling.len();
            spelling.extend_from_slice(&[0u8; 32]);

            g32_desc.clear();
            g32_desc.resize(next_code as usize, 0);
            for c in 0u32..256 {
                g32_desc[c as usize] = (c << 6) | 1;
            }
            g32_long.clear();
            for i in 0..nu {
                let mut r = i;
                while parent[r] != u32::MAX {
                    r = parent[r] as usize;
                }
                let off = item_off[r];
                let mut cur = i;
                while parent[cur] != u32::MAX {
                    let nxt = parent[cur] as usize;
                    parent[cur] = r as u32;
                    item_off[cur] = off;
                    cur = nxt;
                }
                let (pi_idx, _, hi) = items[i];
                let code = uniq_pairs[pi_idx as usize].0 as usize;
                let total_len = hi + 1;
                if total_len <= 32 {
                    g32_desc[code] = (off << 6) | (total_len as u32);
                } else {
                    let lidx = g32_long.len() as u32;
                    g32_long.push((off, total_len as u32));
                    g32_desc[code] = lidx << 6;
                }
            }
            inline16.clear();
            lens.clear();
            return Some((cursors, used_spelling));
        }

        // Mode 2, 3 (frozen), & 7 (Amendment 1 CoverFix): Node-level Side-1 Eq or Cover -> compact spelling + O(1) last_a dedup inline16
        if mode == 2 || mode == 3 || mode == 7 {
            if node_eq.len() < num_nodes {
                node_eq.resize(num_nodes, 0);
                node_off.resize(num_nodes, 0);
                node_len.resize(num_nodes, 0);
            }
            spelling.clear();
            let unique_eq: usize;

            if mode == 2 {
                // Mode 2: Zero-hash Side-1 exact equality (`last_of_len[len]`)
                last_of_len.clear();
                let mut uq = 0usize;
                for &id in side1_ids.iter() {
                    let h = e.word(id);
                    if h == 0 {
                        continue;
                    }
                    let (p, len) = e.tape.get(h);
                    if len >= last_of_len.len() {
                        last_of_len.resize(len + 1, (u32::MAX, 0));
                    }
                    let (prev_off, prev_eq) = last_of_len[len];
                    let (off, eq_id) = if prev_off != u32::MAX
                        && spelling[prev_off as usize..prev_off as usize + len]
                            == flat_buf[p..p + len]
                    {
                        (prev_off, prev_eq)
                    } else {
                        let off = spelling.len() as u32;
                        spelling.extend_from_slice(&flat_buf[p..p + len]);
                        let eq_id = uq as u32;
                        uq += 1;
                        last_of_len[len] = (off, eq_id);
                        (off, eq_id)
                    };
                    node_eq[id as usize] = eq_id;
                    node_off[id as usize] = off;
                    node_len[id as usize] = len as u32;
                }
                unique_eq = uq;
            } else {
                // Mode 3 (frozen) & Mode 7 (Amendment 1 CoverFix: last_of_len prevents duplicate eq_class on covered items)
                items.clear();
                for &id in side1_ids.iter() {
                    let h = e.word(id);
                    if h != 0 {
                        let (p, len) = e.tape.get(h);
                        items.push((id, p, len));
                    }
                }
                let v = items.len();
                parent.clear();
                parent.resize(v, u32::MAX);
                eq_class.clear();
                eq_class.resize(v, 0);
                stack.clear();
                if mode == 7 {
                    last_of_len.clear();
                }
                let mut uq = 0usize;

                for i in 0..v {
                    let (_, pi, li) = items[i];
                    let wi = &flat_buf[pi..pi + li];
                    if mode == 7 {
                        if li >= last_of_len.len() {
                            last_of_len.resize(li + 1, (u32::MAX, 0));
                        }
                        let (prev_idx, prev_eq) = last_of_len[li];
                        if prev_idx != u32::MAX {
                            let (_, pp, _) = items[prev_idx as usize];
                            if flat_buf[pp..pp + li] == *wi {
                                parent[i] = prev_idx;
                                eq_class[i] = prev_eq;
                                continue;
                            }
                        }
                    }
                    while let Some(&u) = stack.last() {
                        let (_, pu, lu) = items[u];
                        if lu >= li {
                            break;
                        }
                        stack.pop();
                        if wi[..lu] == flat_buf[pu..pu + lu] {
                            parent[u] = i as u32;
                        }
                    }
                    if let Some(&u) = stack.last() {
                        let (_, pu, lu) = items[u];
                        if lu == li {
                            if flat_buf[pu..pu + lu] == *wi {
                                parent[i] = u as u32;
                                eq_class[i] = eq_class[u];
                                continue;
                            } else {
                                stack.pop();
                            }
                        }
                    }
                    eq_class[i] = uq as u32;
                    uq += 1;
                    if mode == 7 {
                        last_of_len[li] = (i as u32, eq_class[i]);
                    }
                    if let Some(&w) = stack.last() {
                        let (_, pw, lw) = items[w];
                        debug_assert!(lw > li);
                        if flat_buf[pw..pw + li] == *wi {
                            parent[i] = w as u32;
                            continue;
                        }
                    }
                    stack.push(i);
                }
                unique_eq = uq;
                item_off.clear();
                item_off.resize(v, u32::MAX);
                for i in 0..v {
                    if parent[i] == u32::MAX {
                        let (_, pi, li) = items[i];
                        item_off[i] = spelling.len() as u32;
                        spelling.extend_from_slice(&flat_buf[pi..pi + li]);
                    }
                }
                for i in 0..v {
                    let mut r = i;
                    while parent[r] != u32::MAX {
                        r = parent[r] as usize;
                    }
                    let off = item_off[r];
                    let mut cur = i;
                    while parent[cur] != u32::MAX {
                        let nxt = parent[cur] as usize;
                        parent[cur] = r as u32;
                        item_off[cur] = off;
                        cur = nxt;
                    }
                    let (nid, _, li) = items[i];
                    node_eq[nid as usize] = eq_class[i];
                    node_off[nid as usize] = off;
                    node_len[nid as usize] = li as u32;
                }
            }
            let used_spelling = spelling.len();
            spelling.extend_from_slice(&[0u8; 32]);

            // O(1) per-a-bucket band deduplication (zero hashing!)
            last_a.clear();
            last_a.resize(unique_eq, u16::MAX);
            last_code.resize(unique_eq, 0);
            begin_inline(if n >= 65_536 { 1536 } else { 0 }, inline16, lens);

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
                    let code = if node_word == 0 {
                        a as u32
                    } else {
                        let eq = node_eq[id as usize] as usize;
                        if last_a[eq] == a as u16 {
                            last_code[eq]
                        } else {
                            let off = node_off[id as usize] as usize;
                            let len = node_len[id as usize] as usize;
                            let c = lens.len() as u32;
                            if len < INLINE {
                                let mut arr: [u8; INLINE] =
                                    spelling[off..off + INLINE].try_into().unwrap();
                                arr[len] = a as u8;
                                inline16.push(arr);
                                lens.push((len + 1) as u8);
                            } else {
                                let mut arr = super::long_slot(off as u32, (off + len) as u32);
                                arr[8] = a as u8;
                                inline16.push(arr);
                                lens.push(LONG);
                            }
                            last_a[eq] = a as u16;
                            last_code[eq] = c;
                            c
                        }
                    };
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
            return Some((cursors, used_spelling));
        }

        // Mode 4: Full Band-Level Side-1 Covering + 32-Byte Guarded Pool (`g32_desc`, zero `inline16`!)
        let s_cnt = side1_ids.len();
        if node_rank.len() < num_nodes {
            node_rank.resize(num_nodes, 0);
        }
        for (rk, &id) in side1_ids.iter().enumerate() {
            node_rank[id as usize] = rk as u32;
        }
        rank_head.clear();
        rank_head.resize(s_cnt, u32::MAX);
        rank_tail.clear();
        rank_tail.resize(s_cnt, u32::MAX);
        raw_bands.clear();
        band_next.clear();

        // Collect all bands on Side 0 and link each node's a-slices in ascending a (= U-order!)
        let mut cursors = [0; 256];
        let mut id = L::next(e.a, 0, 0);
        let mut in_node = 0;
        let mut k = 0;
        for a in 0..256 {
            cursors[a] = raw_bands.len();
            let end = k + thin[a];
            while k < end {
                let node_width = e.width(id);
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = e.bottom(id) + in_node;
                let bidx = raw_bands.len() as u32;
                raw_bands.push((k + width, dst, id, a as u8));
                band_next.push(u32::MAX);
                let rk = node_rank[id as usize] as usize;
                let tail = rank_tail[rk];
                if tail == u32::MAX {
                    rank_head[rk] = bidx;
                } else {
                    band_next[tail as usize] = bidx;
                }
                rank_tail[rk] = bidx;
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = L::next(e.a, id, 0);
                    in_node = 0;
                }
            }
        }
        assert_eq!(id, 0);

        // Build exact U-order sequence of ALL bands (`band_order`) with ZERO sorting!
        let nb = raw_bands.len();
        band_order.clear();
        band_order.reserve(nb);
        for rk in 0..s_cnt {
            let mut bidx = rank_head[rk];
            while bidx != u32::MAX {
                band_order.push(bidx);
                bidx = band_next[bidx as usize];
            }
        }
        assert_eq!(band_order.len(), nb);

        // Single-pass monotone-stack equality + prefix covering over ALL bands `(W_node || a)`!
        parent.clear();
        parent.resize(nb, u32::MAX);
        eq_class.clear();
        eq_class.resize(nb, 0);
        stack.clear();
        // Pre-unpack (flat_p, h, a) in `items`? Pack into `items` as (bidx, flat_p, h) and read `a` from raw_bands.
        items.clear();
        items.reserve(nb);
        for &bidx in band_order.iter() {
            let (_, _, nid, _) = raw_bands[bidx as usize];
            let hw = e.word(nid);
            let (p, h) = if hw == 0 { (0, 0) } else { e.tape.get(hw) };
            items.push((bidx, p, h));
        }

        let mut uq = 0usize;
        for i in 0..nb {
            let (bi, pi, hi) = items[i];
            let ai = raw_bands[bi as usize].3;
            while let Some(&u) = stack.last() {
                let (bu, pu, hu) = items[u];
                if hu >= hi {
                    break;
                }
                let au = raw_bands[bu as usize].3;
                stack.pop();
                if band_prefix_eq(flat_buf, pu, hu, au, pi, hi, ai) {
                    parent[u] = i as u32;
                }
            }
            if let Some(&u) = stack.last() {
                let (bu, pu, hu) = items[u];
                if hu == hi {
                    let au = raw_bands[bu as usize].3;
                    if band_prefix_eq(flat_buf, pu, hu, au, pi, hi, ai) {
                        parent[i] = u as u32;
                        eq_class[i] = eq_class[u];
                        continue;
                    } else {
                        stack.pop();
                    }
                }
            }
            eq_class[i] = uq as u32;
            uq += 1;
            if let Some(&w) = stack.last() {
                let (bw, pw, hw) = items[w];
                let aw = raw_bands[bw as usize].3;
                debug_assert!(hw > hi);
                if band_prefix_eq(flat_buf, pi, hi, ai, pw, hw, aw) {
                    parent[i] = w as u32;
                    continue;
                }
            }
            stack.push(i);
        }

        // Materialize ONLY uncovered maximal bands `(W_node || a)` into `spelling` (the guarded-32 pool!)
        spelling.clear();
        item_off.clear();
        item_off.resize(nb, u32::MAX);
        for i in 0..nb {
            if parent[i] == u32::MAX {
                let (bi, pi, hi) = items[i];
                let ai = raw_bands[bi as usize].3;
                item_off[i] = spelling.len() as u32;
                if hi > 0 {
                    spelling.extend_from_slice(&flat_buf[pi..pi + hi]);
                }
                spelling.push(ai);
            }
        }
        let used_spelling = spelling.len();
        spelling.extend_from_slice(&[0u8; 32]);

        // Resolve each unique eq_class -> g32_desc[code] = (pool_off << 6) | len (for len 1..=32) or (long_idx << 6) | 0
        g32_desc.clear();
        g32_desc.resize(uq, u32::MAX);
        g32_long.clear();
        band_code.resize(nb, 0);
        for i in 0..nb {
            let mut r = i;
            while parent[r] != u32::MAX {
                r = parent[r] as usize;
            }
            let off = item_off[r];
            let mut cur = i;
            while parent[cur] != u32::MAX {
                let nxt = parent[cur] as usize;
                parent[cur] = r as u32;
                item_off[cur] = off;
                cur = nxt;
            }
            let (bi, _, hi) = items[i];
            let eq = eq_class[i] as usize;
            band_code[bi as usize] = eq as u32;
            if g32_desc[eq] == u32::MAX {
                let total_len = hi + 1;
                if total_len <= 32 {
                    assert!((off as usize) < (1usize << 26));
                    g32_desc[eq] = (off << 6) | (total_len as u32);
                } else {
                    let lidx = g32_long.len() as u32;
                    g32_long.push((off, total_len as u32));
                    g32_desc[eq] = lidx << 6;
                }
            }
        }

        // Emit `bands` in Side-0 order with their compact `g32_desc` code!
        bands.reserve(nb);
        for (bi, &(end_k, dst, _, _)) in raw_bands.iter().enumerate() {
            bands.push(Band::new(end_k, dst, band_code[bi]));
        }
        // Keep `lens` empty/minimal (`lens.len()` not used in G32 mode, caller checks `g32_desc.len()`)
        inline16.clear();
        lens.clear();
        Some((cursors, used_spelling))
    }
}
