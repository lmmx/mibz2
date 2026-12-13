//! One-turn winner-phase prototype with 3-ary tag-chain `(L, core, R)` representation,
//! compact 16-byte binary + lockstep `third` side-table storage, deferred front-pop W16
//! inlining, cross-linked slots eliminating tie splits/joins, and dedicated single-reverse-scan
//! 3-ary sharing-aware writer (plus binary-DAG, no-W16, and Claude 02:12 Q1 n-ary phase-record
//! ablations).
//!
//! Zero full rotations: each winner phase locates the exact stopping band via one
//! boundary lookup (`split_suffix_by_strict_width`), stops strictly before `MARK`, ties,
//! and self, splices the eligible suffix in its existing order immediately after the
//! winner, and stores the common winner word ONCE on the spliced range.

use crate::bands::{GeometrySnapshot, InitialBands, MARK, SHIFT, SMALL};
use crate::treap::{LocatorStats, OrderTree, TagSide, NONE};
use std::time::Instant;

const RULE_BASE: usize = 1 << 24;
const NIL: u32 = u32::MAX;
/// Bit 30 of `c0`'s low 32-bit length/flags word marks a 3-ary `(L, core, R)` node whose
/// third child `R` lives in the lockstep sequential `third: Vec<u64>` side-table.
/// Keeps the main `nodes: Vec<(u64, u64)>` array at 16 bytes/node (identical to `write_owned`).
const HAS_C2: u32 = 1 << 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagMode {
    /// Compact 16B+side 3-ary `(L, C, R)` DAG + deferred front-pop W16 inlining + 3-ary writer.
    TernaryW16,
    /// Compact 16B+side 3-ary `(L, C, R)` DAG WITHOUT W16 inlining (pure tag-chain ablation).
    TernaryNoW16,
    /// Binary-only 16B DAG (`(L, C)` then `((L, C), R)`) + deferred front-pop W16 inlining.
    BinaryW16,
    /// Claude 02:12 Q1 n-ary phase-record `⟨U; V_1..V_k⟩` (one winner stored per phase +
    /// per-loser 8B entries + O(1)-dispatch n-ary sharing-aware one-scan writer).
    NaryPhaseRecord,
}

impl TagMode {
    pub fn name(self) -> &'static str {
        match self {
            TagMode::TernaryW16 => "ternary_w16",
            TagMode::TernaryNoW16 => "ternary_now16",
            TagMode::BinaryW16 => "binary_w16",
            TagMode::NaryPhaseRecord => "nary_record",
        }
    }

    #[inline]
    fn use_w16(self) -> bool {
        matches!(
            self,
            TagMode::TernaryW16 | TagMode::BinaryW16 | TagMode::NaryPhaseRecord
        )
    }

    #[inline]
    fn use_ternary(self) -> bool {
        matches!(self, TagMode::TernaryW16 | TagMode::TernaryNoW16)
    }
}

/// For `TagMode::NaryPhaseRecord`: one phase record `⟨U; V_0..V_{k-1}⟩` (Claude 02:12 Q1).
#[derive(Clone, Copy, Debug)]
struct PhaseRec {
    winner: u64,
    side: TagSide,
    base_tidx: u32,
    start: u32,
    count: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PhaseStats {
    pub rr: usize,
    pub cuts: usize,
    pub period: usize,
    pub phases_total: u64,
    pub phases_k1: u64,
    pub phases_kge2: u64,
    pub phases_kge8: u64,
    pub phases_kge64: u64,
    pub max_phase_k: u64,
    pub cuts_in_kge2_phases: u64,
    pub mark_scalar_cuts: u64,
    pub ties: u64,
    pub self_closures: u64,
    pub top_phases: u64,
    pub bot_phases: u64,
    // Representation counts
    pub dag_binary_nodes: u64,
    pub dag_ternary_nodes: u64,
    pub dag_tag_concat_nodes: u64,
    pub front_mat_none: u64,
    pub front_mat_one_side: u64,
    pub front_mat_both_sides: u64,
    pub arena_words: u64,
    pub arena_bytes: u64,
    // N-ary phase record specific counts
    pub nary_phase_records: u64,
    pub nary_loser_entries: u64,
    // Writer counts
    pub writer_visited_nodes: u64,
    pub writer_arena_writes: u64,
    pub writer_commands: u64,
    pub writer_copied_bytes: u64,
    // Locator stats summed over both trees
    pub top_loc: LocatorStats,
    pub bot_loc: LocatorStats,
    // Timings
    pub build_ns: u64,
    pub induce_ns: u64,
    pub write_ns: u64,
}

#[derive(Clone, Debug)]
pub struct PhaseResult {
    pub stats: PhaseStats,
    pub snapshots: Vec<GeometrySnapshot>,
}

struct DagBuilder {
    mode: TagMode,
    arena: Vec<u8>,
    /// 16-byte entries `(c0, c1)`. For a 3-ary node, bit 30 (`HAS_C2`) is set on `c0` and
    /// its third child `c2` is appended sequentially to `third`.
    nodes: Vec<(u64, u64)>,
    third: Vec<u64>,
    // Used only in `NaryPhaseRecord`:
    node_tidx: Vec<u32>,
    next_tidx: u32,
    phase_recs: Vec<PhaseRec>,
    phase_losers: Vec<u64>,
    // Counters:
    binary_nodes: u64,
    ternary_nodes: u64,
    tag_concat_nodes: u64,
    arena_words: u64,
    arena_bytes: u64,
}

impl DagBuilder {
    fn new(mode: TagMode, rr: usize, budget: usize) -> Self {
        let mut arena = Vec::with_capacity(if mode.use_w16() {
            256 + 8 * rr.min(budget)
        } else {
            256
        });
        for b in 0..=255u8 {
            arena.push(b);
        }
        Self {
            mode,
            arena,
            nodes: Vec::with_capacity(rr.min(budget)),
            third: Vec::new(),
            node_tidx: if mode == TagMode::NaryPhaseRecord {
                Vec::with_capacity(rr.min(budget))
            } else {
                Vec::new()
            },
            next_tidx: 0,
            phase_recs: Vec::new(),
            phase_losers: Vec::new(),
            binary_nodes: 0,
            ternary_nodes: 0,
            tag_concat_nodes: 0,
            arena_words: 0,
            arena_bytes: 0,
        }
    }

    #[inline]
    fn compose2(&mut self, a: u64, b: u64, is_tag_concat: bool) -> u64 {
        let la = (a & 0xFFFF_FFFF) as u32;
        let lb = (b & 0xFFFF_FFFF) as u32;
        let len = la.wrapping_add(lb);
        if self.mode.use_w16() && len <= SMALL {
            let ao = (a >> 32) as usize;
            let bo = (b >> 32) as usize;
            if ao < RULE_BASE && bo < RULE_BASE {
                let off = self.arena.len();
                self.arena.extend_from_within(ao..ao + la as usize);
                self.arena.extend_from_within(bo..bo + lb as usize);
                self.arena_words += 1;
                self.arena_bytes += len as u64;
                return (len as u64) | ((off as u64) << 32);
            }
        }
        let tidx = self.next_tidx as usize;
        self.next_tidx += 1;
        self.nodes.push((a, b));
        if self.mode == TagMode::NaryPhaseRecord {
            self.node_tidx.push(tidx as u32);
        }
        self.binary_nodes += 1;
        if is_tag_concat {
            self.tag_concat_nodes += 1;
        }
        (len as u64) | (((RULE_BASE + tidx) as u64) << 32)
    }

    #[inline]
    fn compose3(&mut self, l: u64, c: u64, r: u64) -> u64 {
        let ll = (l & 0xFFFF_FFFF) as u32;
        let lc = (c & 0xFFFF_FFFF) as u32;
        let lr = (r & 0xFFFF_FFFF) as u32;
        let len = ll.wrapping_add(lc).wrapping_add(lr);
        if self.mode.use_w16() && len <= SMALL {
            let lo = (l >> 32) as usize;
            let co = (c >> 32) as usize;
            let ro = (r >> 32) as usize;
            if lo < RULE_BASE && co < RULE_BASE && ro < RULE_BASE {
                let off = self.arena.len();
                self.arena.extend_from_within(lo..lo + ll as usize);
                self.arena.extend_from_within(co..co + lc as usize);
                self.arena.extend_from_within(ro..ro + lr as usize);
                self.arena_words += 1;
                self.arena_bytes += len as u64;
                return (len as u64) | ((off as u64) << 32);
            }
        }
        if self.mode.use_ternary() {
            debug_assert!((l as u32 & HAS_C2) == 0);
            let tidx = self.next_tidx as usize;
            self.next_tidx += 1;
            self.nodes.push((l | (HAS_C2 as u64), c));
            self.third.push(r);
            self.ternary_nodes += 1;
            (len as u64) | (((RULE_BASE + tidx) as u64) << 32)
        } else {
            let lc_word = self.compose2(l, c, false);
            self.compose2(lc_word, r, false)
        }
    }
}

/// Assemble `(left_tag, core[t_slot], right_tag)` assuming BOTH `t_slot`'s path in `top`
/// and `b_slot`'s path in `bot` have already been pushed down.
#[inline]
fn assemble_pushed(
    t_slot: u32,
    b_slot: u32,
    top: &mut OrderTree,
    bot: &mut OrderTree,
    core: &mut [u64],
    dag: &mut DagBuilder,
    stats: &mut PhaseStats,
) -> u64 {
    let l = bot.take_own_tag(b_slot);
    let r = top.take_own_tag(t_slot);
    let c = core[t_slot as usize];
    let w = match (l, r) {
        (0, 0) => {
            stats.front_mat_none += 1;
            c
        }
        (l, 0) => {
            stats.front_mat_one_side += 1;
            dag.compose2(l, c, false)
        }
        (0, r) => {
            stats.front_mat_one_side += 1;
            dag.compose2(c, r, false)
        }
        (l, r) => {
            stats.front_mat_both_sides += 1;
            dag.compose3(l, c, r)
        }
    };
    core[t_slot as usize] = w;
    w
}

/// Run the one-turn winner-phase prototype in the requested `TagMode`.
///
/// Always poisons `out` with `0xA5` before writing.
#[inline(never)]
pub fn run_phase_tag(
    bands: &InitialBands,
    budget: usize,
    mode: TagMode,
    out: &mut Vec<u8>,
    record_snapshots: bool,
) -> Result<PhaseResult, &'static str> {
    let t_build0 = Instant::now();
    let rr = bands.rr;
    if rr == 0 || rr - 1 > budget {
        return Err("floor");
    }

    let top_order: Vec<u32> = (0..rr as u32).collect();
    let mut top = OrderTree::build_from_order(
        TagSide::Right,
        rr,
        &top_order,
        &bands.widths,
        bands.mark_id,
        0x1111_2222_3333_4444,
    );
    let mut bot = OrderTree::build_from_order(
        TagSide::Left,
        rr,
        &bands.bot_order,
        &bands.widths,
        bands.mark_id,
        0x5555_6666_7777_8888,
    );

    let mut core = Vec::with_capacity(rr);
    for id in 0..rr {
        let c = bands.bytes[id] as u64;
        let lf = if id as u32 == bands.mark_id {
            1 | MARK
        } else {
            1
        };
        core.push((lf as u64) | (c << 32));
    }

    let mut dag = DagBuilder::new(mode, rr, budget);
    let mut mark_top = bands.mark_id;
    let mut mark_bot = bands.mark_id;
    let mut nary_ids_buf: Vec<u32> = Vec::new();
    let t_build1 = Instant::now();

    let mut stats = PhaseStats {
        rr,
        build_ns: (t_build1 - t_build0).as_nanos() as u64,
        ..PhaseStats::default()
    };
    let mut snapshots = Vec::new();

    let t_induce0 = Instant::now();
    let mut cells = 0usize;

    let root_word: u64 = loop {
        if record_snapshots {
            snapshots.push(GeometrySnapshot {
                cuts: cells,
                self_closures: stats.self_closures as usize,
                top: top.snapshot_order(),
                bot: bot.snapshot_order(),
            });
        }

        // Finding the two rightmost bands simultaneously pushes down both right spines!
        let ta = {
            let mut cmp = |x: u64, y: u64| dag.compose2(x, y, true);
            top.rightmost_push(&mut cmp)
        };
        let bb = {
            let mut cmp = |x: u64, y: u64| dag.compose2(x, y, true);
            bot.rightmost_push(&mut cmp)
        };
        let ba = top.other(ta);
        let tb = bot.other(bb);

        // 1. Self-closure: same band is rightmost in both orders (`ba == bb`, `tb == ta`).
        if ba == bb {
            stats.self_closures += 1;
            if ta == mark_top {
                // Both spines already pushed!
                let w = assemble_pushed(ta, bb, &mut top, &mut bot, &mut core, &mut dag, &mut stats);
                break w;
            }
            top.detach_pushed_rightmost(ta);
            bot.detach_pushed_rightmost(bb);
            continue;
        }

        let wa = top.node_width(ta);
        let wb = bot.node_width(bb);
        debug_assert_eq!(wa, bot.node_width(ba));
        debug_assert_eq!(wb, top.node_width(tb));

        // 2. Tie (`wa == wb`): ZERO splits and ZERO joins!
        //    Detach `ta` from `top` and `bb` from `bot`; merged band lives in-place at `(tb, ba)`.
        if wa == wb {
            if cells == budget {
                return Err("budget");
            }
            cells += 1;
            stats.ties += 1;

            // `ta` in top and `bb` in bot are already pushed; push ONLY `ba` in bot and `tb` in top!
            {
                let mut cmp = |x: u64, y: u64| dag.compose2(x, y, true);
                bot.push_path(ba, &mut cmp);
            }
            {
                let mut cmp = |x: u64, y: u64| dag.compose2(x, y, true);
                top.push_path(tb, &mut cmp);
            }
            let aw = assemble_pushed(ta, ba, &mut top, &mut bot, &mut core, &mut dag, &mut stats);
            let bw = assemble_pushed(tb, bb, &mut top, &mut bot, &mut core, &mut dag, &mut stats);
            let cw = dag.compose2(aw, bw, false);
            let new_mark = ta == mark_top || tb == mark_top;

            top.detach_pushed_rightmost(ta);
            bot.detach_pushed_rightmost(bb);

            // Relink `(tb, ba)` in-place: zero tree splits, zero tree joins!
            top.set_other(tb, ba);
            bot.set_other(ba, tb);
            core[tb as usize] = cw;
            if new_mark {
                mark_top = tb;
                mark_bot = ba;
                top.set_node_mark(tb, true);
                bot.set_node_mark(ba, true);
            }
            continue;
        }

        // 3. Top wins (`wa > wb`): winner `(ta, ba)` beats a one-turn suffix of `bot`.
        if wa > wb {
            debug_assert_ne!(ta, mark_top);

            // Fast scalar mark barrier: rightmost loser `bb` IS the marked band.
            if bb == mark_bot {
                if cells == budget {
                    return Err("budget");
                }
                cells += 1;
                stats.mark_scalar_cuts += 1;

                // Push `ba` in bot and `tb` in top (`ta` in top and `bb` in bot already pushed).
                {
                    let mut cmp = |x: u64, y: u64| dag.compose2(x, y, true);
                    bot.push_path(ba, &mut cmp);
                }
                {
                    let mut cmp = |x: u64, y: u64| dag.compose2(x, y, true);
                    top.push_path(tb, &mut cmp);
                }
                let aw = assemble_pushed(ta, ba, &mut top, &mut bot, &mut core, &mut dag, &mut stats);
                let bw = assemble_pushed(tb, bb, &mut top, &mut bot, &mut core, &mut dag, &mut stats);
                core[tb as usize] = dag.compose2(aw, bw, false);

                bot.detach_pushed_rightmost(bb);
                let mut cmp = |x: u64, y: u64| dag.compose2(x, y, true);
                let (bl, a_node, br) = bot.split_at_node(ba, &mut cmp);
                bot.reset_single(bb, wb, true);
                let t1 = bot.join(bl, a_node, &mut cmp);
                let t2 = bot.join(t1, bb, &mut cmp);
                bot.root = bot.join(t2, br, &mut cmp);

                top.sub_node_width(ta, wb);
                bot.sub_node_width(ba, wb);
                continue;
            }

            // Split `bot` at `ba` FIRST — this pushes `ba`'s path in `bot` for free!
            let (before_a, a_node, after_a) = {
                let mut cmp = |x: u64, y: u64| dag.compose2(x, y, true);
                bot.split_at_node(ba, &mut cmp)
            };
            // Both `ta` in top and `ba` in bot are now pushed: zero extra push_path!
            let aw = assemble_pushed(ta, ba, &mut top, &mut bot, &mut core, &mut dag, &mut stats);

            let (up_to_mark, eligible, stay_right, suffix) = {
                let mut cmp = |x: u64, y: u64| dag.compose2(x, y, true);
                let (up_to_mark, eligible) = if bot.has_mark(after_a) {
                    let (m_left, m_node, m_right) = bot.split_at_node(mark_bot, &mut cmp);
                    let up_to_m = bot.join(m_left, m_node, &mut cmp);
                    (up_to_m, m_right)
                } else {
                    (NONE, after_a)
                };
                let (stay_right, suffix) =
                    bot.split_suffix_by_strict_width(eligible, wa, &mut cmp);
                (up_to_mark, eligible, stay_right, suffix)
            };
            let _ = eligible;

            let k = bot.sub_count(suffix) as usize;
            let sum_w = bot.sub_width(suffix);
            debug_assert!(k >= 1 && sum_w < wa);

            if cells + k > budget {
                return Err("budget");
            }
            cells += k;

            stats.phases_total += 1;
            stats.top_phases += 1;
            if k == 1 {
                stats.phases_k1 += 1;
            } else {
                stats.phases_kge2 += 1;
                stats.cuts_in_kge2_phases += k as u64;
                if k >= 8 {
                    stats.phases_kge8 += 1;
                }
                if k >= 64 {
                    stats.phases_kge64 += 1;
                }
            }
            if (k as u64) > stats.max_phase_k {
                stats.max_phase_k = k as u64;
            }

            if mode == TagMode::NaryPhaseRecord {
                apply_nary_phase(
                    TagSide::Left,
                    aw,
                    suffix,
                    &mut top,
                    &mut bot,
                    &mut core,
                    &mut dag,
                    &mut nary_ids_buf,
                );
            } else {
                let mut cmp = |x: u64, y: u64| dag.compose2(x, y, true);
                bot.apply_tag(suffix, aw, &mut cmp);
            }

            // Order-preserving splice immediately after `ba`:
            // before_a | ba | suffix | up_to_mark | stay_right
            let mut cmp2 = |x: u64, y: u64| dag.compose2(x, y, true);
            let t1 = bot.join(before_a, a_node, &mut cmp2);
            let t2 = bot.join(t1, suffix, &mut cmp2);
            let t3 = bot.join(t2, up_to_mark, &mut cmp2);
            bot.root = bot.join(t3, stay_right, &mut cmp2);

            top.sub_node_width(ta, sum_w);
            bot.sub_node_width(ba, sum_w);
            continue;
        }

        // 4. Bottom wins (`wb > wa`): mirror image — winner `(tb, bb)` beats a suffix of `top`.
        debug_assert_ne!(bb, mark_bot);

        if ta == mark_top {
            if cells == budget {
                return Err("budget");
            }
            cells += 1;
            stats.mark_scalar_cuts += 1;

            {
                let mut cmp = |x: u64, y: u64| dag.compose2(x, y, true);
                top.push_path(tb, &mut cmp);
            }
            {
                let mut cmp = |x: u64, y: u64| dag.compose2(x, y, true);
                bot.push_path(ba, &mut cmp);
            }
            let bw = assemble_pushed(tb, bb, &mut top, &mut bot, &mut core, &mut dag, &mut stats);
            let aw = assemble_pushed(ta, ba, &mut top, &mut bot, &mut core, &mut dag, &mut stats);
            core[ta as usize] = dag.compose2(aw, bw, false);

            top.detach_pushed_rightmost(ta);
            let mut cmp = |x: u64, y: u64| dag.compose2(x, y, true);
            let (tl, b_node, tr) = top.split_at_node(tb, &mut cmp);
            top.reset_single(ta, wa, true);
            let t1 = top.join(tl, b_node, &mut cmp);
            let t2 = top.join(t1, ta, &mut cmp);
            top.root = top.join(t2, tr, &mut cmp);

            top.sub_node_width(tb, wa);
            bot.sub_node_width(bb, wa);
            continue;
        }

        let (before_b, b_node, after_b) = {
            let mut cmp = |x: u64, y: u64| dag.compose2(x, y, true);
            top.split_at_node(tb, &mut cmp)
        };
        let bw = assemble_pushed(tb, bb, &mut top, &mut bot, &mut core, &mut dag, &mut stats);

        let (up_to_mark, stay_right, suffix) = {
            let mut cmp = |x: u64, y: u64| dag.compose2(x, y, true);
            let (up_to_mark, eligible) = if top.has_mark(after_b) {
                let (m_left, m_node, m_right) = top.split_at_node(mark_top, &mut cmp);
                let up_to_m = top.join(m_left, m_node, &mut cmp);
                (up_to_m, m_right)
            } else {
                (NONE, after_b)
            };
            let (stay_right, suffix) = top.split_suffix_by_strict_width(eligible, wb, &mut cmp);
            (up_to_mark, stay_right, suffix)
        };

        let k = top.sub_count(suffix) as usize;
        let sum_w = top.sub_width(suffix);
        debug_assert!(k >= 1 && sum_w < wb);

        if cells + k > budget {
            return Err("budget");
        }
        cells += k;

        stats.phases_total += 1;
        stats.bot_phases += 1;
        if k == 1 {
            stats.phases_k1 += 1;
        } else {
            stats.phases_kge2 += 1;
            stats.cuts_in_kge2_phases += k as u64;
            if k >= 8 {
                stats.phases_kge8 += 1;
            }
            if k >= 64 {
                stats.phases_kge64 += 1;
            }
        }
        if (k as u64) > stats.max_phase_k {
            stats.max_phase_k = k as u64;
        }

        if mode == TagMode::NaryPhaseRecord {
            apply_nary_phase(
                TagSide::Right,
                bw,
                suffix,
                &mut top,
                &mut bot,
                &mut core,
                &mut dag,
                &mut nary_ids_buf,
            );
        } else {
            let mut cmp = |x: u64, y: u64| dag.compose2(x, y, true);
            top.apply_tag(suffix, bw, &mut cmp);
        }

        // Order-preserving splice immediately after `tb`:
        // before_b | tb | suffix | up_to_mark | stay_right
        let mut cmp2 = |x: u64, y: u64| dag.compose2(x, y, true);
        let t1 = top.join(before_b, b_node, &mut cmp2);
        let t2 = top.join(t1, suffix, &mut cmp2);
        let t3 = top.join(t2, up_to_mark, &mut cmp2);
        top.root = top.join(t3, stay_right, &mut cmp2);

        top.sub_node_width(tb, sum_w);
        bot.sub_node_width(bb, sum_w);
    };

    let t_induce1 = Instant::now();
    stats.cuts = cells;
    stats.induce_ns = (t_induce1 - t_induce0).as_nanos() as u64;
    stats.dag_binary_nodes = dag.binary_nodes;
    stats.dag_ternary_nodes = dag.ternary_nodes;
    stats.dag_tag_concat_nodes = dag.tag_concat_nodes;
    stats.arena_words = dag.arena_words;
    stats.arena_bytes = dag.arena_bytes;
    stats.nary_phase_records = dag.phase_recs.len() as u64;
    stats.nary_loser_entries = dag.phase_losers.len() as u64;
    stats.top_loc = top.stats;
    stats.bot_loc = bot.stats;

    let period = (root_word as u32 & !MARK) as usize;
    stats.period = period;
    if (root_word as u32 & MARK) == 0 || period == 0 || period > bands.n {
        return Err("invalid root word");
    }

    // Poison output buffer before writing so any unwritten byte is caught immediately.
    out.clear();
    out.resize(bands.n, 0xA5);

    let t_write0 = Instant::now();
    if mode == TagMode::NaryPhaseRecord {
        write_nary_shared(&dag, root_word, period, bands.n, out, &mut stats);
    } else {
        write_3ary_shared(&dag, root_word, period, bands.n, out, &mut stats);
    }
    let t_write1 = Instant::now();
    stats.write_ns = (t_write1 - t_write0).as_nanos() as u64;

    Ok(PhaseResult { stats, snapshots })
}

#[allow(clippy::too_many_arguments)]
fn apply_nary_phase(
    side: TagSide,
    winner_word: u64,
    suffix: u32,
    top: &mut OrderTree,
    bot: &mut OrderTree,
    core: &mut [u64],
    dag: &mut DagBuilder,
    ids_buf: &mut Vec<u32>,
) {
    match side {
        TagSide::Left => bot.collect_inorder_ids(suffix, ids_buf),
        TagSide::Right => top.collect_inorder_ids(suffix, ids_buf),
    }
    let k = ids_buf.len();
    if k == 1 {
        let slot = ids_buf[0];
        let t_slot = match side {
            TagSide::Left => bot.other(slot),
            TagSide::Right => slot,
        };
        let v = core[t_slot as usize];
        core[t_slot as usize] = match side {
            TagSide::Left => dag.compose2(winner_word, v, false),
            TagSide::Right => dag.compose2(v, winner_word, false),
        };
        return;
    }

    let base_tidx = dag.next_tidx;
    let start = dag.phase_losers.len() as u32;
    let wlen = (winner_word & 0xFFFF_FFFF) as u32;
    let wid = (winner_word >> 32) as usize;
    let mut emitted_in_phase = 0u32;

    for &slot in ids_buf.iter() {
        let t_slot = match side {
            TagSide::Left => bot.other(slot),
            TagSide::Right => slot,
        };
        let v = core[t_slot as usize];
        let vlen = (v & 0xFFFF_FFFF) as u32;
        let vid = (v >> 32) as usize;
        let total = wlen.wrapping_add(vlen);
        if dag.mode.use_w16() && total <= SMALL && wid < RULE_BASE && vid < RULE_BASE {
            let off = dag.arena.len();
            match side {
                TagSide::Left => {
                    dag.arena.extend_from_within(wid..wid + wlen as usize);
                    dag.arena.extend_from_within(vid..vid + vlen as usize);
                }
                TagSide::Right => {
                    dag.arena.extend_from_within(vid..vid + vlen as usize);
                    dag.arena.extend_from_within(wid..wid + wlen as usize);
                }
            }
            dag.arena_words += 1;
            dag.arena_bytes += total as u64;
            core[t_slot as usize] = (total as u64) | ((off as u64) << 32);
        } else {
            let tidx = dag.next_tidx as usize;
            dag.next_tidx += 1;
            dag.phase_losers.push(v);
            emitted_in_phase += 1;
            core[t_slot as usize] = (total as u64) | (((RULE_BASE + tidx) as u64) << 32);
        }
    }
    if emitted_in_phase > 0 {
        dag.phase_recs.push(PhaseRec {
            winner: winner_word,
            side,
            base_tidx,
            start,
            count: emitted_in_phase,
        });
    }
}

/// Compact 16-byte + lockstep `third` single-reverse-scan 3-ary sharing-aware writer
/// with an L1d-resident `claimed` bitset (`nr/8` bytes, ~3.5–9 KiB) so `pos[cidx]` is
/// NEVER read randomly during the reverse scan (only blind-stored on first claim).
#[inline(never)]
fn write_3ary_shared(
    dag: &DagBuilder,
    root_word: u64,
    p: usize,
    n: usize,
    out: &mut [u8],
    stats: &mut PhaseStats,
) {
    let root_id = (root_word >> 32) as usize;
    if root_id < RULE_BASE {
        out.fill(dag.arena[root_id]);
        stats.writer_arena_writes += 1;
        return;
    }

    // 1. Find marked byte offset `j` (every marked node is binary since phases stop before MARK).
    let mut w = root_id;
    let mut j = 0usize;
    while w >= RULE_BASE {
        let (raw0, c1) = dag.nodes[w - RULE_BASE];
        debug_assert!((raw0 as u32 & HAS_C2) == 0);
        if (raw0 as u32 & MARK) != 0 {
            w = (raw0 >> 32) as usize;
        } else {
            j += (raw0 as u32 & !MARK) as usize;
            w = (c1 >> 32) as usize;
        }
    }
    let start = (j + SHIFT) % p;
    let root_idx = root_id - RULE_BASE;

    let mut pos = vec![NIL; root_idx + 1];
    let mut claimed = vec![0u64; (root_idx + 64) / 64];
    pos[root_idx] = ((p - start) % p) as u32;
    claimed[root_idx >> 6] |= 1u64 << (root_idx & 63);

    let mut cmds: Vec<(u32, u32, u32)> = Vec::with_capacity(root_idx / 2 + 16);
    let arena = &dag.arena;
    let nodes = &dag.nodes;
    let third = &dag.third;
    let p32 = p as u32;

    // Position `t_cur` at the number of ternary nodes in `0..=root_idx`.
    let mut t_cur = third.len();
    for idx in (root_idx + 1)..nodes.len() {
        if (nodes[idx].0 as u32 & HAS_C2) != 0 {
            t_cur -= 1;
        }
    }

    // 2. Single reverse scan with L1-resident bitset first-claim ownership + deferred copies.
    for idx in (0..=root_idx).rev() {
        let (raw0, c1) = nodes[idx];
        let has_c2 = (raw0 as u32 & HAS_C2) != 0;
        let c2 = if has_c2 {
            t_cur -= 1;
            third[t_cur]
        } else {
            0
        };
        let q = pos[idx];
        if q >= p32 {
            continue;
        }
        stats.writer_visited_nodes += 1;
        let c0 = raw0 & !(HAS_C2 as u64);
        let mut d = q;

        let count = if has_c2 { 3 } else { 2 };
        let children = [c0, c1, c2];
        for &child in &children[..count] {
            let clen = (child as u32) & !MARK;
            let cid = (child >> 32) as usize;
            if cid < RULE_BASE {
                let du = d as usize;
                let lu = clen as usize;
                out[du..du + lu].copy_from_slice(&arena[cid..cid + lu]);
                stats.writer_arena_writes += 1;
            } else {
                let cidx = cid - RULE_BASE;
                let word = &mut claimed[cidx >> 6];
                let bit = 1u64 << (cidx & 63);
                if (*word & bit) == 0 {
                    *word |= bit;
                    pos[cidx] = d;
                } else {
                    cmds.push((cidx as u32, d, clen));
                }
            }
            d += clen;
            if d >= p32 {
                d -= p32;
            }
        }
    }

    // 3. Replay deferred copies in increasing parent order (`cmds.iter().rev()`).
    stats.writer_commands = cmds.len() as u64;
    for &(cidx, d, len) in cmds.iter().rev() {
        let src = pos[cidx as usize] as usize;
        let dst = d as usize;
        let len = len as usize;
        debug_assert!(src + len <= p && dst + len <= p);
        out.copy_within(src..src + len, dst);
        stats.writer_copied_bytes += len as u64;
    }

    // 4. Short-period tiling if `p < n`.
    let mut filled = p;
    while filled < n {
        let take = (n - filled).min(filled);
        out.copy_within(0..take, filled);
        filled += take;
    }
}

/// Dedicated single-reverse-scan O(1)-dispatch writer for Claude's 02:12 Q1 n-ary phase
/// records (`PhaseRec` + `phase_losers`, 8 B/loser) interleaved with scalar binary rules.
#[inline(never)]
fn write_nary_shared(
    dag: &DagBuilder,
    root_word: u64,
    p: usize,
    n: usize,
    out: &mut [u8],
    stats: &mut PhaseStats,
) {
    let root_id = (root_word >> 32) as usize;
    if root_id < RULE_BASE {
        out.fill(dag.arena[root_id]);
        stats.writer_arena_writes += 1;
        return;
    }

    let mut w = root_id;
    let mut j = 0usize;
    while w >= RULE_BASE {
        let tidx = (w - RULE_BASE) as u32;
        let s_idx = dag
            .node_tidx
            .binary_search(&tidx)
            .expect("marked node must be in scalar nodes");
        let (c0, c1) = dag.nodes[s_idx];
        if (c0 as u32 & MARK) != 0 {
            w = (c0 >> 32) as usize;
        } else {
            j += (c0 as u32 & !MARK) as usize;
            w = (c1 >> 32) as usize;
        }
    }
    let start = (j + SHIFT) % p;
    let root_tidx = root_id - RULE_BASE;

    let mut pos = vec![NIL; root_tidx + 1];
    pos[root_tidx] = ((p - start) % p) as u32;

    let mut cmds: Vec<(u32, u32, u32)> = Vec::with_capacity(root_tidx / 2 + 16);
    let arena = &dag.arena;
    let p32 = p as u32;

    let mut s_cur = dag.node_tidx.len();
    while s_cur > 0 && dag.node_tidx[s_cur - 1] > root_tidx as u32 {
        s_cur -= 1;
    }
    let mut p_cur = dag.phase_recs.len();
    while p_cur > 0 && dag.phase_recs[p_cur - 1].base_tidx > root_tidx as u32 {
        p_cur -= 1;
    }

    for tidx in (0..=root_tidx).rev() {
        let t32 = tidx as u32;
        let is_scalar = s_cur > 0 && dag.node_tidx[s_cur - 1] == t32;
        if is_scalar {
            s_cur -= 1;
        } else {
            while p_cur > 0 && t32 < dag.phase_recs[p_cur - 1].base_tidx {
                p_cur -= 1;
            }
        }
        let q = pos[tidx];
        if q >= p32 {
            continue;
        }
        stats.writer_visited_nodes += 1;

        let (c0, c1) = if is_scalar {
            dag.nodes[s_cur]
        } else {
            let pr = dag.phase_recs[p_cur - 1];
            let off = (t32 - pr.base_tidx) as usize;
            debug_assert!(off < pr.count as usize);
            let loser = dag.phase_losers[pr.start as usize + off];
            match pr.side {
                TagSide::Left => (pr.winner, loser),
                TagSide::Right => (loser, pr.winner),
            }
        };

        let mut d = q;
        for child in [c0, c1] {
            let clen = (child as u32) & !MARK;
            let cid = (child >> 32) as usize;
            if cid < RULE_BASE {
                let du = d as usize;
                let lu = clen as usize;
                out[du..du + lu].copy_from_slice(&arena[cid..cid + lu]);
                stats.writer_arena_writes += 1;
            } else {
                let cidx = cid - RULE_BASE;
                if pos[cidx] == NIL {
                    pos[cidx] = d;
                } else {
                    cmds.push((cidx as u32, d, clen));
                }
            }
            d += clen;
            if d >= p32 {
                d -= p32;
            }
        }
    }

    stats.writer_commands = cmds.len() as u64;
    for &(cidx, d, len) in cmds.iter().rev() {
        let src = pos[cidx as usize] as usize;
        let dst = d as usize;
        let len = len as usize;
        debug_assert!(src + len <= p && dst + len <= p);
        out.copy_within(src..src + len, dst);
        stats.writer_copied_bytes += len as u64;
    }

    let mut filled = p;
    while filled < n {
        let take = (n - filled).min(filled);
        out.copy_within(0..take, filled);
        filled += take;
    }
}
