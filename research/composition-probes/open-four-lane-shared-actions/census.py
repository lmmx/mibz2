"""Build and run a private structural census + stage-timing overlay on stock OpenCells."""

import shutil
import subprocess
import sys
from pathlib import Path

P = Path(__file__).resolve().parent
ROOT = P.parents[2]
BASE = ROOT / "target" / "open-shared-actions" / "census"
SRC = BASE / "src"
if SRC.exists():
    shutil.rmtree(SRC)
BASE.mkdir(parents=True, exist_ok=True)
shutil.copytree(ROOT / "src", SRC)


def swap(rel: str, old: str, new: str) -> None:
    path = SRC / rel
    text = path.read_text()
    c = text.count(old)
    if c != 1:
        raise ValueError(f"{rel}: expected 1 occurrence, got {c} for:\n{old}")
    path.write_text(text.replace(old, new, 1))


CENSUS_MOD = r"""
use std::cell::RefCell;

#[derive(Default, Clone, Copy, Debug)]
pub struct Census {
    pub open_blocks: u64,
    pub lanes_blocks: u64,
    pub total_n: u64,
    pub total_m: u64,
    pub total_bands: u64,
    pub literal_bands: u64,
    pub short_bands: u64,
    pub long_bands: u64,
    pub pair_hits_short: u64,
    pub pair_hits_long: u64,
    pub content_lookups_short: u64,
    pub content_hits_short: u64,
    pub content_lookups_long: u64,
    pub content_hits_long: u64,
    pub inserts_short: u64,
    pub inserts_long: u64,
    pub long_rules_created: u64,
    pub long_append_calls: u64,
    pub long_append_already_memo: u64,
    pub long_append_memo_bytes: u64,
    pub long_append_inner_copies: u64,
    pub long_append_inner_bytes: u64,
    pub spelling_bytes_sum: u64,
    pub spelling_bytes_max: u64,
    pub spelling_trunc_bytes: u64,
    pub walk_steps_total: u64,
    pub walk_short_visits: u64,
    pub walk_short_bytes: u64,
    pub walk_long_visits: u64,
    pub walk_long_bytes: u64,
    pub walk_long_first_visits: u64,
    pub walk_long_repeat_visits: u64,
    pub walk_long_repeat_bytes: u64,
    pub walk_long_postflush_hits: u64,
    pub walk_long_postflush_bytes: u64,
    pub walk_long_inslab_repeats: u64,
    pub walk_long_cross_first: u64,
    pub walk_spill_short: u64,
    pub walk_spill_long: u64,
    pub walk_full_chunks: u64,
    pub walk_chunks_moved: u64,
    pub walk_tail_bytes: u64,
    pub walk_shift_bytes: u64,
    pub ns_pass1: u64,
    pub ns_elim_setup: u64,
    pub ns_elim_loop: u64,
    pub ns_dict_bands: u64,
    pub ns_wire: u64,
    pub ns_lanes_walk: u64,
    pub ns_lanes_permute: u64,
    pub ns_lanes_shift: u64,
}

thread_local! {
    pub static STATE: RefCell<Census> = RefCell::new(Census::default());
}

pub fn reset_census() {
    STATE.with(|s| *s.borrow_mut() = Census::default());
}

pub fn take_census() -> Census {
    STATE.with(|s| *s.borrow())
}

#[inline(always)]
pub fn add(f: impl FnOnce(&mut Census)) {
    STATE.with(|s| f(&mut s.borrow_mut()));
}
"""

(SRC / "open_census.rs").write_text(CENSUS_MOD)
with (SRC / "lib.rs").open("a") as f:
    f.write("\npub mod open_census;\n")

# Instrument open/endpoint.rs
swap(
    "open/endpoint.rs",
    """        } else {
            [left, right, len, u32::MAX]
        };""",
    """        } else {
            crate::open_census::add(|c| c.long_rules_created += 1);
            [left, right, len, u32::MAX]
        };""",
)

swap(
    "open/endpoint.rs",
    """            let start = spelling.len() as u32;
            self.append(id, stack, spelling);
            spelling.push(byte);
            (super::long_slot(start, spelling.len() as u32), LONG)""",
    """            let start = spelling.len() as u32;
            let was_memo = self.a[self.rule(id) + 3] != u32::MAX;
            let rule_len = self.a[self.rule(id) + 2] as u64;
            crate::open_census::add(|c| {
                c.long_append_calls += 1;
                if was_memo {
                    c.long_append_already_memo += 1;
                    c.long_append_memo_bytes += rule_len;
                }
            });
            self.append(id, stack, spelling);
            spelling.push(byte);
            (super::long_slot(start, spelling.len() as u32), LONG)""",
)

swap(
    "open/endpoint.rs",
    """                } else {
                    let start = (tag & 0x7fff_ffff) as usize;
                    dest.extend_from_within(start..start + rule[2] as usize);
                }""",
    """                } else {
                    let start = (tag & 0x7fff_ffff) as usize;
                    let rlen = rule[2] as usize;
                    crate::open_census::add(|c| {
                        c.long_append_inner_copies += 1;
                        c.long_append_inner_bytes += rlen as u64;
                    });
                    dest.extend_from_within(start..start + rlen);
                }""",
)

swap(
    "open/endpoint.rs",
    """        if handle == 0 {
            return u32::from(byte);
        }
        let id = handle & ID_MASK;
        let key = (id << 8) | u32::from(byte);
        let slot = 2 * (key.wrapping_mul(0x9e37_79b9) >> 22) as usize;
        if !self.pairs.is_empty() && self.pairs[slot] == key {
            return self.pairs[slot + 1];
        }""",
    """        if handle == 0 {
            crate::open_census::add(|c| c.literal_bands += 1);
            return u32::from(byte);
        }
        let is_long_band = (handle >> ID_BITS) >= INLINE as u32;
        crate::open_census::add(|c| {
            if is_long_band { c.long_bands += 1; } else { c.short_bands += 1; }
        });
        let id = handle & ID_MASK;
        let key = (id << 8) | u32::from(byte);
        let slot = 2 * (key.wrapping_mul(0x9e37_79b9) >> 22) as usize;
        if !self.pairs.is_empty() && self.pairs[slot] == key {
            crate::open_census::add(|c| {
                if is_long_band { c.pair_hits_long += 1; } else { c.pair_hits_short += 1; }
            });
            return self.pairs[slot + 1];
        }""",
)

swap(
    "open/endpoint.rs",
    """        let index = spelling_hash(&entry, len, bytes) as usize & (self.contents.len() - 1);
        let old = self.contents[index] as usize;
        let same = old != 0""",
    """        crate::open_census::add(|c| {
            if len == LONG { c.content_lookups_long += 1; } else { c.content_lookups_short += 1; }
        });
        let index = spelling_hash(&entry, len, bytes) as usize & (self.contents.len() - 1);
        let old = self.contents[index] as usize;
        let same = old != 0""",
)

swap(
    "open/endpoint.rs",
    """        let code = if same {
            // Fresh child memo entries may point into this expansion. Preserve
            // those bytes until the arena is retired.
            if len == LONG {
                if memoized {
                    self.spelling.truncate(start);
                } else {
                    self.spelling.pop();
                }
            }
            old as u32
        } else {
            let code = self.insert(entry, len);
            self.contents[index] = code;
            code
        };""",
    """        let code = if same {
            crate::open_census::add(|c| {
                if len == LONG { c.content_hits_long += 1; } else { c.content_hits_short += 1; }
            });
            if len == LONG {
                if memoized {
                    let cut = (self.spelling.len() - start) as u64;
                    crate::open_census::add(|c| c.spelling_trunc_bytes += cut);
                    self.spelling.truncate(start);
                } else {
                    crate::open_census::add(|c| c.spelling_trunc_bytes += 1);
                    self.spelling.pop();
                }
            }
            old as u32
        } else {
            crate::open_census::add(|c| {
                if len == LONG { c.inserts_long += 1; } else { c.inserts_short += 1; }
            });
            let code = self.insert(entry, len);
            self.contents[index] = code;
            code
        };""",
)

swap(
    "open/endpoint.rs",
    """        let (hdr, arena) = edges.split_at_mut(4 * ns);""",
    """        let t_setup = std::time::Instant::now();
        let (hdr, arena) = edges.split_at_mut(4 * ns);""",
)

swap(
    "open/endpoint.rs",
    """        let (mut remaining, mut steps) = (n, 0);""",
    """        crate::open_census::add(|c| c.ns_elim_setup += t_setup.elapsed().as_nanos() as u64);
        let t_elim = std::time::Instant::now();
        let (mut remaining, mut steps) = (n, 0);""",
)

swap(
    "open/endpoint.rs",
    """        stats.steps = steps;
        stats.rules = (e.top - e.base) / RULE;""",
    """        crate::open_census::add(|c| c.ns_elim_loop += t_elim.elapsed().as_nanos() as u64);
        let t_dict = std::time::Instant::now();
        stats.steps = steps;
        stats.rules = (e.top - e.base) / RULE;""",
)

swap(
    "open/endpoint.rs",
    """        assert_eq!(id, 0);
        cursors""",
    """        assert_eq!(id, 0);
        let slen = spelling.len() as u64;
        let nb = bands.len() as u64;
        crate::open_census::add(|c| {
            c.ns_dict_bands += t_dict.elapsed().as_nanos() as u64;
            c.total_bands += nb;
            c.spelling_bytes_sum += slen;
            if slen > c.spelling_bytes_max { c.spelling_bytes_max = slen; }
        });
        cursors""",
)

# Instrument open.rs pass1 and wire
swap(
    "open.rs",
    """        let f = First {
            thick_rows: st.thick_rows,""",
    """        let f = First {
            thick_rows: st.thick_rows,""",
)

swap(
    "open.rs",
    """        let res = self.construct_capped::<INDUCE, QUEUE>(records, injective, n, p, limit, cap, out);""",
    """        let t_construct_all = std::time::Instant::now();
        let res = self.construct_capped::<INDUCE, QUEUE>(records, injective, n, p, limit, cap, out);
        if res.is_some() {
            crate::open_census::add(|c| {
                c.ns_pass1 += t_construct_all.elapsed().as_nanos() as u64;
                c.open_blocks += 1;
                c.total_n += n as u64;
            });
        }""",
)

swap(
    "open.rs",
    """        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);""",
    """        crate::open_census::add(|c| c.total_m += m as u64);
        let t_wire = std::time::Instant::now();
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);""",
)

swap(
    "open.rs",
    """        (stats, mark, bits)
    }""",
    """        crate::open_census::add(|c| c.ns_wire += t_wire.elapsed().as_nanos() as u64);
        (stats, mark, bits)
    }""",
)

# Add detail flag to open_census.rs
swap(
    "open_census.rs",
    "thread_local! {",
    "pub static DETAIL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);\nthread_local! {",
)
with (SRC / "open_census.rs").open("a") as f:
    f.write("""
pub fn set_detail(v: bool) {
    DETAIL.store(v, std::sync::atomic::Ordering::Relaxed);
}
#[inline(always)]
pub fn detail() -> bool {
    DETAIL.load(std::sync::atomic::Ordering::Relaxed)
}
""")

# Revert the local vecs in lanes.rs and instrument cleanly with `if detail()` + stage timers
shutil.copy(ROOT / "src/open/lanes.rs", SRC / "open/lanes.rs")
swap(
    "open/lanes.rs",
    """    let mut lanes: Vec<Lane> = Vec::with_capacity(LANES);""",
    """    let t_walk = std::time::Instant::now();
    let mut lanes: Vec<Lane> = Vec::with_capacity(LANES);""",
)
swap(
    "open/lanes.rs",
    """    let (bad, ends, tail_span) = (w.bad, w.ends, w.tail_span);""",
    """    let walk_steps = w.steps as u64;
    let (bad, ends, tail_span) = (w.bad, w.ends, w.tail_span);
    crate::open_census::add(|c| {
        c.lanes_blocks += 1;
        c.walk_steps_total += walk_steps;
        c.ns_lanes_walk += t_walk.elapsed().as_nanos() as u64;
    });""",
)
swap(
    "open/lanes.rs",
    """    // Permute full `SLAB`-byte chunks in place inside `out[0..f * SLAB]`,""",
    """    let t_perm = std::time::Instant::now();
    // Permute full `SLAB`-byte chunks in place inside `out[0..f * SLAB]`,""",
)
swap(
    "open/lanes.rs",
    """    // Compute exact on-cycle byte length; if corrupt edges exceeded `n`, fall back cleanly.""",
    """    let moved = if f > 1 { (0..f).filter(|&i| usize::from(arena.order[i]) != i).count() as u64 } else { 0 };
    crate::open_census::add(|c| {
        c.ns_lanes_permute += t_perm.elapsed().as_nanos() as u64;
        c.walk_full_chunks += f as u64;
        c.walk_chunks_moved += moved;
    });
    // Compute exact on-cycle byte length; if corrupt edges exceeded `n`, fall back cleanly.""",
)
swap(
    "open/lanes.rs",
    """    // Expand `out` from `on_cycle_chunks * SLAB` to `cycle_bytes`""",
    """    let t_shift = std::time::Instant::now();
    let mut shift_bytes = 0u64;
    let mut tail_bytes_blk = 0u64;
    // Expand `out` from `on_cycle_chunks * SLAB` to `cycle_bytes`""",
)
swap(
    "open/lanes.rs",
    """            out[dst..dst + t_len].copy_from_slice(&arena.tails[t_start..t_start + t_len]);""",
    """            tail_bytes_blk += t_len as u64;
            out[dst..dst + t_len].copy_from_slice(&arena.tails[t_start..t_start + t_len]);""",
)
swap(
    "open/lanes.rs",
    """            if dst != src {
                out.copy_within(src..src + full_bytes, dst);
            }""",
    """            if dst != src {
                shift_bytes += full_bytes as u64;
                out.copy_within(src..src + full_bytes, dst);
            }""",
)
swap(
    "open/lanes.rs",
    """    debug_assert_eq!(src, 0);
    debug_assert_eq!(dst, 0);""",
    """    debug_assert_eq!(src, 0);
    debug_assert_eq!(dst, 0);
    crate::open_census::add(|c| {
        c.ns_lanes_shift += t_shift.elapsed().as_nanos() as u64;
        c.walk_tail_bytes += tail_bytes_blk;
        c.walk_shift_bytes += shift_bytes;
    });
    if crate::open_census::detail() {
        let mut long_state = vec![0u8; lens.len()];
        let mut pending: [Vec<usize>; LANES] = std::array::from_fn(|_| Vec::new());
        let mask = (1u32 << bits) - 1;
        for &a in &anchors { edges[a as usize] |= TAG; }
        let mut sim_j = [0u32; LANES];
        let mut sim_off = [0usize; LANES];
        let mut sim_active = [false; LANES];
        let mut next_seg = 0usize;
        let mut w_short_v = 0u64;
        let mut w_short_b = 0u64;
        let mut w_long_v = 0u64;
        let mut w_long_b = 0u64;
        let mut w_long_first = 0u64;
        let mut w_long_rep = 0u64;
        let mut w_long_rep_b = 0u64;
        let mut w_long_pf_h = 0u64;
        let mut w_long_pf_b = 0u64;
        let mut w_long_inslab = 0u64;
        let mut w_long_cross = 0u64;
        let mut w_spill_s = 0u64;
        let mut w_spill_l = 0u64;
        let mut sim_step = |lane_i: usize, edge: u32, off: &mut usize, j: &mut u32, reset_pend: bool| {
            if reset_pend { pending[lane_i].clear(); }
            let code = (edge >> bits) as usize;
            *j = edge & mask;
            let len = lens[code];
            if len != LONG {
                w_short_v += 1;
                w_short_b += len as u64;
                if *off <= SLAB - INLINE {
                    *off += len as usize;
                } else {
                    w_spill_s += 1;
                    let take = (len as usize).min(SLAB - *off);
                    let rem = len as usize - take;
                    *off += take;
                    if *off == SLAB {
                        for &c in &pending[lane_i] { if long_state[c] == 1 { long_state[c] = 2; } }
                        pending[lane_i].clear();
                        *off = rem;
                    }
                }
            } else {
                let wlen = long_word(&inline[code], spelling).len();
                w_long_v += 1;
                w_long_b += wlen as u64;
                match long_state[code] {
                    0 => {
                        w_long_first += 1;
                        if wlen <= SLAB - *off {
                            long_state[code] = 1;
                            pending[lane_i].push(code);
                        } else {
                            long_state[code] = 3;
                            w_long_cross += 1;
                        }
                    }
                    1 => { w_long_rep += 1; w_long_rep_b += wlen as u64; w_long_inslab += 1; }
                    2 => { w_long_rep += 1; w_long_rep_b += wlen as u64; w_long_pf_h += 1; w_long_pf_b += wlen as u64; }
                    _ => { w_long_rep += 1; w_long_rep_b += wlen as u64; }
                }
                if wlen <= SLAB - *off {
                    *off += wlen;
                } else {
                    w_spill_l += 1;
                    let mut rem = wlen;
                    while rem > 0 {
                        let take = rem.min(SLAB - *off);
                        *off += take;
                        rem -= take;
                        if *off == SLAB {
                            for &c in &pending[lane_i] { if long_state[c] == 1 { long_state[c] = 2; } }
                            pending[lane_i].clear();
                            *off = 0;
                        }
                    }
                }
            }
        };
        let mut active_cnt = 0usize;
        for i in 0..LANES {
            while next_seg < ANCHORS {
                let s = next_seg; next_seg += 1;
                sim_off[i] = 0;
                let e = edges[anchors[s] as usize] & !TAG;
                sim_step(i, e, &mut sim_off[i], &mut sim_j[i], true);
                if edges[sim_j[i] as usize] & TAG == 0 {
                    sim_active[i] = true;
                    active_cnt += 1;
                    break;
                }
            }
        }
        while active_cnt > 0 {
            for i in 0..LANES {
                if !sim_active[i] { continue; }
                let e = edges[sim_j[i] as usize];
                if e & TAG != 0 {
                    sim_active[i] = false;
                    active_cnt -= 1;
                    while next_seg < ANCHORS {
                        let s = next_seg; next_seg += 1;
                        sim_off[i] = 0;
                        let e0 = edges[anchors[s] as usize] & !TAG;
                        sim_step(i, e0, &mut sim_off[i], &mut sim_j[i], true);
                        if edges[sim_j[i] as usize] & TAG == 0 {
                            sim_active[i] = true;
                            active_cnt += 1;
                            break;
                        }
                    }
                } else {
                    sim_step(i, e, &mut sim_off[i], &mut sim_j[i], false);
                }
            }
        }
        for &a in &anchors { edges[a as usize] &= !TAG; }
        crate::open_census::add(|c| {
            c.walk_short_visits += w_short_v;
            c.walk_short_bytes += w_short_b;
            c.walk_long_visits += w_long_v;
            c.walk_long_bytes += w_long_b;
            c.walk_long_first_visits += w_long_first;
            c.walk_long_repeat_visits += w_long_rep;
            c.walk_long_repeat_bytes += w_long_rep_b;
            c.walk_long_postflush_hits += w_long_pf_h;
            c.walk_long_postflush_bytes += w_long_pf_b;
            c.walk_long_inslab_repeats += w_long_inslab;
            c.walk_long_cross_first += w_long_cross;
            c.walk_spill_short += w_spill_s;
            c.walk_spill_long += w_spill_l;
        });
    }""",
)

# Enable detail only on Pass 1 in census_driver.rs
driver_text = (P / "census_driver.rs").read_text()
driver_text = driver_text.replace(
    "    reset_census();\n    let mut scan = Scanner::new",
    "    reset_census();\n    mibz2::open_census::set_detail(true);\n    let mut scan = Scanner::new",
)
driver_text = driver_text.replace(
    "    let mut totals = Vec::new();",
    "    mibz2::open_census::set_detail(false);\n    let mut totals = Vec::new();",
)
driver_src = BASE / "census_driver_patched.rs"
driver_src.write_text(driver_text)

flags = [
    "--edition=2021",
    "-Copt-level=3",
    "-Ccodegen-units=1",
    "-Cembed-bitcode=yes",
]
lib = BASE / "libmibz2_census.rlib"
exe = BASE / "census_bin"
subprocess.run(
    ["rustc", *flags, "--crate-type=rlib", "--crate-name=mibz2", SRC / "lib.rs", "-o", lib],
    check=True,
)
subprocess.run(
    ["rustc", *flags, "-Clto=fat", "--extern", f"mibz2={lib}", driver_src, "-o", exe],
    check=True,
)
subprocess.run([str(exe), *sys.argv[1:]], check=True)
