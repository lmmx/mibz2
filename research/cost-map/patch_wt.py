#!/usr/bin/env python3
"""Patch a throwaway worktree of master with `--features cost-count` and `--features cost-time`.

Never touches the repository's own `src/`. Every replacement anchor must match exactly once.
"""
from __future__ import annotations

import shutil
import sys
from pathlib import Path


def replace_once(path: Path, old: str, new: str, label: str) -> None:
    text = path.read_text()
    count = text.count(old)
    if count != 1:
        raise SystemExit(f"patch_wt.py: anchor {label!r} in {path} matched {count} times (expected 1)")
    path.write_text(text.replace(old, new, 1))


def patch_worktree(wt: Path) -> None:
    here = Path(__file__).resolve().parent
    shutil.copy2(here / "cost_probe.rs", wt / "src/cost_probe.rs")
    shutil.copy2(here / "cost_driver.rs", wt / "examples/cost_driver.rs")

    # 1. Cargo.toml: add cost-count and cost-time features
    replace_once(
        wt / "Cargo.toml",
        "phase-counters = []\n",
        "phase-counters = []\ncost-count = []\ncost-time = []\n",
        "Cargo.toml features",
    )

    # 2. src/lib.rs: expose cost_probe + block boundaries + HuffmanScan, MtfRle2, Rle1, Crc
    lib_rs = wt / "src/lib.rs"
    replace_once(
        lib_rs,
        '#[cfg(feature = "phase-counters")]\n#[doc(hidden)]\npub mod phase;\n',
        '#[cfg(feature = "phase-counters")]\n#[doc(hidden)]\npub mod phase;\n#[cfg(any(feature = "cost-count", feature = "cost-time"))]\n#[doc(hidden)]\npub mod cost_probe;\n',
        "lib.rs pub mod cost_probe",
    )
    replace_once(
        lib_rs,
        """    let mut s = Scratch::<open::SeqRouted>::default();
    let mut syms = block::SymBuf::default();
    loop {
        match sc.next_compact(syms)? {
            stream::CompactEvent::Block {
                index,
                bit,
                symbols,
                ..
            } => {
                decode_routed_block_compact(&symbols, k, &mut s, &mut out).map_err(|kind| {
                    Error {
                        kind,
                        block: Some(index),
                        bit: Some(bit),
                    }
                })?;""",
        """    let mut s = Scratch::<open::SeqRouted>::default();
    let mut syms = block::SymBuf::default();
    let mut blk_idx: usize = 0;
    loop {
        #[cfg(any(feature = "cost-count", feature = "cost-time"))]
        crate::cost_probe::begin_block(blk_idx);
        let ev = {
            #[cfg(feature = "cost-time")]
            let _t = crate::cost_probe::Timer::enter(crate::cost_probe::Stage::HuffmanScan);
            sc.next_compact(syms)?
        };
        match ev {
            stream::CompactEvent::Block {
                index,
                bit,
                symbols,
                ..
            } => {
                #[cfg(feature = "cost-count")]
                crate::cost_probe::record_huff_syms(symbols.syms.bytes.len());
                decode_routed_block_compact(&symbols, k, &mut s, &mut out).map_err(|kind| {
                    Error {
                        kind,
                        block: Some(index),
                        bit: Some(bit),
                    }
                })?;
                #[cfg(any(feature = "cost-count", feature = "cost-time"))]
                {
                    crate::cost_probe::end_block();
                    blk_idx += 1;
                }""",
        "lib.rs decode loop",
    )
    replace_once(
        lib_rs,
        """    if s.inverse.reads_runs() && runs::takes_runs_compact(b) {
        let n = runs::front_compact(b, &mut s.runs, k)?;""",
        """    if s.inverse.reads_runs() && runs::takes_runs_compact(b) {
        let n = {
            #[cfg(feature = "cost-time")]
            let _t = crate::cost_probe::Timer::enter(crate::cost_probe::Stage::MtfRle2);
            runs::front_compact(b, &mut s.runs, k)?
        };
        #[cfg(feature = "cost-count")]
        crate::cost_probe::record_mtf(n, s.runs.records().len());""",
        "lib.rs decode_block_compact runs mtf",
    )
    replace_once(
        lib_rs,
        """    let n = if cooperative {
        mtf::mtf_checkpoints_compact(b, &mut s.ll, &mut s.counts, &mut s.checkpoints, k)?
    } else {
        mtf::mtf_compact(b, &mut s.ll, &mut s.counts, k)?
    };""",
        """    let n = {
        #[cfg(feature = "cost-time")]
        let _t = crate::cost_probe::Timer::enter(crate::cost_probe::Stage::MtfRle2);
        if cooperative {
            mtf::mtf_checkpoints_compact(b, &mut s.ll, &mut s.counts, &mut s.checkpoints, k)?
        } else {
            mtf::mtf_compact(b, &mut s.ll, &mut s.counts, k)?
        }
    };
    #[cfg(feature = "cost-count")]
    crate::cost_probe::record_mtf(n, 0);""",
        "lib.rs decode_block_compact col mtf",
    )
    replace_once(
        lib_rs,
        """    let start = out.len();
    if let Err(kind) = rle::unrle(inverted, out, k) {
        out.truncate(start);
        return Err(kind);
    }
    let computed = crc::crc32(&out[start..], k);""",
        """    let start = out.len();
    {
        #[cfg(feature = "cost-time")]
        let _t = crate::cost_probe::Timer::enter(crate::cost_probe::Stage::Rle1);
        if let Err(kind) = rle::unrle(inverted, out, k) {
            out.truncate(start);
            return Err(kind);
        }
    }
    #[cfg(feature = "cost-count")]
    {
        let mut rruns = 0usize;
        let mut rextra = 0usize;
        let mut idx = 0usize;
        while idx + 4 < inverted.len() {
            let b0 = inverted[idx];
            if inverted[idx + 1] == b0 && inverted[idx + 2] == b0 && inverted[idx + 3] == b0 {
                rruns += 1;
                rextra += usize::from(inverted[idx + 4]);
                idx += 5;
            } else {
                idx += 1;
            }
        }
        crate::cost_probe::record_out_bytes(out.len() - start, rruns, rextra);
    }
    let computed = {
        #[cfg(feature = "cost-time")]
        let _t = crate::cost_probe::Timer::enter(crate::cost_probe::Stage::Crc);
        crc::crc32(&out[start..], k)
    };""",
        "lib.rs finish rle1+crc",
    )

    # 3. src/open.rs: Pass1, Induction, Wiring
    open_rs = wt / "src/open.rs"
    replace_once(
        open_rs,
        """    ) -> Option<(Counts, u32, u32)> {
        // the walk's buffer, `n` bytes and its copies' 16: the queues' until the walk
        out.resize(n as usize + INLINE, 0);""",
        """    ) -> Option<(Counts, u32, u32)> {
        #[cfg(feature = "cost-time")]
        let _t_pass1 = crate::cost_probe::Timer::enter(crate::cost_probe::Stage::Pass1);
        // the walk's buffer, `n` bytes and its copies' 16: the queues' until the walk
        out.resize(n as usize + INLINE, 0);""",
        "open.rs pass1 start",
    )
    replace_once(
        open_rs,
        """        let queues = &mut out[..];
        #[cfg(not(feature = "out-scratch-flat"))]
        let queues = &out[..];
        Some(self.finish::<INDUCE, QUEUE>(&f, ns, records, n, p, limit, queues, &heads))""",
        """        let queues = &mut out[..];
        #[cfg(not(feature = "out-scratch-flat"))]
        let queues = &out[..];
        #[cfg(feature = "cost-time")]
        drop(_t_pass1);
        Some(self.finish::<INDUCE, QUEUE>(&f, ns, records, n, p, limit, queues, &heads))""",
        "open.rs pass1 end",
    )
    replace_once(
        open_rs,
        """        let mut cursors = if INDUCE {""",
        """        let mut cursors = {
            #[cfg(feature = "cost-time")]
            let _t_ind = crate::cost_probe::Timer::enter(crate::cost_probe::Stage::Induction);
            if INDUCE {""",
        "open.rs induction start",
    )
    replace_once(
        open_rs,
        """            cursors
        };
        stats.bands = self.bands.len();""",
        """            cursors
        }
        };
        stats.bands = self.bands.len();""",
        "open.rs induction end",
    )
    replace_once(
        open_rs,
        """        let xor = !lanes::fits(wide, self.lens.len(), m, bits);
        if QUEUE && !wide && m >= 65_536 && xor {""",
        """        let xor = !lanes::fits(wide, self.lens.len(), m, bits);
        #[cfg(feature = "cost-time")]
        let _t_wire = crate::cost_probe::Timer::enter(crate::cost_probe::Stage::Wiring);
        if QUEUE && !wide && m >= 65_536 && xor {""",
        "open.rs wiring",
    )

    # 4. src/open/endpoint/out_scratch_flat.rs: elim_construct, elimination, elim_seal, step/put/band counts, dump
    osf_rs = wt / "src/open/endpoint/out_scratch_flat.rs"
    replace_once(
        osf_rs,
        """        let tape = FlatSlice::create(scratch_out)?;""",
        """        #[cfg(feature = "cost-time")]
        let _t_ec = crate::cost_probe::Timer::enter(crate::cost_probe::Stage::ElimConstruct);
        #[cfg(feature = "cost-time")]
        crate::cost_probe::mark_open();
        let tape = FlatSlice::create(scratch_out)?;""",
        "osf elim_construct start",
    )
    replace_once(
        osf_rs,
        """        let (mut remaining, mut steps) = (n, 0);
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
        e.assign_bottom(stats.retained as u32);""",
        """        #[cfg(feature = "cost-time")]
        drop(_t_ec);
        #[cfg(feature = "cost-count")]
        {
            crate::cost_probe::record_open_setup(stats.retained as u32, ns, e.nodes as usize - 1);
            let words = L::STRIDE * e.nodes as usize;
            crate::cost_probe::maybe_dump_arena(
                L::STRIDE as u32,
                e.nodes,
                n,
                e.tape.v.len() as u32,
                u32::from(widest > CERTIFIED_WIDTH),
                &e.a[..words],
            );
        }
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        {
            #[cfg(feature = "cost-time")]
            let _t_el = crate::cost_probe::Timer::enter(crate::cost_probe::Stage::Elimination);
            if spirals {
                e.eliminate::<true>(&mut remaining, &mut steps);
            } else {
                e.eliminate::<false>(&mut remaining, &mut steps);
            }
        }
        stats.steps = steps;
        if e.tape.failed {
            return None;
        }
        #[cfg(feature = "cost-count")]
        {
            let mut fnodes = 0usize;
            let mut cur = L::next(e.a, 0, 0);
            while cur != 0 {
                fnodes += 1;
                cur = L::next(e.a, cur, 0);
            }
            crate::cost_probe::record_final_nodes(fnodes);
        }
        #[cfg(feature = "cost-time")]
        let _t_seal = crate::cost_probe::Timer::enter(crate::cost_probe::Stage::ElimSeal);
        e.assign_bottom(stats.retained as u32);""",
        "osf elim + seal brackets",
    )
    replace_once(
        osf_rs,
        """        let (a, m) = self.get(x);
        let (b, n) = self.get(y);
        let len = m + n;""",
        """        let (a, m) = self.get(x);
        let (b, n) = self.get(y);
        let len = m + n;
        #[cfg(feature = "cost-count")]
        crate::cost_probe::record_put(len);""",
        "osf put count",
    )
    replace_once(
        osf_rs,
        """                bands.push(Band::new(k + width, dst, code));
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = L::next(live, id, 0);""",
        """                bands.push(Band::new(k + width, dst, code));
                #[cfg(feature = "cost-count")]
                crate::cost_probe::record_band(wlen >= INLINE, wlen > 0 && wlen < INLINE);
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = L::next(live, id, 0);""",
        "osf band count",
    )
    replace_once(
        osf_rs,
        """            let w = aw.min(bw);
            assert!(w > 0 && w <= left);
            left -= w;
            taken += 1;""",
        """            let w = aw.min(bw);
            assert!(w > 0 && w <= left);
            #[cfg(feature = "cost-count")]
            {
                let kind: u8 = if x == y { 2 } else if aw < bw { 0 } else if bw < aw { 1 } else { 3 };
                crate::cost_probe::record_step(kind, w);
            }
            left -= w;
            taken += 1;""",
        "osf step count",
    )

    # 5. src/open/out_tail_tour.rs: ChaseOrWalk, Spelling, SpellSettle + tour/long/evac counts
    tour_rs = wt / "src/open/out_tail_tour.rs"
    replace_once(
        tour_rs,
        """        let Some((path, num_pages, seg_head, seg_tail, seg_tail_len)) =
            self.phase1_setup(links, root, bits, slots, widths, n, out)
        else {
            return false;
        };
        let back_top = n - num_pages * U16_PAGE_BYTES;
        self.spell_direct_no_settle(""",
        """        let Some((path, num_pages, seg_head, seg_tail, seg_tail_len)) = ({
            #[cfg(feature = "cost-time")]
            let _t = crate::cost_probe::Timer::enter(crate::cost_probe::Stage::ChaseOrWalk);
            self.phase1_setup(links, root, bits, slots, widths, n, out)
        }) else {
            return false;
        };
        #[cfg(feature = "cost-count")]
        crate::cost_probe::record_tour_setup(links.len(), num_pages);
        let back_top = n - num_pages * U16_PAGE_BYTES;
        #[cfg(feature = "cost-time")]
        let _t_sp = crate::cost_probe::Timer::enter(crate::cost_probe::Stage::Spelling);
        self.spell_direct_no_settle(""",
        "tour try_walk_direct",
    )
    replace_once(
        tour_rs,
        """        let Some((path, num_pages, seg_head, seg_tail, seg_tail_len)) =
            self.phase1_setup(links, root, bits, slots, widths, n, out)
        else {
            return SettleOutcome::NotApplied;
        };
        let back_top = n - num_pages * U16_PAGE_BYTES;
        let mut st = PageSettlement::<FUSED>::new(k, rle_runs);
        match self.spell_direct_settle(""",
        """        let Some((path, num_pages, seg_head, seg_tail, seg_tail_len)) = ({
            #[cfg(feature = "cost-time")]
            let _t = crate::cost_probe::Timer::enter(crate::cost_probe::Stage::ChaseOrWalk);
            self.phase1_setup(links, root, bits, slots, widths, n, out)
        }) else {
            return SettleOutcome::NotApplied;
        };
        let back_top = n - num_pages * U16_PAGE_BYTES;
        let mut st = PageSettlement::<FUSED>::new(k, rle_runs);
        #[cfg(feature = "cost-time")]
        let _t_ss = crate::cost_probe::Timer::enter(crate::cost_probe::Stage::SpellSettle);
        match self.spell_direct_settle(""",
        "tour try_walk_direct_settle",
    )
    replace_once(
        tour_rs,
        """        bpos / 2
    }""",
        """        #[cfg(feature = "cost-count")]
        crate::cost_probe::record_evac(bpos / 2);
        bpos / 2
    }""",
        "tour evac count",
    )
    replace_once(
        tour_rs,
        """                        ChunkHit::Long { wi: lwi, w, d: ld } => {
                            let value = long_word(&slots[w], long);
                            let end = ld + value.len();
                            if end > n {""",
        """                        ChunkHit::Long { wi: lwi, w, d: ld } => {
                            #[cfg(feature = "cost-count")]
                            crate::cost_probe::record_long_spell();
                            let value = long_word(&slots[w], long);
                            let end = ld + value.len();
                            if end > n {""",
        "tour long spell direct",
    )
    replace_once(
        tour_rs,
        """fn finish(d: usize, n: usize, out: &mut Vec<u8>) -> bool {
    out.truncate(d.min(n));
    super::repeat(n, out);""",
        """fn finish(d: usize, n: usize, out: &mut Vec<u8>) -> bool {
    out.truncate(d.min(n));
    super::repeat(n, out);
    #[cfg(feature = "cost-count")]
    crate::cost_probe::record_spelled_len(out.len());""",
        "tour spelled_len",
    )

    # Also count long spells inside spell_evac_u16_no_settle (both ChunkHit::Long and tail loop)
    replace_once(
        tour_rs,
        """                    ChunkHit::Long { wi: lwi, w, d: ld } => {
                        let value = long_word(&slots[w], long);
                        let end = ld + value.len();
                        if end > n {""",
        """                    ChunkHit::Long { wi: lwi, w, d: ld } => {
                        #[cfg(feature = "cost-count")]
                        crate::cost_probe::record_long_spell();
                        let value = long_word(&slots[w], long);
                        let end = ld + value.len();
                        if end > n {""",
        "tour evac ChunkHit::Long",
    )
    replace_once(
        tour_rs,
        """                if len == LONG {
                    let value = long_word(&slots[w], long);
                    if d + value.len() > n {""",
        """                if len == LONG {
                    #[cfg(feature = "cost-count")]
                    crate::cost_probe::record_long_spell();
                    let value = long_word(&slots[w], long);
                    if d + value.len() > n {""",
        "tour evac tail LONG",
    )

    # 6. src/lib.rs: hook decode_owned with BlockGuard for 1-worker StreamDecoder timing
    replace_once(
        lib_rs,
        """    let (crc, orig_ptr) = (b.crc, b.orig_ptr);""",
        """    #[cfg(feature = "cost-time")]
    let _blk_guard = crate::cost_probe::BlockGuard::enter_auto();
    let (crc, orig_ptr) = (b.crc, b.orig_ptr);""",
        "lib.rs decode_owned BlockGuard",
    )
    print("Patched worktree successfully at", wt)


if __name__ == "__main__":
    patch_worktree(Path(sys.argv[1]))
