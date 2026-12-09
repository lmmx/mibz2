//! Clean safe-Rust scalar comparator faithfully mirroring `src/cells.rs::induce_cells`
//! and `src/cells_owned.rs::write_owned` (with fallback for short-period / non-last-rule blocks).
//!
//! Provides exact step counters, separate build/induce/write timings, and optional
//! geometry snapshot capture after any specified logical cut counts.

use crate::bands::{InitialBands, GeometrySnapshot, MARK, SHIFT, SMALL};
use std::time::Instant;

const RULE_BASE: usize = 1 << 24;
const NIL: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, Default)]
pub struct ScalarStats {
    pub rr: usize,
    pub cuts: usize,
    pub period: usize,
    pub self_closures: usize,
    pub ties: usize,
    pub top_wins: usize,
    pub bot_wins: usize,
    pub loser_width_reads: u64,
    pub loser_slot_writes: u64,
    pub arena_words: u64,
    pub arena_bytes: u64,
    pub rules: u64,
    pub writer_arena_writes: u64,
    pub writer_commands: u64,
    pub writer_copied_bytes: u64,
    pub used_owned_writer: bool,
    pub build_ns: u64,
    pub induce_ns: u64,
    pub write_ns: u64,
}

#[derive(Clone, Debug)]
pub struct ScalarResult {
    pub stats: ScalarStats,
    pub snapshots: Vec<GeometrySnapshot>,
}

#[derive(Clone, Copy)]
struct TopSlot {
    prev: u32,
    width: u32,
    word: u64,
    other: u32,
}

#[derive(Clone, Copy)]
struct BotSlot {
    prev: u32,
    top: u32,
}

/// Run the safe-Rust scalar `induce_cells` + `write_owned` comparator.
///
/// If `capture_at_cuts` is `Some(targets)` (sorted ascending `(cuts, self_closures)`),
/// captures a `GeometrySnapshot` at each target point.
/// Always poisons `out` with `0xA5` before writing to catch any unwritten byte.
#[inline(never)]
pub fn run_scalar(
    bands: &InitialBands,
    budget: usize,
    out: &mut Vec<u8>,
    capture_at_cuts: Option<&[(usize, usize)]>,
) -> Result<ScalarResult, &'static str> {
    let t_build0 = Instant::now();
    let rr = bands.rr;
    if rr == 0 || rr - 1 > budget {
        return Err("floor");
    }

    // Slot 0 is unused sentinel (like PAD in cells.rs); bands occupy slots 1..=rr.
    let mut tops = Vec::with_capacity(rr + 1);
    tops.push(TopSlot {
        prev: 0,
        width: 0,
        word: 0,
        other: 0,
    });
    let mut bots = vec![BotSlot { prev: 0, top: 0 }; rr + 1];

    // Map band id -> bottom slot index (1..=rr)
    let mut band_to_bslot = vec![0u32; rr];
    for (bpos, &band_id) in bands.bot_order.iter().enumerate() {
        let bs = (bpos + 1) as u32;
        band_to_bslot[band_id as usize] = bs;
        bots[bs as usize] = BotSlot {
            prev: if bpos == 0 { 1 } else { bpos as u32 },
            top: band_id + 1,
        };
    }

    for id in 0..rr {
        let c = bands.bytes[id] as u64;
        let len_flags = if id as u32 == bands.mark_id {
            1 | MARK
        } else {
            1
        };
        let word = (len_flags as u64) | (c << 32);
        tops.push(TopSlot {
            prev: if id == 0 { 1 } else { id as u32 },
            width: bands.widths[id],
            word,
            other: band_to_bslot[id],
        });
    }

    // Arena: bytes 0..256 are single-byte literals, followed by W16 inline concatenations.
    let mut arena = Vec::with_capacity(256 + 16 * rr.min(budget));
    for b in 0..=255u8 {
        arena.push(b);
    }
    let mut rules: Vec<(u64, u64)> = Vec::with_capacity(rr.min(budget));

    let t_build1 = Instant::now();

    let mut stats = ScalarStats {
        rr,
        build_ns: (t_build1 - t_build0).as_nanos() as u64,
        ..ScalarStats::default()
    };

    let mut snapshots = Vec::new();
    let mut cap_idx = 0usize;
    let capture_targets = capture_at_cuts.unwrap_or(&[]);

    let snapshot_now = |cuts: usize,
                        self_closures: usize,
                        live_count: usize,
                        sa: u32,
                        sb: u32,
                        fa: u32,
                        fb: u32,
                        na: u32,
                        nb: u32,
                        bs: u32,
                        ts: u32,
                        ra: u32,
                        rb: u32,
                        aw: u64,
                        bw: u64,
                        in_fresh: bool,
                        tops: &[TopSlot],
                        bots: &[BotSlot]|
     -> GeometrySnapshot {
        // Walk top order right-to-left for exact `live_count` live bands, then reverse.
        let mut top_v = Vec::with_capacity(live_count);
        let mut cur = if in_fresh { sa } else { fa };
        for _ in 0..live_count {
            let (w, mark, prev) = if !in_fresh && cur == fa {
                (ra, (aw as u32 & MARK) != 0, na)
            } else if !in_fresh && cur == ts {
                (rb, (bw as u32 & MARK) != 0, tops[cur as usize].prev)
            } else {
                let s = tops[cur as usize];
                (s.width, (s.word as u32 & MARK) != 0, s.prev)
            };
            top_v.push((w, mark));
            cur = prev;
        }
        top_v.reverse();

        // Walk bottom order right-to-left for exact `live_count` live bands, then reverse.
        let mut bot_v = Vec::with_capacity(live_count);
        let mut cur_b = if in_fresh { sb } else { fb };
        for _ in 0..live_count {
            let (w, mark, prev) = if !in_fresh && cur_b == fb {
                (rb, (bw as u32 & MARK) != 0, nb)
            } else if !in_fresh && cur_b == bs {
                (ra, (aw as u32 & MARK) != 0, bots[cur_b as usize].prev)
            } else {
                let bslot = bots[cur_b as usize];
                let s = tops[bslot.top as usize];
                (s.width, (s.word as u32 & MARK) != 0, bslot.prev)
            };
            bot_v.push((w, mark));
            cur_b = prev;
        }
        bot_v.reverse();

        GeometrySnapshot {
            cuts,
            self_closures,
            top: top_v,
            bot: bot_v,
        }
    };

    let t_induce0 = Instant::now();
    let mut sa = rr as u32;
    let mut sb = rr as u32;
    let mut cells = 0usize;
    let mut live_count = rr;

    let root_word: u64 = 'fresh: loop {
        while cap_idx < capture_targets.len()
            && capture_targets[cap_idx] == (cells, stats.self_closures)
        {
            snapshots.push(snapshot_now(
                cells,
                stats.self_closures,
                live_count,
                sa,
                sb,
                sa,
                sb,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                true,
                &tops,
                &bots,
            ));
            cap_idx += 1;
        }

        let tslot = tops[sa as usize];
        let mut na = tslot.prev;
        let mut ra = tslot.width;
        let mut aw = tslot.word;
        let mut bs = tslot.other;

        let bslot = bots[sb as usize];
        let mut nb = bslot.prev;
        let mut ts = bslot.top;
        let btop = tops[ts as usize];
        let mut rb = btop.width;
        let mut bw = btop.word;
        let mut fa = sa;
        let mut fb = sb;

        stats.loser_width_reads += 1; // reading front pair width

        if bs == sb {
            stats.self_closures += 1;
            if (aw as u32 & MARK) != 0 {
                break 'fresh aw;
            }
            live_count -= 1;
            sa = na;
            sb = nb;
            continue 'fresh;
        }

        loop {
            if cells == budget {
                return Err("budget");
            }
            cells += 1;

            let la = (aw & 0xFFFF_FFFF) as u32;
            let lb = (bw & 0xFFFF_FFFF) as u32;
            let len = la.wrapping_add(lb);
            // MARK in bit 31 makes len > SMALL automatically.
            let cw = if len <= SMALL {
                let off = arena.len();
                let ao = (aw >> 32) as usize;
                let bo = (bw >> 32) as usize;
                arena.extend_from_within(ao..ao + la as usize);
                arena.extend_from_within(bo..bo + lb as usize);
                stats.arena_words += 1;
                stats.arena_bytes += len as u64;
                (len as u64) | ((off as u64) << 32)
            } else {
                let ridx = rules.len();
                rules.push((aw, bw));
                stats.rules += 1;
                (len as u64) | (((RULE_BASE + ridx) as u64) << 32)
            };

            if ra == rb {
                stats.ties += 1;
                stats.loser_slot_writes += 2;
                tops[ts as usize].width = ra;
                tops[ts as usize].word = cw;
                tops[ts as usize].other = bs;
                bots[bs as usize].top = ts;
                live_count -= 1;
                sa = na;
                sb = nb;
                continue 'fresh;
            } else if ra > rb {
                stats.top_wins += 1;
                stats.loser_slot_writes += 2;
                tops[ts as usize].width = rb;
                tops[ts as usize].word = cw;
                tops[ts as usize].other = bs;
                bots[fb as usize].prev = bots[bs as usize].prev;
                bots[bs as usize] = BotSlot { prev: fb, top: ts };
                bs = fb;
                ra -= rb;

                let s = nb;
                fb = s;
                let next_b = bots[s as usize];
                nb = next_b.prev;
                ts = next_b.top;
                let next_t = tops[ts as usize];
                rb = next_t.width;
                bw = next_t.word;
                stats.loser_width_reads += 1;
            } else {
                stats.bot_wins += 1;
                stats.loser_slot_writes += 2;
                bots[bs as usize].top = ts;
                tops[fa as usize].prev = tops[ts as usize].prev;
                tops[ts as usize] = TopSlot {
                    prev: fa,
                    width: ra,
                    word: cw,
                    other: bs,
                };
                ts = fa;
                rb -= ra;

                let s = na;
                fa = s;
                let next_t = tops[s as usize];
                na = next_t.prev;
                ra = next_t.width;
                aw = next_t.word;
                bs = next_t.other;
                stats.loser_width_reads += 1;
            }

            while cap_idx < capture_targets.len()
                && capture_targets[cap_idx] == (cells, stats.self_closures)
            {
                snapshots.push(snapshot_now(
                    cells,
                    stats.self_closures,
                    live_count,
                    sa,
                    sb,
                    fa,
                    fb,
                    na,
                    nb,
                    bs,
                    ts,
                    ra,
                    rb,
                    aw,
                    bw,
                    false,
                    &tops,
                    &bots,
                ));
                cap_idx += 1;
            }
        }
    };
    let t_induce1 = Instant::now();
    stats.cuts = cells;
    stats.induce_ns = (t_induce1 - t_induce0).as_nanos() as u64;

    let period = (root_word as u32 & !MARK) as usize;
    stats.period = period;
    if (root_word as u32 & MARK) == 0 || period == 0 || period > bands.n {
        return Err("invalid root word");
    }

    // Poison output buffer before writing so any unwritten byte is immediately caught.
    out.clear();
    out.resize(bands.n, 0xA5);

    let t_write0 = Instant::now();
    let root_id = (root_word >> 32) as usize;
    let nr = rules.len();
    if period == bands.n && nr > 0 && root_id == RULE_BASE + nr - 1 {
        stats.used_owned_writer = true;
        write_owned_safe(&arena, &rules, root_id, period, out, &mut stats);
    } else {
        stats.used_owned_writer = false;
        write_fallback_safe(&arena, &rules, root_word, period, bands.n, out, &mut stats);
    }
    let t_write1 = Instant::now();
    stats.write_ns = (t_write1 - t_write0).as_nanos() as u64;

    Ok(ScalarResult { stats, snapshots })
}

fn find_mark_offset(rules: &[(u64, u64)], mut w: usize) -> usize {
    let mut j = 0usize;
    while w >= RULE_BASE {
        let (a, b) = rules[w - RULE_BASE];
        if (a as u32 & MARK) != 0 {
            w = (a >> 32) as usize;
        } else {
            j += (a as u32 & !MARK) as usize;
            w = (b >> 32) as usize;
        }
    }
    j
}

#[inline(never)]
fn write_owned_safe(
    arena: &[u8],
    rules: &[(u64, u64)],
    root_id: usize,
    p: usize,
    out: &mut [u8],
    stats: &mut ScalarStats,
) {
    let nr = rules.len();
    let j = find_mark_offset(rules, root_id);
    let start = (j + SHIFT) % p;
    let mut pos = vec![NIL; nr];
    pos[nr - 1] = ((p - start) % p) as u32;

    let mut cmds: Vec<(u64, u32)> = Vec::new();
    let (mut na, mut nb) = (u64::MAX, u64::MAX);

    for idx in (0..nr).rev() {
        let (a, b) = rules[idx];
        let q = pos[idx];
        if (q as usize) < p {
            let mut right = q + (a as u32 & !MARK);
            if right as usize >= p {
                right -= p as u32;
            }
            for (w, later, d) in [(a, na, q), (b, nb, right)] {
                let r = (w >> 32) as usize;
                let len = (w as u32 & !MARK) as usize;
                if r < RULE_BASE {
                    out[d as usize..d as usize + len].copy_from_slice(&arena[r..r + len]);
                    stats.writer_arena_writes += 1;
                } else if w == later {
                    cmds.push((w, d));
                } else {
                    pos[r - RULE_BASE] = d;
                }
            }
        }
        (na, nb) = (a, b);
    }

    stats.writer_commands = cmds.len() as u64;
    for &(w, d) in cmds.iter().rev() {
        let src = pos[(w >> 32) as usize - RULE_BASE] as usize;
        let len = (w as u32 & !MARK) as usize;
        let dst = d as usize;
        out.copy_within(src..src + len, dst);
        stats.writer_copied_bytes += len as u64;
    }
}

fn write_fallback_safe(
    arena: &[u8],
    rules: &[(u64, u64)],
    root_word: u64,
    p: usize,
    n: usize,
    out: &mut [u8],
    stats: &mut ScalarStats,
) {
    let root_id = (root_word >> 32) as usize;
    if root_id < RULE_BASE {
        let b = arena[root_id];
        out.fill(b);
        stats.writer_arena_writes += 1;
        return;
    }
    let j = find_mark_offset(rules, root_id);
    let start = (j + SHIFT) % p;
    let nr = rules.len();
    let mut pos = vec![NIL; nr];
    let root_idx = root_id - RULE_BASE;
    pos[root_idx] = ((p - start) % p) as u32;

    // Sharing-safe single reverse scan over 0..=root_idx (handles arbitrary period <= n).
    let mut cmds: Vec<(u32, u32, u32)> = Vec::new();
    for idx in (0..=root_idx).rev() {
        let q = pos[idx];
        if (q as usize) < p {
            let (a, b) = rules[idx];
            let mut right = q + (a as u32 & !MARK);
            if right as usize >= p {
                right -= p as u32;
            }
            for (w, d) in [(a, q), (b, right)] {
                let r = (w >> 32) as usize;
                let len = (w as u32 & !MARK) as usize;
                if r < RULE_BASE {
                    out[d as usize..d as usize + len].copy_from_slice(&arena[r..r + len]);
                    stats.writer_arena_writes += 1;
                } else {
                    let cidx = r - RULE_BASE;
                    if pos[cidx] == NIL {
                        pos[cidx] = d;
                    } else {
                        cmds.push((cidx as u32, d, len as u32));
                    }
                }
            }
        }
    }
    stats.writer_commands = cmds.len() as u64;
    for &(cidx, d, len) in cmds.iter().rev() {
        let src = pos[cidx as usize] as usize;
        let dst = d as usize;
        let len = len as usize;
        out.copy_within(src..src + len, dst);
        stats.writer_copied_bytes += len as u64;
    }
    // Tile short period `p` to fill `n` bytes (matches `write_cells`).
    let mut filled = p;
    while filled < n {
        let take = (n - filled).min(filled);
        out.copy_within(0..take, filled);
        filled += take;
    }
}
