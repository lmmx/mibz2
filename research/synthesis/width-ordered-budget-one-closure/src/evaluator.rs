#![forbid(unsafe_code)]

use crate::{Book, CoreVertex, RefinedColumn, NONE};

#[derive(Clone, Debug, Default)]
pub struct EvalMetrics {
    pub walk_steps: u64,
    pub total_bytes_emitted: u64,
    pub deg1_steps: u64,
    pub linear_scan_steps: u64,
    pub bsearch_steps: u64,
    pub total_strip_probes: u64,
    pub slp_pops: u64,
    pub graph_bytes: u64,
    pub flat_dict_bytes: u64,
}

impl EvalMetrics {
    pub fn add(&mut self, o: &Self) {
        self.walk_steps += o.walk_steps;
        self.total_bytes_emitted += o.total_bytes_emitted;
        self.deg1_steps += o.deg1_steps;
        self.linear_scan_steps += o.linear_scan_steps;
        self.bsearch_steps += o.bsearch_steps;
        self.total_strip_probes += o.total_strip_probes;
        self.slp_pops += o.slp_pops;
        self.graph_bytes = self.graph_bytes.max(o.graph_bytes);
        self.flat_dict_bytes = self.flat_dict_bytes.max(o.flat_dict_bytes);
    }
}

/// Compact O(|V_1| + |E_1|) executable 1-core graph handed directly to an evaluator
/// without running K>=2 and without any O(n) or O(mass) arrays.
pub struct CoreEvaluator {
    /// Per-vertex: (f_edge_lo, f_edge_hi, f_start, word_id).
    v_f_lo: Vec<u32>,
    v_f_hi: Vec<u32>,
    v_f_start: Vec<u32>,
    v_word: Vec<u32>,
    /// Per F-edge (indexed contiguously per vertex): end offset within vertex, target vertex, target base offset.
    e_end_off: Vec<u32>,
    e_target_v: Vec<u32>,
    e_target_off: Vec<u32>,
    /// Start vertex and offset for primary mark `p`.
    start_v: u32,
    start_off: u32,
    pub n: u32,
}

impl CoreEvaluator {
    /// Build directly from `RefinedColumn` + `Woc1` core vertices in O(r + |V_1| + |E_1|).
    pub fn build(col: &RefinedColumn, core: &[CoreVertex]) -> Self {
        let nv = core.len();
        // Map each surviving L-strip `s` -> (owner vertex id, offset inside vertex).
        let mut strip_l_v = vec![NONE; col.r];
        let mut strip_l_off = vec![0u32; col.r];
        let mut total_f_edges = 0usize;
        let mut start_v = NONE;
        let mut start_off = 0u32;

        for (vi, cv) in core.iter().enumerate() {
            let vi_u = vi as u32;
            total_f_edges += (cv.f_hi - cv.f_lo) as usize;
            for s in cv.l_lo..cv.l_hi {
                strip_l_v[s as usize] = vi_u;
                strip_l_off[s as usize] = col.l_pos[s as usize] - cv.l_start;
            }
            if cv.l_start <= col.p && col.p < cv.l_start + cv.w {
                start_v = vi_u;
                start_off = col.p - cv.l_start;
            }
        }
        assert_ne!(start_v, NONE, "primary mark p not found in 1-core");

        let mut v_f_lo = Vec::with_capacity(nv);
        let mut v_f_hi = Vec::with_capacity(nv);
        let mut v_f_start = Vec::with_capacity(nv);
        let mut v_word = Vec::with_capacity(nv);

        let mut e_end_off = Vec::with_capacity(total_f_edges);
        let mut e_target_v = Vec::with_capacity(total_f_edges);
        let mut e_target_off = Vec::with_capacity(total_f_edges);

        for cv in core {
            let lo = e_end_off.len() as u32;
            for fj in cv.f_lo..cv.f_hi {
                let s = col.f_to_l[fj as usize] as usize;
                let tv = strip_l_v[s];
                debug_assert_ne!(tv, NONE);
                let end_off = col.f_pos[fj as usize + 1] - cv.f_start;
                e_end_off.push(end_off);
                e_target_v.push(tv);
                e_target_off.push(strip_l_off[s]);
            }
            let hi = e_end_off.len() as u32;
            v_f_lo.push(lo);
            v_f_hi.push(hi);
            v_f_start.push(cv.f_start);
            v_word.push(cv.word);
        }

        Self {
            v_f_lo,
            v_f_hi,
            v_f_start,
            v_word,
            e_end_off,
            e_target_v,
            e_target_off,
            start_v,
            start_off,
            n: col.n,
        }
    }

    pub fn graph_bytes(&self) -> usize {
        (self.v_f_lo.len() + self.v_f_hi.len() + self.v_f_start.len() + self.v_word.len()) * 4
            + (self.e_end_off.len() + self.e_target_v.len() + self.e_target_off.len()) * 4
    }

    /// Evaluate directly via SLP expansion (no pre-materialised flat words).
    pub fn evaluate_slp(&self, book: &Book, out: &mut Vec<u8>) -> EvalMetrics {
        out.clear();
        out.reserve(self.n as usize);
        let mut stack: Vec<u32> = Vec::with_capacity(256);
        let mut m = EvalMetrics {
            graph_bytes: self.graph_bytes() as u64,
            ..Default::default()
        };

        let mut v = self.start_v as usize;
        let mut off = self.start_off;
        let target_n = self.n as usize;

        while out.len() < target_n {
            m.walk_steps += 1;
            let root = self.v_word[v];
            if root < 256 {
                out.push(root as u8);
            } else {
                stack.push(root);
                while let Some(id) = stack.pop() {
                    m.slp_pops += 1;
                    if id < 256 {
                        out.push(id as u8);
                    } else {
                        let idx = id as usize;
                        stack.push(book.right[idx]);
                        stack.push(book.left[idx]);
                    }
                }
            }

            let lo = self.v_f_lo[v] as usize;
            let hi = self.v_f_hi[v] as usize;
            let deg = hi - lo;
            let ej = if deg == 1 {
                m.deg1_steps += 1;
                lo
            } else if deg <= 12 {
                m.linear_scan_steps += 1;
                let mut cur = lo;
                while cur + 1 < hi && self.e_end_off[cur] <= off {
                    cur += 1;
                }
                m.total_strip_probes += (cur - lo + 1) as u64;
                cur
            } else {
                m.bsearch_steps += 1;
                let slice = &self.e_end_off[lo..hi];
                // First index where e_end_off[idx] > off (upper_bound).
                let mut l = 0usize;
                let mut r = slice.len();
                let mut probes = 0u64;
                while l < r {
                    probes += 1;
                    let mid = (l + r) >> 1;
                    if slice[mid] <= off {
                        l = mid + 1;
                    } else {
                        r = mid;
                    }
                }
                m.total_strip_probes += probes;
                lo + l
            };

            let edge_start_off = if ej == lo { 0 } else { self.e_end_off[ej - 1] };
            let local_in_edge = off - edge_start_off;
            v = self.e_target_v[ej] as usize;
            off = self.e_target_off[ej] + local_in_edge;
        }
        m.total_bytes_emitted = out.len() as u64;
        m
    }

    /// Evaluate by flat-spelling each live 1-core vertex word ONCE into a contiguous byte pool,
    /// then walking the 1-core with bulk `extend_from_slice` copies (charges flat materialisation!).
    pub fn evaluate_flat_words(&self, book: &Book, out: &mut Vec<u8>) -> EvalMetrics {
        let nv = self.v_word.len();
        let mut pool_off = Vec::with_capacity(nv + 1);
        let mut total_dict = 0usize;
        for &w in &self.v_word {
            pool_off.push(total_dict as u32);
            total_dict += book.word_len(w) as usize;
        }
        pool_off.push(total_dict as u32);
        let mut pool = Vec::with_capacity(total_dict);
        let mut stack: Vec<u32> = Vec::with_capacity(256);
        for &w in &self.v_word {
            book.spell_append(w, &mut stack, &mut pool);
        }

        out.clear();
        out.reserve(self.n as usize);
        let mut m = EvalMetrics {
            graph_bytes: self.graph_bytes() as u64,
            flat_dict_bytes: (pool.len() + pool_off.len() * 4) as u64,
            ..Default::default()
        };

        let mut v = self.start_v as usize;
        let mut off = self.start_off;
        let target_n = self.n as usize;

        while out.len() < target_n {
            m.walk_steps += 1;
            let p0 = pool_off[v] as usize;
            let p1 = pool_off[v + 1] as usize;
            out.extend_from_slice(&pool[p0..p1]);

            let lo = self.v_f_lo[v] as usize;
            let hi = self.v_f_hi[v] as usize;
            let deg = hi - lo;
            let ej = if deg == 1 {
                lo
            } else if deg <= 12 {
                let mut cur = lo;
                while cur + 1 < hi && self.e_end_off[cur] <= off {
                    cur += 1;
                }
                cur
            } else {
                let slice = &self.e_end_off[lo..hi];
                let mut l = 0usize;
                let mut r = slice.len();
                while l < r {
                    let mid = (l + r) >> 1;
                    if slice[mid] <= off {
                        l = mid + 1;
                    } else {
                        r = mid;
                    }
                }
                lo + l
            };

            let edge_start_off = if ej == lo { 0 } else { self.e_end_off[ej - 1] };
            let local_in_edge = off - edge_start_off;
            v = self.e_target_v[ej] as usize;
            off = self.e_target_off[ej] + local_in_edge;
        }
        m.total_bytes_emitted = out.len() as u64;
        m
    }
}
