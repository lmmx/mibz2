#!/usr/bin/env python3
"""Patch a throwaway v0.5.33 worktree with `--features stage-counters` hooks.

Never modifies the repository's own `src/`. Every replacement anchor must match
exactly once; otherwise this script aborts loudly so a drifted commit can never
produce misattributed counts.
"""

from __future__ import annotations

from pathlib import Path
import shutil
import sys


def replace_once(path: Path, old: str, new: str, label: str) -> None:
    """Replace an exact anchor string once in path, failing loudly if count != 1."""
    text = path.read_text()
    count = text.count(old)
    if count != 1:
        raise SystemExit(f"patch.py: anchor {label!r} in {path} matched {count} times (expected 1)")
    path.write_text(text.replace(old, new, 1))


def patch_worktree(wt: Path) -> None:
    """Inject stage_perf and StageGuard/ThreadGuard hooks into a throwaway v0.5.33 worktree."""
    here = Path(__file__).resolve().parent

    # 1. Copy stage_perf.rs and example drivers.
    shutil.copy2(here / "stage_perf.rs", wt / "src/stage_perf.rs")
    shutil.copy2(here / "stage_counters.rs", wt / "examples/stage_counters.rs")
    shutil.copy2(here / "stage_whole.rs", wt / "examples/stage_whole.rs")

    # 2. Cargo.toml: add `stage-counters = []` feature.
    replace_once(
        wt / "Cargo.toml",
        "phase-counters = []\n",
        "phase-counters = []\nstage-counters = []\n",
        "Cargo.toml feature",
    )

    # 3. src/lib.rs: expose stage_perf + bracket 1T decode, decode_block_compact, decode_owned, finish.
    lib_rs = wt / "src/lib.rs"
    replace_once(
        lib_rs,
        '#[cfg(feature = "phase-counters")]\n#[doc(hidden)]\npub mod phase;\n',
        '#[cfg(feature = "phase-counters")]\n#[doc(hidden)]\npub mod phase;\n#[cfg(feature = "stage-counters")]\n#[doc(hidden)]\npub mod stage_perf;\n',
        "lib.rs pub mod stage_perf",
    )
    # 1T decode() Huffman scan
    replace_once(
        lib_rs,
        "    let mut s = Scratch::<open::SeqRouted>::default();\n    let mut syms = block::SymBuf::default();\n    loop {\n        match sc.next_compact(syms)? {\n",
        '    let mut s = Scratch::<open::SeqRouted>::default();\n    let mut syms = block::SymBuf::default();\n    loop {\n        let ev = {\n            #[cfg(feature = "stage-counters")]\n            let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::HuffmanScan);\n            sc.next_compact(syms)?\n        };\n        match ev {\n',
        "lib.rs decode huffman_scan",
    )
    # decode_block_compact(): MTF + RLE2 (runs route and column route)
    replace_once(
        lib_rs,
        "    if s.inverse.reads_runs() && runs::takes_runs_compact(b) {\n        let n = runs::front_compact(b, &mut s.runs, k)?;\n",
        '    if s.inverse.reads_runs() && runs::takes_runs_compact(b) {\n        let n = {\n            #[cfg(feature = "stage-counters")]\n            let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::MtfRle2);\n            runs::front_compact(b, &mut s.runs, k)?\n        };\n',
        "lib.rs decode_block_compact mtf runs",
    )
    replace_once(
        lib_rs,
        "    let n = if cooperative {\n        mtf::mtf_checkpoints_compact(b, &mut s.ll, &mut s.counts, &mut s.checkpoints, k)?\n    } else {\n        mtf::mtf_compact(b, &mut s.ll, &mut s.counts, k)?\n    };\n",
        '    let n = {\n        #[cfg(feature = "stage-counters")]\n        let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::MtfRle2);\n        if cooperative {\n            mtf::mtf_checkpoints_compact(b, &mut s.ll, &mut s.counts, &mut s.checkpoints, k)?\n        } else {\n            mtf::mtf_compact(b, &mut s.ll, &mut s.counts, k)?\n        }\n    };\n',
        "lib.rs decode_block_compact mtf column",
    )
    # decode_owned(): MTF + RLE2 (runs route and column route) + fallback unrle_in_place
    replace_once(
        lib_rs,
        '        #[cfg(not(feature = "ideal-mtf"))]\n        if s.inverse.reads_runs() && runs::takes_runs_compact(b) {\n            Some(runs::front_compact(b, &mut s.runs, k)?)\n        } else {\n            None\n        }\n',
        '        #[cfg(not(feature = "ideal-mtf"))]\n        if s.inverse.reads_runs() && runs::takes_runs_compact(b) {\n            #[cfg(feature = "stage-counters")]\n            let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::MtfRle2);\n            Some(runs::front_compact(b, &mut s.runs, k)?)\n        } else {\n            None\n        }\n',
        "lib.rs decode_owned mtf runs",
    )
    replace_once(
        lib_rs,
        '        #[cfg(not(feature = "ideal-mtf"))]\n        if cooperative {\n            mtf::mtf_checkpoints_compact(b, &mut s.ll, &mut s.counts, &mut s.checkpoints, k)?\n        } else {\n            mtf::mtf_compact(b, &mut s.ll, &mut s.counts, k)?\n        }\n',
        '        #[cfg(not(feature = "ideal-mtf"))]\n        {\n            #[cfg(feature = "stage-counters")]\n            let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::MtfRle2);\n            if cooperative {\n                mtf::mtf_checkpoints_compact(b, &mut s.ll, &mut s.counts, &mut s.checkpoints, k)?\n            } else {\n                mtf::mtf_compact(b, &mut s.ll, &mut s.counts, k)?\n            }\n        }\n',
        "lib.rs decode_owned mtf column",
    )
    replace_once(
        lib_rs,
        "        let computed = rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k);\n",
        '        let computed = {\n            #[cfg(feature = "stage-counters")]\n            let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::Rle1);\n            rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k)\n        };\n',
        "lib.rs decode_owned unrle_in_place",
    )
    # column(): fallback BWT inversion
    replace_once(
        lib_rs,
        "    // in place where the kernel can (its output over `ll`), else into `rle`\n    let in_place = !cooperative && s.inverse.invert_in_place(&mut s.ll, &s.counts, orig_ptr);\n    if cooperative {\n        let cps = &s.checkpoints;\n        s.inverse\n            .invert_checkpointed(&s.ll, &s.counts, cps, orig_ptr, &mut s.rle);\n    } else if !in_place {\n        s.inverse.invert(&s.ll, &s.counts, orig_ptr, &mut s.rle);\n    }\n",
        '    // in place where the kernel can (its output over `ll`), else into `rle`\n    let in_place = {\n        #[cfg(feature = "stage-counters")]\n        let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::FallbackBwt);\n        let in_place = !cooperative && s.inverse.invert_in_place(&mut s.ll, &s.counts, orig_ptr);\n        if cooperative {\n            let cps = &s.checkpoints;\n            s.inverse\n                .invert_checkpointed(&s.ll, &s.counts, cps, orig_ptr, &mut s.rle);\n        } else if !in_place {\n            s.inverse.invert(&s.ll, &s.counts, orig_ptr, &mut s.rle);\n        }\n        in_place\n    };\n',
        "lib.rs column fallback_bwt",
    )
    # finish(): separate RLE1 and CRC
    replace_once(
        lib_rs,
        "    let start = out.len();\n    if let Err(kind) = rle::unrle(inverted, out, k) {\n        out.truncate(start);\n        return Err(kind);\n    }\n    let computed = crc::crc32(&out[start..], k);\n",
        '    let start = out.len();\n    {\n        #[cfg(feature = "stage-counters")]\n        let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::Rle1);\n        if let Err(kind) = rle::unrle(inverted, out, k) {\n            out.truncate(start);\n            return Err(kind);\n        }\n    }\n    let computed = {\n        #[cfg(feature = "stage-counters")]\n        let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::Crc);\n        crc::crc32(&out[start..], k)\n    };\n',
        "lib.rs finish rle1 and crc",
    )

    # 4. src/open.rs: Pass 1, Induction, Wiring, fallback BWT, and Open::walk fallback.
    open_rs = wt / "src/open.rs"
    replace_once(
        open_rs,
        "    ) -> Option<(Counts, u32, u32)> {\n        // the walk's buffer, `n` bytes and its copies' 16: the queues' until the walk\n        out.resize(n as usize + INLINE, 0);\n",
        "    ) -> Option<(Counts, u32, u32)> {\n        #[cfg(feature = \"stage-counters\")]\n        let _sp_pass1 = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::Pass1);\n        // the walk's buffer, `n` bytes and its copies' 16: the queues' until the walk\n        out.resize(n as usize + INLINE, 0);\n",
        "open.rs construct_capped pass1",
    )
    replace_once(
        open_rs,
        "        let mut cursors = if INDUCE {\n",
        '        let mut cursors = {\n            #[cfg(feature = "stage-counters")]\n            let _sp_ind = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::Induction);\n            if INDUCE {\n',
        "open.rs induction start",
    )
    replace_once(
        open_rs,
        "            cursors\n        };\n        stats.bands = self.bands.len();\n",
        "            cursors\n        }\n        };\n        stats.bands = self.bands.len();\n",
        "open.rs induction end",
    )
    replace_once(
        open_rs,
        "        let xor = !lanes::fits(wide, self.lens.len(), m, bits);\n        if QUEUE && !wide && m >= 65_536 && xor {\n",
        '        let xor = !lanes::fits(wide, self.lens.len(), m, bits);\n        #[cfg(feature = "stage-counters")]\n        let _sp_wire = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::Wiring);\n        if QUEUE && !wide && m >= 65_536 && xor {\n',
        "open.rs wiring",
    )
    replace_once(
        open_rs,
        "        let use_lanes = self.predecessor.is_none()\n            && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits);\n",
        '        #[cfg(feature = "stage-counters")]\n        let _sp_walk = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::ChaseOrWalk);\n        let use_lanes = self.predecessor.is_none()\n            && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits);\n',
        "open.rs fallback walk",
    )
    replace_once(
        open_rs,
        "        self.fallback.invert_runs(r, n, p, out, k)\n    }\n\n    fn invert_and_unrle_runs(",
        '        {\n            #[cfg(feature = "stage-counters")]\n            let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::FallbackBwt);\n            self.fallback.invert_runs(r, n, p, out, k)\n        }\n    }\n\n    fn invert_and_unrle_runs(',
        "open.rs OpenCells::invert_runs fallback",
    )
    replace_once(
        open_rs,
        "                    return if self.fallback.invert_runs(r, n, p, out, k) {\n                        crate::bwt::RunsInvertResult::Inverted\n                    } else {\n                        crate::bwt::RunsInvertResult::NotHandled\n                    };\n",
        '                    #[cfg(feature = "stage-counters")]\n                    let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::FallbackBwt);\n                    return if self.fallback.invert_runs(r, n, p, out, k) {\n                        crate::bwt::RunsInvertResult::Inverted\n                    } else {\n                        crate::bwt::RunsInvertResult::NotHandled\n                    };\n',
        "open.rs OpenCells::invert_and_unrle_runs cap fallback",
    )
    replace_once(
        open_rs,
        "            if self.fallback.invert_runs(r, n, p, out, k) {\n                crate::bwt::RunsInvertResult::Inverted\n            } else {\n                crate::bwt::RunsInvertResult::NotHandled\n            }\n        }\n    }\n    fn invert(",
        '            #[cfg(feature = "stage-counters")]\n            let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::FallbackBwt);\n            if self.fallback.invert_runs(r, n, p, out, k) {\n                crate::bwt::RunsInvertResult::Inverted\n            } else {\n                crate::bwt::RunsInvertResult::NotHandled\n            }\n        }\n    }\n    fn invert(',
        "open.rs OpenCells::invert_and_unrle_runs late fallback",
    )
    replace_once(
        open_rs,
        "            self.cells.invert_runs(r, n, p, out, k)\n        }\n    }\n",
        '            {\n                #[cfg(feature = "stage-counters")]\n                let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::FallbackBwt);\n                self.cells.invert_runs(r, n, p, out, k)\n            }\n        }\n    }\n',
        "open.rs SeqRouted::invert_runs cells fallback",
    )

    # 5. src/open/out_tail_tour.rs: Chase vs Spelling (1T direct) and Chase vs SpellSettle (10T stream).
    tour_rs = wt / "src/open/out_tail_tour.rs"
    replace_once(
        tour_rs,
        "        let Some((path, num_pages, seg_head, seg_tail, seg_tail_len)) =\n            self.phase1_setup(links, root, bits, slots, widths, n, out)\n        else {\n            return false;\n        };\n        let back_top = n - num_pages * U16_PAGE_BYTES;\n        self.spell_direct_no_settle(\n",
        '        let Some((path, num_pages, seg_head, seg_tail, seg_tail_len)) = ({\n            #[cfg(feature = "stage-counters")]\n            let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::ChaseOrWalk);\n            self.phase1_setup(links, root, bits, slots, widths, n, out)\n        }) else {\n            return false;\n        };\n        let back_top = n - num_pages * U16_PAGE_BYTES;\n        #[cfg(feature = "stage-counters")]\n        let _sp_spell = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::Spelling);\n        self.spell_direct_no_settle(\n',
        "out_tail_tour.rs try_walk_direct",
    )
    replace_once(
        tour_rs,
        "        let Some((path, num_pages, seg_head, seg_tail, seg_tail_len)) =\n            self.phase1_setup(links, root, bits, slots, widths, n, out)\n        else {\n            return SettleOutcome::NotApplied;\n        };\n        let back_top = n - num_pages * U16_PAGE_BYTES;\n        let mut st = PageSettlement::<FUSED>::new(k, rle_runs);\n        match self.spell_direct_settle(\n",
        '        let Some((path, num_pages, seg_head, seg_tail, seg_tail_len)) = ({\n            #[cfg(feature = "stage-counters")]\n            let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::ChaseOrWalk);\n            self.phase1_setup(links, root, bits, slots, widths, n, out)\n        }) else {\n            return SettleOutcome::NotApplied;\n        };\n        let back_top = n - num_pages * U16_PAGE_BYTES;\n        let mut st = PageSettlement::<FUSED>::new(k, rle_runs);\n        #[cfg(feature = "stage-counters")]\n        let _sp_ss = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::SpellSettle);\n        match self.spell_direct_settle(\n',
        "out_tail_tour.rs try_walk_direct_settle",
    )

    # 6. src/open/out_tail_tour/program.rs: Qbase RLE1 edit, Chase, Spelling, and CRC.
    prog_rs = wt / "src/open/out_tail_tour/program.rs"
    replace_once(
        prog_rs,
        "        let Some(end) = interval_rle::edited_length(o, n, m, root, bits) else {\n",
        '        let Some(end) = ({\n            #[cfg(feature = "stage-counters")]\n            let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::Rle1);\n            interval_rle::edited_length(o, n, m, root, bits)\n        }) else {\n',
        "program.rs edited_length rle1",
    )
    replace_once(
        prog_rs,
        "        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;\n",
        '        {\n            #[cfg(feature = "stage-counters")]\n            let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::ChaseOrWalk);\n            self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;\n        }\n',
        "program.rs record chase",
    )
    replace_once(
        prog_rs,
        "    fn emit(&self, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {\n        let mut d = 0;\n",
        '    fn emit(&self, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {\n        #[cfg(feature = "stage-counters")]\n        let _sp_spell = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::Spelling);\n        let mut d = 0;\n',
        "program.rs emit spelling",
    )
    replace_once(
        prog_rs,
        "                if d - at >= TILE {\n                    sum = crc::update_with(sum, &dst[at..d], k);\n                    at = d;\n                }\n",
        '                if d - at >= TILE {\n                    {\n                        #[cfg(feature = "stage-counters")]\n                        let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::Crc);\n                        sum = crc::update_with(sum, &dst[at..d], k);\n                    }\n                    at = d;\n                }\n',
        "program.rs emit crc tile",
    )
    replace_once(
        prog_rs,
        "        sum = crc::update_with(sum, &dst[at..d], k);\n        (d == self.len).then_some(!sum)\n",
        '        {\n            #[cfg(feature = "stage-counters")]\n            let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::Crc);\n            sum = crc::update_with(sum, &dst[at..d], k);\n        }\n        (d == self.len).then_some(!sum)\n',
        "program.rs emit crc tail",
    )

    # 7. src/placed/contiguous.rs: 10t_direct worker threads, magic_scan, huffman_scan, mtf_rle2, fallback, rle1, crc.
    cont_rs = wt / "src/placed/contiguous.rs"
    replace_once(
        cont_rs,
        "    let scan = |i: usize| {\n        let mut v = Vec::new();\n",
        '    let scan = |i: usize| {\n        #[cfg(feature = "stage-counters")]\n        let _tg = crate::stage_perf::ThreadGuard::enter(if i == 0 { crate::stage_perf::Role::Main } else { crate::stage_perf::Role::Worker });\n        #[cfg(feature = "stage-counters")]\n        let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::MagicScan);\n        let mut v = Vec::new();\n',
        "contiguous.rs candidates magic_scan",
    )
    replace_once(
        cont_rs,
        "        let (CompactItem::Block(b), _) = block::read_item_compact_with_scratch(\n            &mut br,\n            level,\n            mem::take(&mut self.syms),\n            &mut self.scan,\n        )\n        .ok()?\n",
        '        let (CompactItem::Block(b), _) = ({\n            #[cfg(feature = "stage-counters")]\n            let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::HuffmanScan);\n            block::read_item_compact_with_scratch(\n                &mut br,\n                level,\n                mem::take(&mut self.syms),\n                &mut self.scan,\n            )\n        })\n        .ok()?\n',
        "contiguous.rs plan huffman_scan",
    )
    replace_once(
        cont_rs,
        "            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;\n",
        '            let n = {\n                #[cfg(feature = "stage-counters")]\n                let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::MtfRle2);\n                runs::front_compact(&b, &mut s.runs, k).ok()?\n            };\n',
        "contiguous.rs plan mtf runs",
    )
    replace_once(
        cont_rs,
        "                    rle::plan(&buf.pre, &mut buf.runs, k).ok()?\n                }\n                crate::bwt::RunsInvertResult::NotHandled => {\n",
        '                    {\n                        #[cfg(feature = "stage-counters")]\n                        let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::Rle1);\n                        rle::plan(&buf.pre, &mut buf.runs, k).ok()?\n                    }\n                }\n                crate::bwt::RunsInvertResult::NotHandled => {\n',
        "contiguous.rs plan rle::plan inverted",
    )
    replace_once(
        cont_rs,
        "                    if !s.inverse.invert_runs(&s.runs, n, ptr, &mut buf.pre, k)\n                        || buf.pre.len() != n\n                    {\n                        return None;\n                    }\n                    rle::plan(&buf.pre, &mut buf.runs, k).ok()?\n",
        '                    let ok = {\n                        #[cfg(feature = "stage-counters")]\n                        let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::FallbackBwt);\n                        s.inverse.invert_runs(&s.runs, n, ptr, &mut buf.pre, k)\n                    };\n                    if !ok || buf.pre.len() != n {\n                        return None;\n                    }\n                    {\n                        #[cfg(feature = "stage-counters")]\n                        let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::Rle1);\n                        rle::plan(&buf.pre, &mut buf.runs, k).ok()?\n                    }\n',
        "contiguous.rs plan not_handled fallback",
    )
    replace_once(
        cont_rs,
        "        } else {\n            let n = mtf::mtf_compact(&b, &mut s.ll, &mut s.counts, k).ok()?;\n            if ptr as usize >= n {\n                return None;\n            }\n            if s.inverse.invert_in_place(&mut s.ll, &s.counts, ptr) {\n                mem::swap(&mut buf.pre, &mut s.ll);\n            } else {\n                s.inverse.invert(&s.ll, &s.counts, ptr, &mut buf.pre);\n            }\n            if buf.pre.len() != n {\n                return None;\n            }\n            rle::plan(&buf.pre, &mut buf.runs, k).ok()?\n        };\n",
        '        } else {\n            let n = {\n                #[cfg(feature = "stage-counters")]\n                let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::MtfRle2);\n                mtf::mtf_compact(&b, &mut s.ll, &mut s.counts, k).ok()?\n            };\n            if ptr as usize >= n {\n                return None;\n            }\n            {\n                #[cfg(feature = "stage-counters")]\n                let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::FallbackBwt);\n                if s.inverse.invert_in_place(&mut s.ll, &s.counts, ptr) {\n                    mem::swap(&mut buf.pre, &mut s.ll);\n                } else {\n                    s.inverse.invert(&s.ll, &s.counts, ptr, &mut buf.pre);\n                }\n            }\n            if buf.pre.len() != n {\n                return None;\n            }\n            {\n                #[cfg(feature = "stage-counters")]\n                let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::Rle1);\n                rle::plan(&buf.pre, &mut buf.runs, k).ok()?\n            }\n        };\n',
        "contiguous.rs plan column fallback",
    )
    replace_once(
        cont_rs,
        "            let sum = !crc::update_with(!0, &self.pre, k);\n            dst.copy_from_slice(&self.pre);\n",
        '            let sum = {\n                #[cfg(feature = "stage-counters")]\n                let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::Crc);\n                !crc::update_with(!0, &self.pre, k)\n            };\n            dst.copy_from_slice(&self.pre);\n',
        "contiguous.rs finish literal crc",
    )
    replace_once(
        cont_rs,
        "        let (mut src, mut end, mut at) = (0, 0, 0);\n        let mut sum = !0;\n        for &(offset, byte, extra) in &self.runs {\n",
        '        #[cfg(feature = "stage-counters")]\n        let _sp_rle = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::Rle1);\n        let (mut src, mut end, mut at) = (0, 0, 0);\n        let mut sum = !0;\n        for &(offset, byte, extra) in &self.runs {\n',
        "contiguous.rs finish fallback rle1",
    )
    replace_once(
        cont_rs,
        "            if end - at >= PAGE {\n                let tiled = end / PAGE * PAGE;\n                sum = crc::update_with(sum, &dst[at..tiled], k);\n                at = tiled;\n            }\n",
        '            if end - at >= PAGE {\n                let tiled = end / PAGE * PAGE;\n                {\n                    #[cfg(feature = "stage-counters")]\n                    let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::Crc);\n                    sum = crc::update_with(sum, &dst[at..tiled], k);\n                }\n                at = tiled;\n            }\n',
        "contiguous.rs finish fallback crc tile",
    )
    replace_once(
        cont_rs,
        "        dst[end..].copy_from_slice(rest);\n        Some(!crc::update_with(sum, &dst[at..], k))\n",
        '        dst[end..].copy_from_slice(rest);\n        {\n            #[cfg(feature = "stage-counters")]\n            let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::Crc);\n            Some(!crc::update_with(sum, &dst[at..], k))\n        }\n',
        "contiguous.rs finish fallback crc tail",
    )
    replace_once(
        cont_rs,
        "    fn worker(\n        &self,\n        data: &[u8],\n        bits: &[u64],\n        levels: &[u32],\n        k: Kernels,\n        decoder: &mut Decoder,\n    ) -> Option<()> {\n        while let Some(job) = self.take() {\n",
        '    fn worker(\n        &self,\n        data: &[u8],\n        bits: &[u64],\n        levels: &[u32],\n        k: Kernels,\n        decoder: &mut Decoder,\n    ) -> Option<()> {\n        #[cfg(feature = "stage-counters")]\n        let _tg = crate::stage_perf::ThreadGuard::enter(crate::stage_perf::Role::Worker);\n        while let Some(job) = self.take() {\n',
        "contiguous.rs Pool::worker thread guard",
    )

    # 8. src/parallel.rs: StreamDecoder scanner thread and worker thread guards.
    par_rs = wt / "src/parallel.rs"
    replace_once(
        par_rs,
        "fn scanner(shared: &Shared, rx: Receiver<Vec<u8>>, jobs: impl JobSink) {\n",
        'fn scanner(shared: &Shared, rx: Receiver<Vec<u8>>, jobs: impl JobSink) {\n    #[cfg(feature = "stage-counters")]\n    let _tg = crate::stage_perf::ThreadGuard::enter(crate::stage_perf::Role::Scanner);\n',
        "parallel.rs scanner thread guard",
    )
    replace_once(
        par_rs,
        "        let next = catch_unwind(AssertUnwindSafe(|| sc.next_compact(syms)))\n",
        '        let next = {\n            #[cfg(feature = "stage-counters")]\n            let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::HuffmanScan);\n            catch_unwind(AssertUnwindSafe(|| sc.next_compact(syms)))\n        }\n',
        "parallel.rs scanner huffman_scan",
    )
    replace_once(
        par_rs,
        "fn worker<I: super::bwt::InverseBwt>(shared: &Shared, jobs: &Jobs, k: Kernels) {\n    let mut scratch = Scratch::<I>::default();\n",
        'fn worker<I: super::bwt::InverseBwt>(shared: &Shared, jobs: &Jobs, k: Kernels) {\n    #[cfg(feature = "stage-counters")]\n    let _tg = crate::stage_perf::ThreadGuard::enter(crate::stage_perf::Role::Worker);\n    let mut scratch = Scratch::<I>::default();\n',
        "parallel.rs worker thread guard",
    )

    print(f"patched throwaway worktree cleanly: {wt}")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: patch.py WORKTREE_DIR")
    patch_worktree(Path(sys.argv[1]))
