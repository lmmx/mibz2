//! Zero-tape absorbing-sentinel unpermuted linked-slab phase-split walker (`UPW_4`, `UPW_8`)
//! and L2-capped (`<= 128 KiB`) flat-arena hybrid (`HYB`), feeding cycle-order crate-internal
//! 1-pass AVX2 `rle::RleStream` + 64 KiB-tiled `crc::update_with` directly into `out`.

#![forbid(unsafe_code)]

use super::wb_flat::ActionTable;
use crate::{crc, rle, ErrorKind, Kernels};

const CRC_TILE: usize = 64 * 1024;
const NONE_CHUNK: u32 = u32::MAX;

// Hard cap for HYB bounded flat-arena tour: 512 pages * 128 u16 = 65,536 u16 = 128 KiB.
const HYB_PAGE: usize = 128;
const HYB_MAX_PAGES: usize = 512;
const HYB_ANCHORS: usize = 64;
const HYB_LANES: usize = 8;
const HYB_QUANTUM: usize = 32;

/// Reusable scratch for `UPW` and `HYB`.
/// For `UPW_4` / `UPW_8`, `hyb_pool` is NEVER allocated (`0 B` tour tape).
#[derive(Default)]
pub(super) struct UpwArena {
    /// Active slabs (`LANES` slabs of `SLAB + 16` bytes, dynamically sized to active `SLAB`)
    slabs: Vec<Vec<u8>>,
    /// Per-chunk singly-linked next pointer (`chunk_idx -> next chunk_idx or NONE_CHUNK`)
    next_chunk: Vec<u32>,
    /// Contiguous `< SLAB` tails across finished segments (`<= ANCHORS * SLAB`)
    tails: Vec<u8>,
    /// Hard-capped `<= 128 KiB` flat paged pool used ONLY by `HYB` on `m <= M_CUT` blocks
    hyb_pool: Vec<u16>,
    hyb_next_page: Vec<u16>,
    hyb_page_len: Vec<u8>,
}

impl UpwArena {
    fn prepare_slabs(&mut self, lanes: usize, slab: usize) {
        let need = slab + 16;
        if self.slabs.len() < lanes {
            self.slabs.resize_with(lanes, || vec![0u8; need]);
        }
        for s in &mut self.slabs[..lanes] {
            if s.len() < need {
                s.resize(need, 0);
            }
        }
    }

    fn scratch_bytes(&self) -> usize {
        let slab_b: usize = self.slabs.iter().map(|v| v.capacity()).sum();
        slab_b + self.next_chunk.capacity() * 4 + self.tails.capacity()
    }

    fn hyb_tour_bytes(&self) -> usize {
        self.hyb_pool.capacity() * 2
            + self.hyb_next_page.capacity() * 2
            + self.hyb_page_len.capacity()
    }
}

/// Emit a single `WB_Flat` `LONG` action into `slab` (`SLAB` payload bytes), flushing full
/// `SLAB`-byte chunks unpermuted into `stage` and linking them into `seg`.
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spill_long_unpermuted<const SLAB: usize>(
    slab: &mut [u8],
    off: &mut usize,
    seg: usize,
    code: usize,
    wb: &ActionTable,
    spelling: &[u8],
    stage: &mut Vec<u8>,
    next_chunk: &mut Vec<u32>,
    head_chunk: &mut [u32],
    tail_chunk: &mut [u32],
    total_emitted: &mut usize,
    n: usize,
) -> bool {
    let act = wb.act_long[code - wb.s16];
    let loff = act.off as usize;
    let mut word = &spelling[loff..loff + act.base_len()];
    loop {
        let o = *off;
        let take = word.len().min(SLAB - o);
        slab[o..o + take].copy_from_slice(&word[..take]);
        let next_o = o + take;
        word = &word[take..];
        if next_o == SLAB {
            if !flush_unpermuted::<SLAB>(
                slab,
                SLAB,
                seg,
                stage,
                next_chunk,
                head_chunk,
                tail_chunk,
                total_emitted,
                n,
            ) {
                return false;
            }
            *off = 0;
        } else {
            *off = next_o;
        }
        if word.is_empty() {
            break;
        }
    }
    let o = *off;
    slab[o] = act.byte();
    let next_o = o + 1;
    if next_o == SLAB {
        if !flush_unpermuted::<SLAB>(
            slab,
            SLAB,
            seg,
            stage,
            next_chunk,
            head_chunk,
            tail_chunk,
            total_emitted,
            n,
        ) {
            return false;
        }
        *off = 0;
    } else {
        *off = next_o;
    }
    true
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn flush_unpermuted<const SLAB: usize>(
    slab: &mut [u8],
    cur_off: usize,
    seg: usize,
    stage: &mut Vec<u8>,
    next_chunk: &mut Vec<u32>,
    head_chunk: &mut [u32],
    tail_chunk: &mut [u32],
    total_emitted: &mut usize,
    n: usize,
) -> bool {
    if *total_emitted + SLAB > n {
        return false;
    }
    let cid = next_chunk.len() as u32;
    stage.extend_from_slice(&slab[..SLAB]);
    next_chunk.push(NONE_CHUNK);
    if head_chunk[seg] == NONE_CHUNK {
        head_chunk[seg] = cid;
    } else {
        next_chunk[tail_chunk[seg] as usize] = cid;
    }
    tail_chunk[seg] = cid;
    *total_emitted += SLAB;
    let rem = cur_off - SLAB;
    if rem > 0 {
        slab.copy_within(SLAB..cur_off, 0);
    }
    true
}

/// Core zero-tape absorbing-sentinel unpermuted linked-slab phase split + cycle-order 1-pass
/// AVX2 `RleStream` + 64 KiB-tiled `crc::update_with`.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn run_upw<const LANES: usize, const ANCHORS: usize, const SLAB: usize, const QUANTUM: usize>(
    arena: &mut UpwArena,
    links: &mut [u32],
    root: u32,
    bits: u32,
    wb: &ActionTable,
    spelling: &[u8],
    n: usize,
    stage: &mut Vec<u8>,
    out: &mut Vec<u8>,
    k: Kernels,
) -> Option<Result<u32, ErrorKind>> {
    let m = links.len();
    if !(ANCHORS..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
        return None;
    }
    let stop = (u32::MAX >> bits).min(u16::MAX as u32);
    if wb.total > stop as usize || m > (1usize << bits) {
        return None;
    }

    #[cfg(diag)]
    let t_walk = std::time::Instant::now();

    arena.prepare_slabs(LANES, SLAB);
    arena.next_chunk.clear();
    arena.tails.clear();
    stage.clear();
    if stage.capacity() < n {
        stage.reserve_exact(n - stage.len());
    }

    let at: [usize; ANCHORS] = std::array::from_fn(|i| (root as usize + i * m / ANCHORS) % m);
    let initial: [u32; ANCHORS] = std::array::from_fn(|i| {
        let a = at[i];
        std::mem::replace(&mut links[a], (stop << bits) | a as u32)
    });

    let mask = (1u32 << bits) - 1;
    let mut follower = [ANCHORS; ANCHORS];
    let mut head_chunk = [NONE_CHUNK; ANCHORS];
    let mut tail_chunk = [NONE_CHUNK; ANCHORS];
    let mut tail_span = [(0u32, 0u16); ANCHORS];

    let mut owner: [usize; LANES] = std::array::from_fn(|i| i);
    let mut state: [u32; LANES] = std::array::from_fn(|i| initial[i]);
    let mut lane_off = [0usize; LANES];
    let mut batch = [[0u16; QUANTUM]; LANES];

    let mut next_anchor = LANES;
    let mut complete = 0usize;
    let mut taken = 0usize;
    let mut total_emitted = 0usize;
    let mut ok = true;

    let act2 = &wb.act2;
    let act4 = &wb.act4;
    let act8 = &wb.act8;
    let act16 = &wb.act16;
    let act_long = &wb.act_long;
    let (s2, s3, s4, s8, s16) = (wb.s2, wb.s3, wb.s4, wb.s8, wb.s16);

    'outer: while complete < ANCHORS {
        // Phase 1 micro-wavefront: pure edge chasing (edges + L1-hot batch ONLY)
        for step in 0..QUANTUM {
            for lane in 0..LANES {
                let x = state[lane];
                batch[lane][step] = (x >> bits) as u16;
                let Some(&nx) = links.get((x & mask) as usize) else {
                    ok = false;
                    break 'outer;
                };
                state[lane] = nx;
            }
        }
        // Phase 2 micro-drain: spell one lane's batch at a time into its L1d-hot 2 KiB slab
        for lane in 0..LANES {
            let seg = owner[lane];
            if seg == ANCHORS {
                continue;
            }
            let done = (state[lane] >> bits) == stop;
            let len = if done {
                batch[lane]
                    .iter()
                    .position(|&x| x == stop as u16)
                    .unwrap_or(QUANTUM)
            } else {
                QUANTUM
            };
            taken += len;
            if taken > m || len == 0 {
                ok = false;
                break 'outer;
            }

            let slab = &mut arena.slabs[lane][..SLAB + 16];
            let mut o = lane_off[lane];
            for &raw_code in &batch[lane][..len] {
                let code = raw_code as usize;
                if code < 256 {
                    slab[o] = code as u8;
                    o += 1;
                } else if code < s2 {
                    slab[o..o + 2].copy_from_slice(&act2[code - 256].to_le_bytes());
                    o += 2;
                } else if code < s4 {
                    slab[o..o + 4].copy_from_slice(&act4[code - s2].to_le_bytes());
                    o += 3 + usize::from(code >= s3);
                } else if code < s8 {
                    let v = act8[code - s4];
                    slab[o..o + 8].copy_from_slice(&v.to_le_bytes());
                    o += (v >> 56) as usize;
                } else if code < s16 {
                    let v = act16[code - s8];
                    slab[o..o + 16].copy_from_slice(&v);
                    o += usize::from(v[15]);
                } else {
                    let act = act_long[code - s16];
                    let blen = act.base_len();
                    if o + blen + 1 < SLAB {
                        let loff = act.off as usize;
                        slab[o..o + blen].copy_from_slice(&spelling[loff..loff + blen]);
                        slab[o + blen] = act.byte();
                        o += blen + 1;
                        continue;
                    }
                    if !spill_long_unpermuted::<SLAB>(
                        slab,
                        &mut o,
                        seg,
                        code,
                        wb,
                        spelling,
                        stage,
                        &mut arena.next_chunk,
                        &mut head_chunk,
                        &mut tail_chunk,
                        &mut total_emitted,
                        n,
                    ) {
                        ok = false;
                        break 'outer;
                    }
                    continue;
                }
                if o >= SLAB {
                    if !flush_unpermuted::<SLAB>(
                        slab,
                        o,
                        seg,
                        stage,
                        &mut arena.next_chunk,
                        &mut head_chunk,
                        &mut tail_chunk,
                        &mut total_emitted,
                        n,
                    ) {
                        ok = false;
                        break 'outer;
                    }
                    o -= SLAB;
                }
            }
            lane_off[lane] = o;

            if done {
                let x = (state[lane] & mask) as usize;
                let offset = (x + m - root as usize) % m;
                let id = (offset * ANCHORS).div_ceil(m);
                if id >= ANCHORS || id * m / ANCHORS != offset {
                    ok = false;
                    break 'outer;
                }
                follower[seg] = id;
                if o > 0 {
                    if total_emitted + o > n {
                        ok = false;
                        break 'outer;
                    }
                    let t0 = arena.tails.len() as u32;
                    arena.tails.extend_from_slice(&slab[..o]);
                    tail_span[seg] = (t0, o as u16);
                    total_emitted += o;
                    lane_off[lane] = 0;
                }
                complete += 1;
                if next_anchor < ANCHORS {
                    owner[lane] = next_anchor;
                    state[lane] = initial[next_anchor];
                    next_anchor += 1;
                } else {
                    owner[lane] = ANCHORS;
                }
            }
        }
    }

    // Always restore sentinel-tagged edges
    for (a, e) in at.into_iter().zip(initial) {
        links[a] = e;
    }

    if !ok || taken != m || total_emitted != n {
        return None;
    }

    // Verify single full cycle across all ANCHORS
    let mut path = [0usize; ANCHORS];
    let mut visited = [false; ANCHORS];
    let mut cur = 0usize;
    for slot in &mut path {
        if cur >= ANCHORS || visited[cur] {
            return None;
        }
        visited[cur] = true;
        *slot = cur;
        cur = follower[cur];
    }
    if cur != 0 {
        return None;
    }

    #[cfg(diag)]
    let walk_ns = t_walk.elapsed().as_nanos() as u64;
    #[cfg(diag)]
    let t_rle = std::time::Instant::now();

    // Phase 3: Direct cycle-order 1-pass AVX2 RleStream + 64 KiB-tiled PCLMULQDQ CRC
    out.reserve(n + 64);
    let mut crc_pos = out.len();
    let mut crc_state = !0u32;
    let mut rle_st = rle::RleStream::new();

    for &seg in &path {
        let mut cid = head_chunk[seg];
        while cid != NONE_CHUNK {
            let c0 = cid as usize * SLAB;
            rle_st.feed(&stage[c0..c0 + SLAB], out, k);
            cid = arena.next_chunk[cid as usize];
            if out.len() - crc_pos >= CRC_TILE {
                crc_state = crc::update_with(crc_state, &out[crc_pos..], k);
                crc_pos = out.len();
            }
        }
        let (t0, tlen) = tail_span[seg];
        if tlen > 0 {
            let s0 = t0 as usize;
            rle_st.feed(&arena.tails[s0..s0 + usize::from(tlen)], out, k);
            if out.len() - crc_pos >= CRC_TILE {
                crc_state = crc::update_with(crc_state, &out[crc_pos..], k);
                crc_pos = out.len();
            }
        }
    }

    if let Err(err) = rle_st.finish() {
        return Some(Err(err));
    }
    if out.len() > crc_pos {
        crc_state = crc::update_with(crc_state, &out[crc_pos..], k);
    }

    #[cfg(diag)]
    let rle_crc_ns = t_rle.elapsed().as_nanos() as u64;
    #[cfg(diag)]
    super::config::record_diag_stages(0, 0, 0, walk_ns, rle_crc_ns);

    super::config::record_upw(m, arena.scratch_bytes());
    Some(Ok(!crc_state))
}

/// Hard-capped (`<= 128 KiB`) single-arena paged `WB_Flat` tour for `HYB` on small-`m` blocks
/// (`m <= M_CUT`). Spells fragments in exact cycle order through a 4 KiB L1-resident stack
/// buffer straight into 1-pass AVX2 `RleStream` + 64 KiB-tiled `crc::update_with` with ZERO
/// `stage` (`s.ll`) touches. Returns `None` on overflow/cap so caller falls through to `UPW_8`.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn run_hyb_bounded_tour(
    arena: &mut UpwArena,
    links: &mut [u32],
    root: u32,
    bits: u32,
    wb: &ActionTable,
    spelling: &[u8],
    n: usize,
    out: &mut Vec<u8>,
    k: Kernels,
) -> Option<Result<u32, ErrorKind>> {
    let m = links.len();
    if !(HYB_ANCHORS..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
        return None;
    }
    let stop = (u32::MAX >> bits).min(u16::MAX as u32);
    if wb.total > stop as usize || m > (1usize << bits) {
        return None;
    }

    #[cfg(diag)]
    let t_walk = std::time::Instant::now();

    arena.hyb_pool.clear();
    arena.hyb_next_page.clear();
    arena.hyb_page_len.clear();
    let max_u16 = HYB_MAX_PAGES * HYB_PAGE;
    if arena.hyb_pool.capacity() < max_u16 {
        arena
            .hyb_pool
            .reserve_exact(max_u16 - arena.hyb_pool.len());
    }

    let at: [usize; HYB_ANCHORS] =
        std::array::from_fn(|i| (root as usize + i * m / HYB_ANCHORS) % m);
    let initial: [u32; HYB_ANCHORS] = std::array::from_fn(|i| {
        let a = at[i];
        std::mem::replace(&mut links[a], (stop << bits) | a as u32)
    });

    const NO_PAGE: u16 = u16::MAX;
    let mask = (1u32 << bits) - 1;
    let mut follower = [HYB_ANCHORS; HYB_ANCHORS];
    let mut head_page = [NO_PAGE; HYB_ANCHORS];
    let mut tail_page = [NO_PAGE; HYB_ANCHORS];

    let mut owner: [usize; HYB_LANES] = std::array::from_fn(|i| i);
    let mut state: [u32; HYB_LANES] = std::array::from_fn(|i| initial[i]);
    let mut batch = [[0u16; HYB_QUANTUM]; HYB_LANES];
    let mut next_anchor = HYB_LANES;
    let mut complete = 0usize;
    let mut taken = 0usize;
    let mut ok = true;

    'route: while complete < HYB_ANCHORS {
        for step in 0..HYB_QUANTUM {
            for lane in 0..HYB_LANES {
                let x = state[lane];
                batch[lane][step] = (x >> bits) as u16;
                let Some(&nx) = links.get((x & mask) as usize) else {
                    ok = false;
                    break 'route;
                };
                state[lane] = nx;
            }
        }
        for lane in 0..HYB_LANES {
            let seg = owner[lane];
            if seg == HYB_ANCHORS {
                continue;
            }
            let done = (state[lane] >> bits) == stop;
            let len = if done {
                batch[lane]
                    .iter()
                    .position(|&x| x == stop as u16)
                    .unwrap_or(HYB_QUANTUM)
            } else {
                HYB_QUANTUM
            };
            taken += len;
            if taken > m || len == 0 {
                ok = false;
                break 'route;
            }
            let mut src = &batch[lane][..len];
            while !src.is_empty() {
                let tp = tail_page[seg];
                let need_new = tp == NO_PAGE || usize::from(arena.hyb_page_len[tp as usize]) == HYB_PAGE;
                let pid = if need_new {
                    let np = arena.hyb_next_page.len();
                    if np >= HYB_MAX_PAGES {
                        ok = false;
                        break 'route;
                    }
                    arena.hyb_next_page.push(NO_PAGE);
                    arena.hyb_page_len.push(0);
                    arena.hyb_pool.resize((np + 1) * HYB_PAGE, 0);
                    if head_page[seg] == NO_PAGE {
                        head_page[seg] = np as u16;
                    } else {
                        arena.hyb_next_page[tp as usize] = np as u16;
                    }
                    tail_page[seg] = np as u16;
                    np
                } else {
                    tp as usize
                };
                let cur_l = usize::from(arena.hyb_page_len[pid]);
                let take = src.len().min(HYB_PAGE - cur_l);
                let dst0 = pid * HYB_PAGE + cur_l;
                arena.hyb_pool[dst0..dst0 + take].copy_from_slice(&src[..take]);
                arena.hyb_page_len[pid] = (cur_l + take) as u8;
                src = &src[take..];
            }
            if done {
                let x = (state[lane] & mask) as usize;
                let offset = (x + m - root as usize) % m;
                let id = (offset * HYB_ANCHORS).div_ceil(m);
                if id >= HYB_ANCHORS || id * m / HYB_ANCHORS != offset {
                    ok = false;
                    break 'route;
                }
                follower[seg] = id;
                complete += 1;
                if next_anchor < HYB_ANCHORS {
                    owner[lane] = next_anchor;
                    state[lane] = initial[next_anchor];
                    next_anchor += 1;
                } else {
                    owner[lane] = HYB_ANCHORS;
                }
            }
        }
    }

    for (a, e) in at.into_iter().zip(initial) {
        links[a] = e;
    }

    if !ok || taken != m {
        return None;
    }

    let mut path = [0usize; HYB_ANCHORS];
    let mut visited = [false; HYB_ANCHORS];
    let mut cur = 0usize;
    for slot in &mut path {
        if cur >= HYB_ANCHORS || visited[cur] {
            return None;
        }
        visited[cur] = true;
        *slot = cur;
        cur = follower[cur];
    }
    if cur != 0 {
        return None;
    }

    // Phase 2+3: Spell fragments directly into a 4 KiB L1-hot stack buffer -> 1-pass AVX2 RleStream + tiled CRC
    const BUF: usize = 4096;
    let mut buf = [0u8; BUF + 16];
    let mut o = 0usize;
    let mut emitted_bwt = 0usize;
    let out_start = out.len();
    out.reserve(n + 64);
    let mut crc_pos = out_start;
    let mut crc_state = !0u32;
    let mut rle_st = rle::RleStream::new();

    let act2 = &wb.act2;
    let act4 = &wb.act4;
    let act8 = &wb.act8;
    let act16 = &wb.act16;
    let act_long = &wb.act_long;
    let (s2, s3, s4, s8, s16) = (wb.s2, wb.s3, wb.s4, wb.s8, wb.s16);

    for &seg in &path {
        let mut pid = head_page[seg];
        while pid != NO_PAGE {
            let p = pid as usize;
            let plen = usize::from(arena.hyb_page_len[p]);
            let base = p * HYB_PAGE;
            for &raw_code in &arena.hyb_pool[base..base + plen] {
                let code = raw_code as usize;
                let adv;
                if code < 256 {
                    buf[o] = code as u8;
                    adv = 1;
                } else if code < s2 {
                    buf[o..o + 2].copy_from_slice(&act2[code - 256].to_le_bytes());
                    adv = 2;
                } else if code < s4 {
                    buf[o..o + 4].copy_from_slice(&act4[code - s2].to_le_bytes());
                    adv = 3 + usize::from(code >= s3);
                } else if code < s8 {
                    let v = act8[code - s4];
                    buf[o..o + 8].copy_from_slice(&v.to_le_bytes());
                    adv = (v >> 56) as usize;
                } else if code < s16 {
                    let v = act16[code - s8];
                    buf[o..o + 16].copy_from_slice(&v);
                    adv = usize::from(v[15]);
                } else {
                    let act = act_long[code - s16];
                    let blen = act.base_len();
                    let wlen = blen + 1;
                    emitted_bwt += wlen;
                    if emitted_bwt > n {
                        out.truncate(out_start);
                        return None;
                    }
                    let loff = act.off as usize;
                    let mut word = &spelling[loff..loff + blen];
                    if o + wlen < BUF {
                        buf[o..o + blen].copy_from_slice(word);
                        buf[o + blen] = act.byte();
                        o += wlen;
                        continue;
                    }
                    if o > 0 {
                        rle_st.feed(&buf[..o], out, k);
                        o = 0;
                    }
                    if blen >= BUF {
                        rle_st.feed(word, out, k);
                        buf[0] = act.byte();
                        o = 1;
                    } else {
                        while !word.is_empty() {
                            let take = word.len().min(BUF - o);
                            buf[o..o + take].copy_from_slice(&word[..take]);
                            o += take;
                            word = &word[take..];
                            if o == BUF {
                                rle_st.feed(&buf[..BUF], out, k);
                                o = 0;
                            }
                        }
                        buf[o] = act.byte();
                        o += 1;
                    }
                    if out.len() - crc_pos >= CRC_TILE {
                        crc_state = crc::update_with(crc_state, &out[crc_pos..], k);
                        crc_pos = out.len();
                    }
                    continue;
                }
                o += adv;
                emitted_bwt += adv;
                if emitted_bwt > n {
                    out.truncate(out_start);
                    return None;
                }
                if o >= BUF {
                    rle_st.feed(&buf[..BUF], out, k);
                    let rem = o - BUF;
                    if rem > 0 {
                        buf.copy_within(BUF..o, 0);
                    }
                    o = rem;
                    if out.len() - crc_pos >= CRC_TILE {
                        crc_state = crc::update_with(crc_state, &out[crc_pos..], k);
                        crc_pos = out.len();
                    }
                }
            }
            pid = arena.hyb_next_page[p];
        }
    }
    if emitted_bwt != n {
        out.truncate(out_start);
        return None;
    }
    if o > 0 {
        rle_st.feed(&buf[..o], out, k);
    }
    if let Err(err) = rle_st.finish() {
        return Some(Err(err));
    }
    if out.len() > crc_pos {
        crc_state = crc::update_with(crc_state, &out[crc_pos..], k);
    }

    #[cfg(diag)]
    let total_ns = t_walk.elapsed().as_nanos() as u64;
    #[cfg(diag)]
    super::config::record_diag_stages(0, 0, 0, total_ns, 0);

    super::config::record_hyb_tour(m, arena.hyb_tour_bytes());
    Some(Ok(!crc_state))
}

/// Dispatch `UPW_4`, `UPW_8`, or `HYB` based on runtime arm configuration.
#[allow(clippy::too_many_arguments)]
pub(super) fn try_direct_rle(
    arm: u8,
    arena: &mut UpwArena,
    links: &mut [u32],
    eligible: bool,
    root: u32,
    bits: u32,
    wb: &ActionTable,
    spelling: &[u8],
    n: usize,
    stage: &mut Vec<u8>,
    out: &mut Vec<u8>,
    k: Kernels,
) -> Option<Result<u32, ErrorKind>> {
    if !eligible {
        return None;
    }
    let slab = super::config::upw_slab_bytes();
    let quantum = super::config::upw_quantum();
    match arm {
        super::config::ARM_UPW_4 => match (slab, quantum) {
            (4096, 32) => run_upw::<4, 16, 4096, 32>(arena, links, root, bits, wb, spelling, n, stage, out, k),
            (4096, _) => run_upw::<4, 16, 4096, 64>(arena, links, root, bits, wb, spelling, n, stage, out, k),
            (_, 32) => run_upw::<4, 16, 2048, 32>(arena, links, root, bits, wb, spelling, n, stage, out, k),
            _ => run_upw::<4, 16, 2048, 64>(arena, links, root, bits, wb, spelling, n, stage, out, k),
        },
        super::config::ARM_UPW_8 => match (slab, quantum) {
            (4096, 32) => run_upw::<8, 64, 4096, 32>(arena, links, root, bits, wb, spelling, n, stage, out, k),
            (4096, _) => run_upw::<8, 64, 4096, 64>(arena, links, root, bits, wb, spelling, n, stage, out, k),
            (_, 32) => run_upw::<8, 64, 2048, 32>(arena, links, root, bits, wb, spelling, n, stage, out, k),
            _ => run_upw::<8, 64, 2048, 64>(arena, links, root, bits, wb, spelling, n, stage, out, k),
        },
        super::config::ARM_HYB => {
            if links.len() <= super::config::hyb_m_cut() {
                if let Some(res) =
                    run_hyb_bounded_tour(arena, links, root, bits, wb, spelling, n, out, k)
                {
                    return Some(res);
                }
            }
            match (slab, quantum) {
                (4096, 32) => run_upw::<8, 64, 4096, 32>(arena, links, root, bits, wb, spelling, n, stage, out, k),
                (4096, _) => run_upw::<8, 64, 4096, 64>(arena, links, root, bits, wb, spelling, n, stage, out, k),
                (_, 32) => run_upw::<8, 64, 2048, 32>(arena, links, root, bits, wb, spelling, n, stage, out, k),
                _ => run_upw::<8, 64, 2048, 64>(arena, links, root, bits, wb, spelling, n, stage, out, k),
            }
        }
        _ => None,
    }
}
