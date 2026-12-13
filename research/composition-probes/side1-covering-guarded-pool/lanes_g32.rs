// Appended to scratch `src/open/lanes.rs` ONLY.
// Provides 4-lane anchored walk over the Side-1 Covering-Compacted 32-Byte Guarded Pool (`desc[code] = (pool_off << 6) | len`).

struct WalkG32<'a> {
    edges: &'a [u32],
    pool: &'a [u8],
    desc: &'a [u32],
    g32_long: &'a [(u32, u32)],
    bits: u32,
    mask: u32,
    arena: &'a mut Arena,
    out: &'a mut Vec<u8>,
    n: usize,
    steps: usize,
    m: usize,
    anchors: [u32; ANCHORS],
    ends: [u32; ANCHORS],
    tail_span: [(u32, u16); ANCHORS],
    next: usize,
    bad: bool,
}

impl WalkG32<'_> {
    #[cold]
    #[inline(never)]
    fn flush_full_chunk(&mut self, lane: &mut Lane) -> bool {
        if self.out.len() + SLAB > self.n || self.arena.chunk_seg.len() >= u16::MAX as usize {
            self.bad = true;
            lane.off = 0;
            return false;
        }
        self.out.extend_from_slice(&*lane.slab);
        self.arena.chunk_seg.push(lane.seg);
        lane.off = 0;
        true
    }

    #[inline(always)]
    fn word(&mut self, lane: &mut Lane, edge: u32) {
        let code = (edge >> self.bits) as usize;
        lane.j = edge & self.mask;
        let cmd = self.desc[code];
        let len = (cmd & 63) as usize;
        let o = usize::from(lane.off);
        if len != 0 && o <= SLAB - 32 {
            let p = (cmd >> 6) as usize;
            lane.slab[o..o + 32].copy_from_slice(&self.pool[p..p + 32]);
            lane.off = (o + len) as u16;
        } else {
            self.spill_word(lane, cmd);
        }
    }

    #[cold]
    #[inline(never)]
    fn spill_word(&mut self, lane: &mut Lane, cmd: u32) {
        let len = (cmd & 63) as usize;
        let mut word = if len != 0 {
            let p = (cmd >> 6) as usize;
            &self.pool[p..p + len]
        } else {
            let (p, wlen) = self.g32_long[(cmd >> 6) as usize];
            &self.pool[p as usize..p as usize + wlen as usize]
        };
        loop {
            let o = usize::from(lane.off);
            let take = word.len().min(SLAB.saturating_sub(o));
            lane.slab[o..o + take].copy_from_slice(&word[..take]);
            let next_o = o + take;
            lane.off = next_o as u16;
            word = &word[take..];
            if next_o == SLAB && !self.flush_full_chunk(lane) {
                return;
            }
            if word.is_empty() {
                return;
            }
        }
    }

    fn start(&mut self, lane: &mut Lane) -> bool {
        loop {
            if self.next == ANCHORS || self.bad || self.steps >= self.m {
                self.bad |= self.next < ANCHORS;
                return false;
            }
            lane.seg = self.next as u8;
            lane.off = 0;
            self.next += 1;
            let edge = self.edges[self.anchors[usize::from(lane.seg)] as usize] & !TAG;
            self.word(lane, edge);
            self.steps += 1;
            if !self.hit(lane) {
                return !self.bad;
            }
        }
    }

    #[inline(always)]
    fn hit(&mut self, lane: &mut Lane) -> bool {
        if self.edges[lane.j as usize] & TAG == 0 {
            return false;
        }
        let seg = usize::from(lane.seg);
        self.ends[seg] = lane.j;
        let off = usize::from(lane.off);
        if off == SLAB {
            self.flush_full_chunk(lane);
        } else if off > 0 {
            match self.arena.push_tail(&lane.slab[..off]) {
                Some(span) => self.tail_span[seg] = span,
                None => self.bad = true,
            }
            lane.off = 0;
        }
        true
    }

    #[inline(never)]
    fn run<const K: usize>(&mut self, lanes: &mut [Lane]) -> bool {
        let lanes = &mut lanes[..K];
        let edges = self.edges;
        let desc = self.desc;
        let pool = self.pool;
        let g32_long = self.g32_long;
        let (bits, mask) = (self.bits, self.mask);
        let mut j: [u32; K] = std::array::from_fn(|i| lanes[i].j);
        let mut off: [usize; K] = std::array::from_fn(|i| usize::from(lanes[i].off));
        let iters = (self.m - self.steps) / K;
        let mut done = 0;
        let mut hit = false;
        'walk: while done < iters {
            let e: [u32; K] = std::array::from_fn(|i| edges[j[i] as usize]);
            if (e.iter().fold(0, |a, &b| a | b) as i32) < 0 {
                hit = true;
                break;
            }
            done += 1;
            for i in 0..K {
                let code = (e[i] >> bits) as usize;
                j[i] = e[i] & mask;
                let cmd = desc[code];
                let len = (cmd & 63) as usize;
                let o = off[i];
                if len != 0 && o <= SLAB - 32 {
                    let p = (cmd >> 6) as usize;
                    lanes[i].slab[o..o + 32].copy_from_slice(&pool[p..p + 32]);
                    off[i] = o + len;
                } else if len == 0 {
                    let (p, wlen) = g32_long[(cmd >> 6) as usize];
                    let (p, wlen) = (p as usize, wlen as usize);
                    if wlen <= SLAB - o {
                        lanes[i].slab[o..o + wlen].copy_from_slice(&pool[p..p + wlen]);
                        off[i] = o + wlen;
                    } else {
                        lanes[i].j = j[i];
                        lanes[i].off = o as u16;
                        self.spill_word(&mut lanes[i], cmd);
                        off[i] = usize::from(lanes[i].off);
                        if self.bad {
                            break 'walk;
                        }
                    }
                } else {
                    lanes[i].j = j[i];
                    lanes[i].off = o as u16;
                    self.spill_word(&mut lanes[i], cmd);
                    off[i] = usize::from(lanes[i].off);
                    if self.bad {
                        break 'walk;
                    }
                }
            }
        }
        self.steps += K * done;
        for i in 0..K {
            lanes[i].j = j[i];
            lanes[i].off = off[i] as u16;
        }
        if self.bad {
            return false;
        }
        hit || (0..K).any(|i| edges[j[i] as usize] & TAG != 0)
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn walk_g32(
    edges: &mut [u32],
    pool: &[u8],
    desc: &[u32],
    g32_long: &[(u32, u32)],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut Arena,
    out: &mut Vec<u8>,
) {
    let m = edges.len();
    debug_assert!(m >= MIN_ROWS as usize && (mark as usize) < m);
    let anchors: [u32; ANCHORS] = std::array::from_fn(|k| {
        let a = mark as u64 + (k as u64 * m as u64) / ANCHORS as u64;
        (a % m as u64) as u32
    });
    for &a in &anchors {
        edges[a as usize] |= TAG;
    }
    arena.reset();
    out.clear();
    if out.capacity() < n {
        out.reserve_exact(n);
    }
    let mut w = WalkG32 {
        edges,
        pool,
        desc,
        g32_long,
        bits,
        mask: (1 << bits) - 1,
        arena,
        out,
        n,
        steps: 0,
        m,
        anchors,
        ends: [u32::MAX; ANCHORS],
        tail_span: [(0, 0); ANCHORS],
        next: 0,
        bad: false,
    };
    let mut lanes: Vec<Lane> = Vec::with_capacity(LANES);
    for _ in 0..LANES {
        let slab = w.arena.take_slab();
        let mut lane = Lane {
            slab,
            j: 0,
            off: 0,
            seg: 0,
        };
        if w.start(&mut lane) {
            lanes.push(lane);
        } else {
            w.arena.return_slab(lane.slab);
        }
    }
    while !lanes.is_empty() && !w.bad {
        let ok = match lanes.len() {
            4 => w.run::<4>(&mut lanes),
            3 => w.run::<3>(&mut lanes),
            2 => w.run::<2>(&mut lanes),
            _ => w.run::<1>(&mut lanes),
        };
        if !ok {
            w.bad = true;
            break;
        }
        let mut i = 0;
        while i < lanes.len() {
            if w.hit(&mut lanes[i]) && !w.start(&mut lanes[i]) {
                let retired = lanes.swap_remove(i);
                w.arena.return_slab(retired.slab);
                continue;
            }
            i += 1;
        }
    }
    for lane in lanes {
        w.arena.return_slab(lane.slab);
    }
    let (bad, ends, tail_span) = (w.bad, w.ends, w.tail_span);
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }
    if bad {
        super::emit_g32(edges, &[], pool, desc, g32_long, n, mark, bits, out);
        return;
    }

    // Identical cycle-order chunk permutation + backward tail insertion as stock `lanes::walk`!
    let mut cycle_segs = [0u8; ANCHORS];
    let mut num_cycle = 0usize;
    let mut in_cycle = [false; ANCHORS];
    let mut seg = 0usize;
    for _ in 0..ANCHORS {
        if in_cycle[seg] {
            break;
        }
        in_cycle[seg] = true;
        cycle_segs[num_cycle] = seg as u8;
        num_cycle += 1;
        let end_row = ends[seg];
        let Some(next_seg) = anchors.iter().position(|&a| a == end_row) else {
            super::emit_g32(edges, &[], pool, desc, g32_long, n, mark, bits, out);
            return;
        };
        seg = next_seg;
    }
    if seg != 0 || num_cycle != ANCHORS {
        super::emit_g32(edges, &[], pool, desc, g32_long, n, mark, bits, out);
        return;
    }

    let mut seg_chunks = [0usize; ANCHORS];
    for &s in &arena.chunk_seg {
        seg_chunks[usize::from(s)] += 1;
    }
    let mut total_bytes = 0usize;
    let mut cycle_chunk_off = [0usize; ANCHORS];
    let mut cur_chunk = 0usize;
    for k in 0..num_cycle {
        let s = usize::from(cycle_segs[k]);
        cycle_chunk_off[s] = cur_chunk;
        cur_chunk += seg_chunks[s];
        total_bytes += seg_chunks[s] * SLAB + usize::from(tail_span[s].1);
    }
    if total_bytes != n {
        super::emit_g32(edges, &[], pool, desc, g32_long, n, mark, bits, out);
        return;
    }

    let total_chunks = arena.chunk_seg.len();
    arena.order.resize(total_chunks, 0);
    let mut next_slot = cycle_chunk_off;
    for (ci, &s) in arena.chunk_seg.iter().enumerate() {
        let su = usize::from(s);
        arena.order[next_slot[su]] = ci as u16;
        next_slot[su] += 1;
    }
    arena.visited.clear();
    arena.visited.resize(total_chunks, false);
    let mut tmp = arena.take_slab();
    for start in 0..total_chunks {
        if arena.visited[start] || usize::from(arena.order[start]) == start {
            arena.visited[start] = true;
            continue;
        }
        tmp.copy_from_slice(&out[start * SLAB..(start + 1) * SLAB]);
        let mut hole = start;
        loop {
            arena.visited[hole] = true;
            let src = usize::from(arena.order[hole]);
            if src == start {
                out[hole * SLAB..(hole + 1) * SLAB].copy_from_slice(&*tmp);
                break;
            }
            out.copy_within(src * SLAB..(src + 1) * SLAB, hole * SLAB);
            hole = src;
        }
    }
    arena.return_slab(tmp);

    out.resize(n, 0);
    let mut write_end = n;
    for k in (0..num_cycle).rev() {
        let s = usize::from(cycle_segs[k]);
        let (toff, tlen) = tail_span[s];
        let tlen = usize::from(tlen);
        if tlen > 0 {
            let toff = toff as usize;
            write_end -= tlen;
            out[write_end..write_end + tlen].copy_from_slice(&arena.tails[toff..toff + tlen]);
        }
        let c_cnt = seg_chunks[s];
        if c_cnt > 0 {
            let bytes = c_cnt * SLAB;
            let src_start = cycle_chunk_off[s] * SLAB;
            write_end -= bytes;
            if src_start != write_end {
                out.copy_within(src_start..src_start + bytes, write_end);
            }
        }
    }
    debug_assert_eq!(write_end, 0);
}
