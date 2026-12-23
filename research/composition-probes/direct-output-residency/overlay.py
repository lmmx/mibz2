#!/usr/bin/env python3
"""Stage the research arms on a throwaway copy of the shipped source (never on `src/`).

    overlay.py TREE     TREE is a worktree or copy at v0.5.35's src

Adds `mibz2::retire` (the arm switch and the line retirement), calls it from `Program::emit` after
each tile's CRC, and exposes the direct route at a chosen worker count.
"""

import sys
from pathlib import Path

T = Path(sys.argv[1])


def sub(path: str, old: str, new: str, count: int = 1) -> None:
    p = T / path
    s = p.read_text()
    assert s.count(old) == count, (path, old, s.count(old))
    p.write_text(s.replace(old, new))


(
    T / "src/retire.rs"
).write_text("""//! Research only: finished output leaves the caches once nothing in the decoder reads it again.
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// 0: shipped. 1: retire each tile straight after its CRC. 2: one tile later. 3: walk the same
/// lines and issue nothing (the loop's own price).
pub static ARM: AtomicU32 = AtomicU32::new(0);

/// Write back and drop every whole line of `b`.
#[inline(never)]
pub fn lines(b: &[u8], arm: u32) {
    let p = b.as_ptr() as usize;
    let (mut a, end) = (p.next_multiple_of(64), (p + b.len()) & !63);
    while a < end {
        // SAFETY (B5): `a` is a line wholly inside `b`, which is live and borrowed for the call.
        // CLFLUSHOPT changes where the line is held, never its bytes; the caller has checked the
        // CPU has it. No fence is needed: nothing orders against another agent's non-coherent read.
        unsafe {
            if arm == 3 {
                core::arch::asm!("/* {0} */", in(reg) a, options(nostack, preserves_flags));
            } else {
                core::arch::asm!("clflushopt [{0}]", in(reg) a, options(nostack, preserves_flags));
            }
        }
        a += 64;
    }
}

#[inline]
pub(crate) fn arm() -> u32 {
    ARM.load(Relaxed)
}
""")
sub(
    "src/lib.rs",
    "mod demand_zero;",
    "mod demand_zero;\npub mod retire;\n\n/// Research: the direct route at `workers`, whatever the machine.\npub fn decode_direct(data: &[u8], workers: usize) -> Option<Vec<u8>> {\n    placed::contiguous::budget::attempt_budget(data, workers, placed::contiguous::MAX_OUTPUT).map(|r| r.0)\n}",
)
P = "src/open/out_tail_tour/program.rs"
sub(
    P,
    "        let mut sum = !0;\n        for &(first, last, count)",
    "        let mut sum = !0;\n        let arm = crate::retire::arm();\n        let mut back = 0;\n        for &(first, last, count)",
)
sub(
    P,
    "                    sum = crc::update_with(sum, &dst[at..d], k);\n                    at = d;\n",
    """                    sum = crc::update_with(sum, &dst[at..d], k);
                    if arm == 1 || arm == 3 {
                        crate::retire::lines(&dst[at..d], arm);
                    } else if arm == 2 {
                        crate::retire::lines(&dst[back..at], arm);
                        back = at;
                    }
                    at = d;
""",
)
sub(
    P,
    "        sum = crc::update_with(sum, &dst[at..d], k);\n        (d == self.len)",
    "        sum = crc::update_with(sum, &dst[at..d], k);\n        if arm != 0 {\n            crate::retire::lines(&dst[if arm == 2 { back } else { at }..d], arm);\n        }\n        (d == self.len)",
)
print("staged", T)

# Arm R (RANK switch): the retained-rank constructor also serves program capture.
p = T / "src/retire.rs"
p.write_text(
    p.read_text()
    + """
/// Arm R: build program-captured blocks with retained ranks, deriving the one missing item.
pub static RANK: AtomicU32 = AtomicU32::new(0);
"""
)
O = "src/open.rs"
sub(
    O,
    "let try_rank = INDUCE && !use_redesign && !self.wide(ns) && !self.rle_meta.enabled;",
    "let rank_meta = self.rle_meta.enabled && crate::retire::RANK.load(std::sync::atomic::Ordering::Relaxed) != 0;\n        let try_rank = INDUCE && !use_redesign && !self.wide(ns) && (!self.rle_meta.enabled || rank_meta);",
)
sub(
    O,
    "        let rank_cursors = if fused_rank_res.is_none() && try_rank {\n",
    "        let rank_cursors = if fused_rank_res.is_none() && try_rank {\n            if rank_meta {\n                self.rle_meta.first = starts(all);\n            }\n",
)
F = "src/open/endpoint/out_scratch_flat.rs"
sub(
    F,
    """            let (strips_raw, image) = hdr.split_at_mut(3 * ns);
            retained::rank_nodes_from_edges(""",
    """            let (strips_raw, image) = hdr.split_at_mut(3 * ns);
            if collect_meta {
                retained::ret_starts(strips_raw, n, m, &rle_meta.first, &mut rle_meta.ret_start);
            }
            retained::rank_nodes_from_edges(""",
)
sub(
    "src/open/endpoint/out_scratch_flat/retained.rs",
    '#[cfg(all(test, feature = "retained-ranks"))]\nmod tests {',
    """/// `RleMeta::ret_start`: the retained rows before each letter's first row, from the strips
/// `[from, _, width << 8 | byte]` in row order. A letter starting inside a strip starts at the
/// strip's own retained rank, since none of the strip's rows is retained.
pub(super) fn ret_starts(
    strips_raw: &[u32],
    n: u32,
    m: u32,
    first: &[u32; 256],
    ret_start: &mut [u32; 257],
) {
    let (mut b, mut gone) = (0usize, 0u32);
    for sw in strips_raw.chunks_exact(3) {
        let (from, w) = (sw[0], sw[2] >> 8);
        while b < 256 && first[b] < from {
            ret_start[b] = first[b] - gone;
            b += 1;
        }
        while b < 256 && first[b] < from + w {
            ret_start[b] = from - gone;
            b += 1;
        }
        gone += w;
    }
    debug_assert_eq!(n - gone, m);
    for b in b..256 {
        ret_start[b] = first[b] - gone;
    }
    ret_start[256] = m;
}

#[cfg(all(test, feature = "retained-ranks"))]
mod tests {""",
)
# The check: every captured block's metadata, folded, so the arms can be compared exactly.
sub(
    "src/open/interval_rle.rs",
    "    let mut decline_reason = 0usize;\n    o.rle_meta.hits.clear();",
    """    let mut decline_reason = 0usize;
    if let Some(log) = crate::retire::META.lock().unwrap().as_mut() {
        let r = &o.rle_meta;
        log.push(format!("{m} {mark} {bits} {:?} {:?} {:?} {:?} {} {:?} {:?}", r.first, r.ret_start, r.aa_band_starts, r.aa_bands, r.raw_mass, r.suffix_bands, r.interior_bands));
    }
    o.rle_meta.hits.clear();""",
)
p.write_text(
    p.read_text()
    + """
/// `Some` while a check wants every captured block's metadata.
pub static META: std::sync::Mutex<Option<Vec<String>>> = std::sync::Mutex::new(None);
"""
)

# Arm O (WORK switch): one buffer carries symbols, then run records, then queues and word tape,
# then the tour tape. 1: tour only. 2: tour and symbols. 3: tour, symbols and records.
# A pricing prototype: arm 3 lends raw memory to `Runs` and is not fit for production as written.
p = T / "src/retire.rs"
p.write_text(
    p.read_text()
    + """
/// Arm O.
pub static WORK: AtomicU32 = AtomicU32::new(0);
/// Where the records, and after them the word tape, start in the work buffer; the queues stay below.
pub(crate) const SPLIT: usize = 576 << 10;
pub(crate) const ROOM: usize = SPLIT + (1 << 20);
/// `w` at its former length: its first `was` bytes were initialised before the symbols overwrote
/// a prefix, and the allocation has not moved (its capacity already sufficed).
pub(crate) fn relen(mut w: Vec<u8>, was: usize) -> Vec<u8> {
    assert!(was.max(w.len()) <= w.capacity() && w.capacity() >= ROOM);
    // SAFETY (prototype): as above; every byte below the new length has been written.
    unsafe { w.set_len(was.max(w.len())) };
    w
}
/// Blocks planned per arm-O depth, so a run can show the overlay was used.
pub static USED: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];
"""
)
C = "src/placed/contiguous.rs"
sub(
    C,
    "    scan: ScanScratch,\n    syms: SymBuf,\n}",
    "    scan: ScanScratch,\n    syms: SymBuf,\n    work_len: usize,\n    own: usize,\n}",
)
sub(
    C,
    "    ) -> Option<Plan> {\n        let mut br = Bits::at(item_window(data, bit), bit);",
    """    ) -> Option<Plan> {
        let work = crate::retire::WORK.load(std::sync::atomic::Ordering::Relaxed);
        if work != 0 {
            if let Some(r) = self.plan_in(data, bit, level, buf, k, work) {
                return r;
            }
        }
        self.plan_in(data, bit, level, buf, k, 0)?
    }

    /// `None`: arm O refused after spending the block's inputs; plan it again the shipped way.
    #[allow(clippy::too_many_arguments)]
    fn plan_in(
        &mut self,
        data: &[u8],
        bit: u64,
        level: u32,
        buf: &mut Buffer,
        k: Kernels,
        work: u32,
    ) -> Option<Option<Plan>> {
        Some(self.plan_work(data, bit, level, buf, k, work, &mut false)?)
    }

    #[allow(clippy::too_many_arguments)]
    fn plan_work(
        &mut self,
        data: &[u8],
        bit: u64,
        level: u32,
        buf: &mut Buffer,
        k: Kernels,
        work: u32,
        _spent: &mut bool,
    ) -> Option<Option<Plan>> {
        self.own = 0;
        let r = self.plan_body(data, bit, level, buf, k, work);
        if r.is_none() && self.own == 1 {
            return None;
        }
        Some(r)
    }

    fn plan_body(
        &mut self,
        data: &[u8],
        bit: u64,
        level: u32,
        buf: &mut Buffer,
        k: Kernels,
        work: u32,
    ) -> Option<Plan> {
        let mut br = Bits::at(item_window(data, bit), bit);
        // The work buffer is dead until Pass 1: read the symbols into it.
        if work >= 2 {
            let w = &mut self.scratch.rle;
            if w.capacity() < crate::retire::ROOM {
                w.reserve_exact(crate::retire::ROOM - w.len());
            }
            // Pass 1's `resize` must not grow the buffer, and so clear it, over live records.
            if w.len() < 900_016 {
                w.resize(900_016, 0);
            }
            self.work_len = w.len();
            self.syms.bytes = mem::take(w);
        } else if self.syms.bytes.capacity() >= crate::retire::ROOM {
            self.syms.bytes = Vec::new();
        }""",
)
sub(
    C,
    "        let (CompactItem::Block(b), _) = block::read_item",
    "        let (CompactItem::Block(mut b), _) = block::read_item",
)
sub(
    C,
    "            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;\n",
    """            let lend = work >= 3
                && b.syms.bytes.len() <= crate::retire::SPLIT
                && b.syms.bytes.capacity() >= crate::retire::ROOM
                && b.max_len == 900_000;
            let own = if lend {
                Some(s.runs.lend(&mut b.syms.bytes))
            } else {
                None
            };
            let n = runs::front_compact(&b, &mut s.runs, k);
            if work >= 2 {
                s.rle = crate::retire::relen(mem::take(&mut b.syms.bytes), self.work_len);
            }
            let Ok(n) = n else {
                if let Some(own) = own {
                    s.runs.take_back(own);
                }
                return None;
            };
            crate::retire::USED[if lend { 3 } else { work.min(2) as usize }]
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
""",
)
sub(
    C,
    """                if let Some(len) =
                    s.inverse
                        .try_program(&s.runs, n, ptr, &mut s.rle, &mut buf.pre, program, k)
                {
""",
    """                let split = if lend { crate::retire::SPLIT } else { 0 };
                let got = s.inverse.try_program(
                    &s.runs, n, ptr, &mut s.rle, &mut buf.pre, program, k, work, split,
                );
                if work >= 1 && got.is_some() {
                    mem::swap(&mut s.rle, &mut buf.pre);
                }
                if let Some(own) = own {
                    s.runs.take_back(own);
                    if got.is_none() {
                        self.own = 1;
                        return None;
                    }
                }
                if let Some(len) = got {
""",
)
sub(
    "src/runs.rs",
    "impl Default for Runs {",
    """impl Runs {
    /// Research (arm O): build the next records at `p`, returning this value's own vector.
    /// Prototype only: the caller must take the memory back before `w` moves or is dropped.
    pub(crate) fn lend(&mut self, w: &mut Vec<u8>) -> Vec<u16> {
        assert!(w.len() <= crate::retire::SPLIT && w.capacity() >= crate::retire::ROOM);
        // SAFETY (prototype): the symbols end below SPLIT and the capacity runs 1 MiB past it, so
        // these 2^19 slots are writable and disjoint from every byte read meanwhile.
        let v = unsafe {
            let p = w.as_mut_ptr().add(crate::retire::SPLIT);
            assert_eq!(p as usize % 2, 0);
            Vec::from_raw_parts(p.cast(), 0, 1 << 19)
        };
        std::mem::replace(&mut self.runs, v)
    }

    pub(crate) fn take_back(&mut self, own: Vec<u16>) {
        std::mem::forget(std::mem::replace(&mut self.runs, own));
    }
}

impl Default for Runs {""",
)
sub(
    O,
    "        plan: &mut Program,\n        k: Kernels,\n    ) -> Option<usize> {",
    "        plan: &mut Program,\n        k: Kernels,\n        arm: u32,\n        split: usize,\n    ) -> Option<usize> {",
)
sub(
    O,
    "        self.open.rle_meta.enabled = true;\n        let built",
    "        self.open.rle_meta.enabled = true;\n        self.open.split = split;\n        let built",
)
sub(
    O,
    "        self.open.rle_meta.enabled = false;\n",
    "        self.open.rle_meta.enabled = false;\n        self.open.split = 0;\n",
)
sub(
    O,
    "        let captured = plan.capture(&mut self.open, n, stats.retained, root, bits, scratch);",
    "        let tape = if arm >= 1 { work } else { scratch };\n        let captured = plan.capture(&mut self.open, n, stats.retained, root, bits, tape, arm);",
)
sub(
    O,
    "            self.construct_first_slot8(records, p, cap, &mut out[..], avx2)",
    "            let top = if self.split != 0 { self.split } else { out.len() };\n            self.construct_first_slot8(records, p, cap, &mut out[..top], avx2)",
)
s = (T / O).read_text()
s = s.replace(
    "&mut out[heads.free_offset(STRIDE)..]", "&mut out[heads.free_offset(STRIDE).max(self.split)..]"
)
(T / O).write_text(s)
sub(
    P,
    "    pub(crate) len: usize,\n    arena: Arena,",
    "    pub(crate) len: usize,\n    tape_len: usize,\n    arena: Arena,",
)
sub(
    P,
    "        scratch: &mut Vec<u8>,\n    ) -> Option<usize> {",
    "        scratch: &mut Vec<u8>,\n        arm: u32,\n    ) -> Option<usize> {",
)
sub(
    P,
    "        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;",
    "        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch, arm)?;",
)
sub(
    P,
    "        scratch: &mut Vec<u8>,\n    ) -> Option<()> {",
    "        scratch: &mut Vec<u8>,\n        arm: u32,\n    ) -> Option<()> {",
)
sub(
    P,
    "        let end = scratch.len();\n",
    "        // The queues were the buffer's low bytes, so the tour goes there too.\n        let end = if arm >= 1 { bytes } else { scratch.len() };\n        self.tape_len = end;\n",
)
sub(
    P,
    "        let mut d = 0;\n        let mut at = 0;\n",
    "        let scratch = &scratch[..self.tape_len];\n        let mut d = 0;\n        let mut at = 0;\n",
)
sub(
    O,
    "    elim_avx2: bool,\n}",
    "    elim_avx2: bool,\n    /// Arm O: queues below, word tape above (0: shipped).\n    split: usize,\n}",
)
s = (T / C).read_text()
s = s.replace(
    """            crate::retire::USED[if lend""",
    """            // Only a block that goes on to a program may leave its records in the lent memory.
            let (own, lend) = match own {
                Some(own) if n < 65_536 || ptr as usize >= n => {
                    s.runs.keep(own);
                    (None, false)
                }
                own => (own, lend),
            };
            crate::retire::USED[if lend""",
)
(T / C).write_text(s)
sub(
    "src/runs.rs",
    "    pub(crate) fn take_back(",
    """    /// Copy the records out of the lent memory into `own`.
    pub(crate) fn keep(&mut self, mut own: Vec<u16>) {
        own.clear();
        own.extend_from_slice(&self.runs);
        self.take_back(own);
    }

    pub(crate) fn take_back(""",
)
