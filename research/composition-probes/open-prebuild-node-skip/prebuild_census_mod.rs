/// Stage 0 exact structural census module (staged copies only, never production).
pub mod prebuild_census {
    use super::Strip;
    use std::sync::Mutex;

    #[derive(Clone, Debug, Default)]
    pub struct BlockCensus {
        pub n: u32,
        pub m: u32,
        pub ns: u32,
        pub stock_agaps: u32,
        pub stock_bgaps: u32,
        pub stock_nodes: u32,
        pub stock_steps: u32,
        pub stock_bands: u32,
        pub stock_lit_bands: u32,
        pub stock_lit_rows: u32,

        pub mass_e0: u32,
        pub mass_dmi: u32,
        pub mass_imd: u32,
        pub mass_dci: u32,
        pub cnt_e0: u32,
        pub cnt_dmi: u32,
        pub cnt_imd: u32,
        pub cnt_dmi_merged: u32,
        pub cnt_imd_merged: u32,

        pub r1_nodes: u32,
        pub r1_steps: u32,
        pub r1_exact_ok: bool,

        pub dom_pure: u32,
        pub img_pure: u32,
        pub iso_1step: u32,
        pub iso_mass: u32,
        pub img_pure_mass: u32,
        pub dom_pure_mass: u32,

        pub r2b_nodes: u32,
        pub r2b_steps: u32,
        pub r2b_exact_ok: bool,

        pub r2c_nodes: u32,
        pub r2c_steps: u32,
        pub r2c_exact_ok: bool,

        pub e0_to_e0_links: u32,
        pub e0_to_non_e0_links: u32,
        pub non_e0_to_e0_links: u32,
        pub non_e0_to_non_e0_links: u32,
    }

    static LOG: Mutex<Vec<BlockCensus>> = Mutex::new(Vec::new());

    pub fn reset() {
        LOG.lock().unwrap().clear();
    }

    pub fn take() -> Vec<BlockCensus> {
        std::mem::take(&mut *LOG.lock().unwrap())
    }

    pub fn push(row: BlockCensus) {
        LOG.lock().unwrap().push(row);
    }

    /// Simple reference doubly-linked Rauzy-Veech simulator for exact verification
    /// and exact step/node counting on pruned instances.
    /// Nodes carry `(width, word_bytes, dst_start_opt, src_start_opt)` where:
    /// - Terminals in B (exits into R) carry `dst_start` (retained rank in 0..m)
    /// - Terminals in A (entries from B-gaps) carry `src_start` (F-retained rank in 0..m)
    #[derive(Clone)]
    struct SimNode {
        prev: [usize; 2],
        next: [usize; 2],
        width: u32,
        word: Vec<u8>,
        /// For nodes placed in terminals[1] (exits): exact destination start in 0..m.
        /// Note: when a node is split from the right, the clipped right piece starts at `dst + rem_left`.
        dst: u32,
        /// For nodes placed in terminals[0] (entries): exact source start in 0..m.
        src: u32,
    }

    struct SimElim {
        nodes: Vec<SimNode>,
    }

    impl SimElim {
        fn new() -> Self {
            Self {
                nodes: vec![SimNode {
                    prev: [0, 0],
                    next: [0, 0],
                    width: 0,
                    word: Vec::new(),
                    dst: 0,
                    src: 0,
                }],
            }
        }

        fn add_node(&mut self, width: u32, word: Vec<u8>, dst: u32, src: u32) -> usize {
            let id = self.nodes.len();
            self.nodes.push(SimNode {
                prev: [0, 0],
                next: [0, 0],
                width,
                word,
                dst,
                src,
            });
            id
        }

        fn append_to(&mut self, list: &mut (usize, usize), id: usize, side: usize) {
            if list.1 == 0 {
                list.0 = id;
            } else {
                self.nodes[list.1].next[side] = id;
            }
            self.nodes[id].prev[side] = list.1;
            list.1 = id;
        }

        fn close(&mut self, side: usize, first: (usize, usize), second: (usize, usize)) {
            let mut prev = 0;
            for (head, tail) in [first, second] {
                if tail == 0 {
                    continue;
                }
                self.nodes[prev].next[side] = head;
                self.nodes[head].prev[side] = prev;
                prev = tail;
            }
            self.nodes[prev].next[side] = 0;
            self.nodes[0].prev[side] = prev;
        }

        fn cut(&mut self, id: usize, side: usize) {
            let p = self.nodes[id].prev[side];
            let n = self.nodes[id].next[side];
            self.nodes[p].next[side] = n;
            self.nodes[n].prev[side] = p;
        }

        fn pop_tail(&mut self, id: usize, side: usize) {
            let p = self.nodes[id].prev[side];
            self.nodes[p].next[side] = 0;
            self.nodes[0].prev[side] = p;
        }

        fn insert_after(&mut self, at: usize, id: usize, side: usize) {
            let n = self.nodes[at].next[side];
            self.nodes[id].prev[side] = at;
            self.nodes[id].next[side] = n;
            self.nodes[at].next[side] = id;
            self.nodes[n].prev[side] = id;
        }

        /// Exact Rauzy-Veech elimination with explicit `(src, dst)` coordinate tracking.
        /// Invariant:
        /// - Every node in list 0 (A) has its right-clipped sub-piece's `src` preserved on the left;
        ///   specifically, when node `x` moves behind `y`, `x` takes the RIGHTMOST `w` rows of `y`,
        ///   whose `dst` (if `y` is in B) starts at `y.dst + (bw - w)` and whose `src` (if `x` is in A)
        ///   starts at `x.src + (aw - w)`.
        fn eliminate(&mut self, mut left: u32) -> u32 {
            let mut steps = 0u32;
            while left != 0 {
                let x = self.nodes[0].prev[0];
                let y = self.nodes[0].prev[1];
                let aw = self.nodes[x].width;
                let bw = self.nodes[y].width;
                let w = aw.min(bw);
                assert!(w > 0 && w <= left);
                left -= w;
                steps += 1;
                if x == y {
                    self.pop_tail(x, 0);
                    self.pop_tail(x, 1);
                    continue;
                }
                let mut combined = self.nodes[x].word.clone();
                combined.extend_from_slice(&self.nodes[y].word);
                if aw <= bw {
                    // x is completely consumed from A; it takes the rightmost w rows of y
                    let y_right_dst = self.nodes[y].dst + (bw - w);
                    self.pop_tail(x, 0);
                    self.insert_after(y, x, 0);
                    self.nodes[x].word = combined;
                    // x now stands in A right after y; in B, x keeps its own position (src unchanged if it was entry, dst becomes y_right_dst? Wait:)
                    // Wait: in Rauzy-Veech:
                    // - Order 0 (A) has terminals[0] (entries) at the front. When x moves into A after y, x stays in B at its old B-position!
                    //   Its B-position (dst) is unchanged, wait: NO!
                    //   When aw <= bw: x (from A's right end) is matched with y's right suffix (from B's right end).
                    //   The resulting piece starts at y's A-location (right after y in A, so src = y.src + (bw - w))
                    //   and ends at x's B-location (x stays in B at its original position, so dst = x.dst)!
                    let y_right_src = self.nodes[y].src + (bw - w);
                    self.nodes[x].src = y_right_src;
                    let _ = y_right_dst;
                    if aw == bw {
                        self.cut(y, 0);
                        self.pop_tail(y, 1);
                    } else {
                        self.nodes[y].width = bw - w;
                    }
                } else {
                    // bw < aw: y is completely consumed from B; it takes the rightmost w rows of x
                    // Resulting piece starts at y's A-location (y stays in A, src unchanged)
                    // and ends at x's B-location (right after x in B, dst = x.dst + (aw - w))!
                    let x_right_dst = self.nodes[x].dst + (aw - w);
                    self.pop_tail(y, 1);
                    self.insert_after(x, y, 1);
                    self.nodes[y].word = combined;
                    self.nodes[y].dst = x_right_dst;
                    self.nodes[x].width = aw - w;
                }
            }
            steps
        }

        /// Collect surviving bands `(src, width, dst, word)` from list 0 (A).
        fn collect_survivors(&self) -> Vec<(u32, u32, u32, Vec<u8>)> {
            let mut out = Vec::new();
            let mut id = self.nodes[0].next[0];
            while id != 0 {
                let n = &self.nodes[id];
                out.push((n.src, n.width, n.dst, n.word.clone()));
                id = n.next[0];
            }
            out
        }
    }

    /// Compare a set of `(src, width, dst, word)` segments covering `[0, m)` against
    /// the stock `(dst, word_bytes)` produced by `induced_out_scratch_flat_with`.
    fn verify_exact(
        m: u32,
        segs: &mut Vec<(u32, u32, u32, Vec<u8>)>,
        stock_bands: &[super::Band],
        stock_inline16: &[[u8; super::INLINE]],
        stock_lens: &[u8],
        stock_spelling: &[u8],
    ) -> bool {
        segs.sort_unstable_by_key(|s| s.0);
        // Reconstruct per-band comparison via two-pointer over [0, m)
        let mut bi = 0usize;
        let mut b_start = 0u32;
        let mut si = 0usize;
        let mut cur = 0u32;
        while cur < m {
            if si >= segs.len() || bi >= stock_bands.len() {
                return false;
            }
            let (s_src, s_w, s_dst, ref s_word) = segs[si];
            if s_src > cur {
                return false;
            }
            let s_end = s_src + s_w;
            let b = stock_bands[bi];
            let b_end = b.end();
            let overlap_end = s_end.min(b_end);
            if overlap_end <= cur {
                return false;
            }
            // Check dst alignment
            let expect_dst = b.dst() + (cur - b_start);
            let got_dst = s_dst + (cur - s_src);
            if expect_dst != got_dst {
                return false;
            }
            // Check word bytes (stock band word has the byte `a` appended at the end; s_word is the prefix without `a`)
            let code = b.code() as usize;
            let stock_w: &[u8] = if stock_lens[code] == super::LONG {
                super::long_word(&stock_inline16[code], stock_spelling)
            } else {
                &stock_inline16[code][..usize::from(stock_lens[code])]
            };
            if stock_w.is_empty() || &stock_w[..stock_w.len() - 1] != s_word.as_slice() {
                return false;
            }
            cur = overlap_end;
            if cur == s_end {
                si += 1;
            }
            if cur == b_end {
                b_start = b_end;
                bi += 1;
            }
        }
        cur == m && si == segs.len() && bi == stock_bands.len()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn analyze_block(
        n: u32,
        m: u32,
        ns: usize,
        strips_raw: &[u32],
        image_order: &[u32],
        stock_nodes: usize,
        stock_steps: usize,
        stock_bands: &[super::Band],
        stock_inline16: &[[u8; super::INLINE]],
        stock_lens: &[u8],
        stock_spelling: &[u8],
        edges_wired: &[u32],
        bits: u32,
    ) {
        let mut strips = Vec::with_capacity(ns);
        for i in 0..ns {
            strips.push(Strip::unpack(&strips_raw[3 * i..3 * i + 3]));
        }

        // Count stock A-gaps and B-gaps
        let mut stock_agaps = 0u32;
        let mut x = 0u32;
        for s in &strips {
            if x < s.from {
                stock_agaps += 1;
            }
            x = s.from + s.width;
        }
        if x < n {
            stock_agaps += 1;
        }
        let mut stock_bgaps = 0u32;
        x = 0;
        for &idx in image_order {
            let s = strips[idx as usize];
            if x < s.to {
                stock_bgaps += 1;
            }
            x = s.to + s.width;
        }
        if x < n {
            stock_bgaps += 1;
        }

        // Stock literal band stats
        let mut stock_lit_bands = 0u32;
        let mut stock_lit_rows = 0u32;
        let mut b_prev = 0u32;
        for b in stock_bands {
            let w = b.end() - b_prev;
            b_prev = b.end();
            if b.code() < 256 {
                stock_lit_bands += 1;
                stock_lit_rows += w;
            }
        }

        // Single linear two-pointer merge over S_A (strips sorted by from) and S_B (image_order sorted by to)
        #[derive(Clone, Copy)]
        struct Piece {
            x: u32,
            w: u32,
            kind: u8, // 0=E0, 1=D\I, 2=I\D, 3=D cap I
            a_idx: u32,
            b_idx: u32,
            ret_a: u32,
            ret_b: u32,
        }
        let mut pieces: Vec<Piece> = Vec::with_capacity(4 * ns + 4);
        let (mut ia, mut ib) = (0usize, 0usize);
        let (mut cur, mut ret_a, mut ret_b) = (0u32, 0u32, 0u32);
        let mut mass_e0 = 0u32;
        let mut mass_dmi = 0u32;
        let mut mass_imd = 0u32;
        let mut mass_dci = 0u32;
        let mut cnt_e0 = 0u32;
        let mut cnt_dmi = 0u32;
        let mut cnt_imd = 0u32;
        let mut cnt_dmi_merged = 0u32;
        let mut cnt_imd_merged = 0u32;
        let mut prev_kind = 255u8;

        let mut dom_has_dci = vec![false; ns];
        let mut img_has_dci = vec![false; ns];
        let mut dom_ret_b = vec![0u32; ns];
        let mut img_ret_a = vec![0u32; ns];

        while cur < n {
            while ia < ns && strips[ia].from + strips[ia].width <= cur {
                ia += 1;
            }
            while ib < ns && {
                let jb = image_order[ib] as usize;
                strips[jb].to + strips[jb].width <= cur
            } {
                ib += 1;
            }
            let in_a = ia < ns && cur >= strips[ia].from;
            let a_end = if in_a {
                strips[ia].from + strips[ia].width
            } else if ia < ns {
                strips[ia].from
            } else {
                n
            };
            let jb = if ib < ns { image_order[ib] as usize } else { 0 };
            let in_b = ib < ns && cur >= strips[jb].to;
            let b_end = if in_b {
                strips[jb].to + strips[jb].width
            } else if ib < ns {
                strips[jb].to
            } else {
                n
            };
            let end = a_end.min(b_end);
            let w = end - cur;
            let kind = match (in_a, in_b) {
                (false, false) => 0,
                (true, false) => 1,
                (false, true) => 2,
                (true, true) => 3,
            };
            pieces.push(Piece {
                x: cur,
                w,
                kind,
                a_idx: if in_a { ia as u32 } else { u32::MAX },
                b_idx: if in_b { jb as u32 } else { u32::MAX },
                ret_a,
                ret_b,
            });
            match kind {
                0 => {
                    mass_e0 += w;
                    cnt_e0 += 1;
                    ret_a += w;
                    ret_b += w;
                }
                1 => {
                    mass_dmi += w;
                    cnt_dmi += 1;
                    if prev_kind != 1 {
                        cnt_dmi_merged += 1;
                    }
                    if cur == strips[ia].from {
                        dom_ret_b[ia] = ret_b;
                    }
                    ret_b += w;
                }
                2 => {
                    mass_imd += w;
                    cnt_imd += 1;
                    if prev_kind != 2 {
                        cnt_imd_merged += 1;
                    }
                    if cur == strips[jb].to {
                        img_ret_a[jb] = ret_a;
                    }
                    ret_a += w;
                }
                3 => {
                    mass_dci += w;
                    dom_has_dci[ia] = true;
                    img_has_dci[jb] = true;
                }
                _ => unreachable!(),
            }
            prev_kind = kind;
            cur = end;
        }

        // Strip purity counts
        let mut dom_pure = 0u32;
        let mut img_pure = 0u32;
        let mut iso_1step = 0u32;
        let mut iso_mass = 0u32;
        let mut img_pure_mass = 0u32;
        let mut dom_pure_mass = 0u32;
        for i in 0..ns {
            let dp = !dom_has_dci[i];
            let ip = !img_has_dci[i];
            let w = strips[i].width;
            if dp {
                dom_pure += 1;
                dom_pure_mass += w;
            }
            if ip {
                img_pure += 1;
                img_pure_mass += w;
            }
            if dp && ip {
                iso_1step += 1;
                iso_mass += w;
            }
        }

        // --- Rule R1: Excise E0 = A-gap cap B-gap before node creation ---
        let mut e0_segs: Vec<(u32, u32, u32, Vec<u8>)> = Vec::new();
        for p in &pieces {
            if p.kind == 0 {
                e0_segs.push((p.ret_b, p.w, p.ret_a, Vec::new()));
            }
        }
        let (r1_nodes, r1_steps, r1_exact_ok) = {
            let mut sim = SimElim::new();
            let mut strip_id = vec![0usize; ns];
            for i in 0..ns {
                strip_id[i] = sim.add_node(strips[i].width, vec![strips[i].byte], 0, 0);
            }
            let (mut term0, mut term1) = ((0, 0), (0, 0));
            let (mut ord0, mut ord1) = ((0, 0), (0, 0));
            // Build Order 0 (strips + merged I\D pieces) and Order 1 (strips + merged D\I pieces)
            // Merge adjacent I\D pieces into single A-gap nodes; merge adjacent D\I pieces into single B-gap nodes.
            let mut idx_a = 0usize;
            let mut pi = 0usize;
            while pi < pieces.len() {
                if pieces[pi].kind == 2 {
                    let start_ret_a = pieces[pi].ret_a;
                    let mut w_sum = 0u32;
                    while pi < pieces.len() && pieces[pi].kind == 2 {
                        w_sum += pieces[pi].w;
                        pi += 1;
                    }
                    let id = sim.add_node(w_sum, Vec::new(), start_ret_a, 0);
                    sim.append_to(&mut ord0, id, 0);
                    sim.append_to(&mut term1, id, 1);
                } else if pieces[pi].kind == 1 || pieces[pi].kind == 3 {
                    let s_i = pieces[pi].a_idx as usize;
                    if s_i == idx_a {
                        sim.append_to(&mut ord0, strip_id[s_i], 0);
                        idx_a += 1;
                    }
                    pi += 1;
                } else {
                    pi += 1;
                }
            }
            assert_eq!(idx_a, ns);

            let mut idx_b = 0usize;
            pi = 0;
            while pi < pieces.len() {
                if pieces[pi].kind == 1 {
                    let start_ret_b = pieces[pi].ret_b;
                    let mut w_sum = 0u32;
                    while pi < pieces.len() && pieces[pi].kind == 1 {
                        w_sum += pieces[pi].w;
                        pi += 1;
                    }
                    let id = sim.add_node(w_sum, Vec::new(), 0, start_ret_b);
                    sim.append_to(&mut ord1, id, 1);
                    sim.append_to(&mut term0, id, 0);
                } else if pieces[pi].kind == 2 || pieces[pi].kind == 3 {
                    let s_j = pieces[pi].b_idx as usize;
                    if idx_b < ns && image_order[idx_b] as usize == s_j {
                        sim.append_to(&mut ord1, strip_id[s_j], 1);
                        idx_b += 1;
                    }
                    pi += 1;
                } else {
                    pi += 1;
                }
            }
            assert_eq!(idx_b, ns);

            let nodes = (sim.nodes.len() - 1) as u32;
            sim.close(0, term0, ord0);
            sim.close(1, term1, ord1);
            let steps = sim.eliminate(n - mass_e0);
            let mut segs = e0_segs.clone();
            segs.extend(sim.collect_survivors());
            let ok = verify_exact(
                m,
                &mut segs,
                stock_bands,
                stock_inline16,
                stock_lens,
                stock_spelling,
            );
            (nodes, steps, ok)
        };

        // --- Rule R2b: Excise E0 + pre-contract whole img_pure and dom_pure strips ---
        let (r2b_nodes, r2b_steps, r2b_exact_ok) = {
            let mut sim = SimElim::new();
            let mut strip_id = vec![0usize; ns];
            let mut segs = e0_segs.clone();
            let mut skipped_mass = mass_e0;
            for i in 0..ns {
                let dp = !dom_has_dci[i];
                let ip = !img_has_dci[i];
                if dp && ip {
                    // 1-step isolated strip: zero nodes, zero steps!
                    segs.push((dom_ret_b[i], strips[i].width, img_ret_a[i], vec![strips[i].byte]));
                    skipped_mass += 2 * strips[i].width;
                } else if ip {
                    // Pre-terminal exit strip: lives in ord0 and term1 with known dst & word=[byte]
                    strip_id[i] = sim.add_node(strips[i].width, vec![strips[i].byte], img_ret_a[i], 0);
                    skipped_mass += strips[i].width;
                } else if dp {
                    // Pre-entry strip: lives in ord1 and term0 with known src & word=[byte]
                    strip_id[i] = sim.add_node(strips[i].width, vec![strips[i].byte], 0, dom_ret_b[i]);
                    skipped_mass += strips[i].width;
                } else {
                    // Internal strip: lives in both ord0 and ord1
                    strip_id[i] = sim.add_node(strips[i].width, vec![strips[i].byte], 0, 0);
                }
            }
            let (mut term0, mut term1) = ((0, 0), (0, 0));
            let (mut ord0, mut ord1) = ((0, 0), (0, 0));

            // Order 0:
            // - Skip kind==0 (E0)
            // - Skip kind==1 if dom_pure[a_idx] (the entire strip was pre-contracted out of ord0!)
            // - Skip kind==2 if img_pure[b_idx] (the entire strip image was pre-contracted with its A-gap!)
            // - Remaining kind==2 pieces (from mixed strips whose image partially hits A-gap) become A-gap nodes in ord0 & term1
            // - Remaining strips (!dom_pure[a_idx]) enter ord0 (and if img_pure[a_idx], ALSO enter term1!)
            let mut added_a = vec![false; ns];
            let mut pi = 0usize;
            while pi < pieces.len() {
                let p = pieces[pi];
                if p.kind == 2 {
                    let jb = p.b_idx as usize;
                    if !img_has_dci[jb] {
                        // Whole strip jb is img_pure -> this A-gap piece is already absorbed into strip jb!
                        pi += 1;
                        continue;
                    }
                    // Merge consecutive unabsorbed kind==2 pieces
                    let start_ret_a = p.ret_a;
                    let mut w_sum = 0u32;
                    while pi < pieces.len()
                        && pieces[pi].kind == 2
                        && img_has_dci[pieces[pi].b_idx as usize]
                    {
                        w_sum += pieces[pi].w;
                        pi += 1;
                    }
                    let id = sim.add_node(w_sum, Vec::new(), start_ret_a, 0);
                    sim.append_to(&mut ord0, id, 0);
                    sim.append_to(&mut term1, id, 1);
                } else if p.kind == 1 || p.kind == 3 {
                    let s_i = p.a_idx as usize;
                    if !added_a[s_i] {
                        added_a[s_i] = true;
                        if dom_has_dci[s_i] {
                            // !dom_pure: strip s_i stays in ord0
                            sim.append_to(&mut ord0, strip_id[s_i], 0);
                            if !img_has_dci[s_i] {
                                // img_pure: strip s_i is a pre-terminal in term1!
                                sim.append_to(&mut term1, strip_id[s_i], 1);
                            }
                        }
                    }
                    pi += 1;
                } else {
                    pi += 1;
                }
            }

            // Order 1 (symmetric):
            let mut added_b = vec![false; ns];
            pi = 0;
            while pi < pieces.len() {
                let p = pieces[pi];
                if p.kind == 1 {
                    let ia = p.a_idx as usize;
                    if !dom_has_dci[ia] {
                        // Whole strip ia is dom_pure -> this B-gap piece is already absorbed into strip ia!
                        pi += 1;
                        continue;
                    }
                    let start_ret_b = p.ret_b;
                    let mut w_sum = 0u32;
                    while pi < pieces.len()
                        && pieces[pi].kind == 1
                        && dom_has_dci[pieces[pi].a_idx as usize]
                    {
                        w_sum += pieces[pi].w;
                        pi += 1;
                    }
                    let id = sim.add_node(w_sum, Vec::new(), 0, start_ret_b);
                    sim.append_to(&mut ord1, id, 1);
                    sim.append_to(&mut term0, id, 0);
                } else if p.kind == 2 || p.kind == 3 {
                    let s_j = p.b_idx as usize;
                    if !added_b[s_j] {
                        added_b[s_j] = true;
                        if img_has_dci[s_j] {
                            // !img_pure: strip s_j stays in ord1
                            sim.append_to(&mut ord1, strip_id[s_j], 1);
                            if !dom_has_dci[s_j] {
                                // dom_pure: strip s_j is a pre-entry in term0!
                                sim.append_to(&mut term0, strip_id[s_j], 0);
                            }
                        }
                    }
                    pi += 1;
                } else {
                    pi += 1;
                }
            }

            let nodes = (sim.nodes.len() - 1) as u32;
            sim.close(0, term0, ord0);
            sim.close(1, term1, ord1);
            let steps = sim.eliminate(n - skipped_mass);
            segs.extend(sim.collect_survivors());
            let ok = verify_exact(
                m,
                &mut segs,
                stock_bands,
                stock_inline16,
                stock_lens,
                stock_spelling,
            );
            (nodes, steps, ok)
        };

        // --- Rule R2c: Core D cap I ONLY (split every strip at D\I and I\D boundaries) ---
        // Every strip i is split into sub-strips aligned with the 4-type partition on its domain AND its image.
        // Sub-strips with dom in D\I and img in I\D -> solved directly (1-step)!
        // Sub-strips with dom in D cap I and img in I\D -> pre-terminal in ord0 & term1!
        // Sub-strips with dom in D\I and img in D cap I -> pre-entry in ord1 & term0!
        // Sub-strips with dom in D cap I and img in D cap I -> internal strip in ord0 & ord1!
        let (r2c_nodes, r2c_steps, r2c_exact_ok) = {
            // Collect per-strip domain pieces and image pieces
            let mut dom_pcs: Vec<Vec<(u32, u32, u8, u32)>> = vec![Vec::new(); ns]; // (off, w, kind, ret_b)
            let mut img_pcs: Vec<Vec<(u32, u32, u8, u32)>> = vec![Vec::new(); ns]; // (off, w, kind, ret_a)
            for p in &pieces {
                if p.kind == 1 || p.kind == 3 {
                    let i = p.a_idx as usize;
                    dom_pcs[i].push((p.x - strips[i].from, p.w, p.kind, p.ret_b));
                }
                if p.kind == 2 || p.kind == 3 {
                    let j = p.b_idx as usize;
                    img_pcs[j].push((p.x - strips[j].to, p.w, p.kind, p.ret_a));
                }
            }
            let mut sim = SimElim::new();
            let mut segs = e0_segs.clone();
            // For ordering in ord0 (by domain x) and ord1 (by image x), collect (coord, node_id, is_term)
            let mut a_items: Vec<(u32, usize, bool)> = Vec::new();
            let mut b_items: Vec<(u32, usize, bool)> = Vec::new();
            for i in 0..ns {
                let dp = &dom_pcs[i];
                let ip = &img_pcs[i];
                let (mut di, mut ii) = (0usize, 0usize);
                let mut off = 0u32;
                let sw = strips[i].width;
                while off < sw {
                    while dp[di].0 + dp[di].1 <= off {
                        di += 1;
                    }
                    while ip[ii].0 + ip[ii].1 <= off {
                        ii += 1;
                    }
                    let d_end = dp[di].0 + dp[di].1;
                    let i_end = ip[ii].0 + ip[ii].1;
                    let end = d_end.min(i_end);
                    let w = end - off;
                    let dom_is_bgap = dp[di].2 == 1;
                    let img_is_agap = ip[ii].2 == 2;
                    let src = dp[di].3 + (off - dp[di].0);
                    let dst = ip[ii].3 + (off - ip[ii].0);
                    match (dom_is_bgap, img_is_agap) {
                        (true, true) => {
                            // 1-step solved!
                            segs.push((src, w, dst, vec![strips[i].byte]));
                        }
                        (false, true) => {
                            // dom in D cap I, img in I\D -> pre-terminal in ord0 & term1
                            let id = sim.add_node(w, vec![strips[i].byte], dst, 0);
                            a_items.push((strips[i].from + off, id, true));
                        }
                        (true, false) => {
                            // dom in D\I, img in D cap I -> pre-entry in ord1 & term0
                            let id = sim.add_node(w, vec![strips[i].byte], 0, src);
                            b_items.push((strips[i].to + off, id, true));
                        }
                        (false, false) => {
                            // dom in D cap I, img in D cap I -> internal strip in ord0 & ord1
                            let id = sim.add_node(w, vec![strips[i].byte], 0, 0);
                            a_items.push((strips[i].from + off, id, false));
                            b_items.push((strips[i].to + off, id, false));
                        }
                    }
                    off = end;
                }
            }
            a_items.sort_unstable_by_key(|x| x.0);
            b_items.sort_unstable_by_key(|x| x.0);
            let (mut term0, mut term1) = ((0, 0), (0, 0));
            let (mut ord0, mut ord1) = ((0, 0), (0, 0));
            for &(_, id, is_t1) in &a_items {
                sim.append_to(&mut ord0, id, 0);
                if is_t1 {
                    sim.append_to(&mut term1, id, 1);
                }
            }
            for &(_, id, is_t0) in &b_items {
                sim.append_to(&mut ord1, id, 1);
                if is_t0 {
                    sim.append_to(&mut term0, id, 0);
                }
            }
            let nodes = (sim.nodes.len() - 1) as u32;
            sim.close(0, term0, ord0);
            sim.close(1, term1, ord1);
            let steps = sim.eliminate(mass_dci);
            segs.extend(sim.collect_survivors());
            let ok = verify_exact(
                m,
                &mut segs,
                stock_bands,
                stock_inline16,
                stock_lens,
                stock_spelling,
            );
            (nodes, steps, ok)
        };

        // --- Rule R3: Link graph anatomy on edges[0..m] ---
        let mask = (1u32 << bits) - 1;
        let mut is_e0 = vec![false; m as usize];
        for r in 0..m as usize {
            let code = edges_wired[r] >> bits;
            if code < 256 {
                is_e0[r] = true;
            }
        }
        let mut e0_to_e0_links = 0u32;
        let mut e0_to_non_e0_links = 0u32;
        let mut non_e0_to_e0_links = 0u32;
        let mut non_e0_to_non_e0_links = 0u32;
        for r in 0..m as usize {
            let next_r = (edges_wired[r] & mask) as usize;
            match (is_e0[r], is_e0[next_r]) {
                (true, true) => e0_to_e0_links += 1,
                (true, false) => e0_to_non_e0_links += 1,
                (false, true) => non_e0_to_e0_links += 1,
                (false, false) => non_e0_to_non_e0_links += 1,
            }
        }

        push(BlockCensus {
            n,
            m,
            ns: ns as u32,
            stock_agaps,
            stock_bgaps,
            stock_nodes: stock_nodes as u32,
            stock_steps: stock_steps as u32,
            stock_bands: stock_bands.len() as u32,
            stock_lit_bands,
            stock_lit_rows,
            mass_e0,
            mass_dmi,
            mass_imd,
            mass_dci,
            cnt_e0,
            cnt_dmi,
            cnt_imd,
            cnt_dmi_merged,
            cnt_imd_merged,
            r1_nodes,
            r1_steps,
            r1_exact_ok,
            dom_pure,
            img_pure,
            iso_1step,
            iso_mass,
            img_pure_mass,
            dom_pure_mass,
            r2b_nodes,
            r2b_steps,
            r2b_exact_ok,
            r2c_nodes,
            r2c_steps,
            r2c_exact_ok,
            e0_to_e0_links,
            e0_to_non_e0_links,
            non_e0_to_e0_links,
            non_e0_to_non_e0_links,
        });
    }
}
