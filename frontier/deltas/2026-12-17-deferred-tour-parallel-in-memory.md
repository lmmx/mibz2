claim: decoder-composition--deferred-tour-parallel-in-memory
by: antigravity
outcome: done
evidence: research/composition-probes/deferred-tour-parallel-in-memory/PLAN.md, research/composition-probes/deferred-tour-parallel-in-memory/README.md, research/composition-probes/deferred-tour-parallel-in-memory/findings.tsv, research/composition-probes/deferred-tour-parallel-in-memory/results/stage0_stage_attrib.txt, research/composition-probes/deferred-tour-parallel-in-memory/results/stage1_screen.tsv, research/composition-probes/deferred-tour-parallel-in-memory/results/stage2_confirm_x4_lent.tsv, research/composition-probes/deferred-tour-parallel-in-memory/results/stage2_confirm_x4_read.tsv, research/composition-probes/deferred-tour-parallel-in-memory/results/stage2_guards.tsv
verdict: clear no (STOP); do not transfer deferred interval tour to BzReader::parallel_in_memory

**Clear NO: `#3612`'s deferred interval tour does not transfer to `BzReader::parallel_in_memory`, where blocks are lent from recycled buffers and `v0.5.32` already runs fused 8 KiB RLE1/CRC (`try_walk_settle`).** Across 313 paired timed children on a 4-vCPU Xeon VM (100% byte/hash/malformed parity across 7 decomposed `TourMode` arms, anchored directly against literal `v0.5.32` `5d90372e`), neither the full deferred tour nor any isolated sub-component beat `v0.5.32` on Wikidata x4 (`838,800,784` B).

Why each `#3612` component fails when there is no 838 MB contiguous `buf.pre -> dst` copy to eliminate (stage micro-attribution on 233 Wikidata x1 Open blocks, `233/233` accepted, `12,026` RLE1 hits):
- **Consumer-side deferral (`A`)**: Appears faster at `w=1` (`0.8483x` wall vs `v0.5.32`) only by borrowing a second core (`1.0849x` CPU); serially saturates at `w=3` (`1.0971x` lent, `1.1077x` read, 0 wins) and `w=4` (`1.2201x [1.1886, 1.2524]` wall, 0/7 wins).
- **Interval-RLE1 + pure 32 KiB Tile-CRC (`C2`, zero extra RSS, hoisted speller)**: Saves `14.80 ms` in walk+CRC (`171.95 -> 157.15 ms`) but pays `+9.02 ms` `RleMeta` construction and `+7.86 ms` `edited_length` (`+2.08 ms` net). On Wikidata x4, `C2 / C0` is `0.993–1.016x` wall (`1.018–1.060x` vs `v0.5.32`), winning only synthetic 100%-RLE1 guards (`pattern-x32` `0.9590x`, `onebyte-x32` `0.9429x`).
- **Disjoint `s.rle` work+tape (`B2` vs `C2`)**: Eliminating `evacuate_to_edges_u16` saves `2.32 ms` while doubling active worker scratch adds `+21.54 ms` to construction and `+5.0–6.2%` RSS (`B` on x4: `1.065–1.085x` wall vs `v0.5.32`).
- **Safe `Program::spell` vs `v0.5.32` `spell_codes_until_long` + `copy_long_slice` (`D`/`C`/`B`)**: Costs `+7.7..+23.6 ms` due to `LONG` `memcpy` PLT calls and per-slice bounds checks.
- **Secondary observation**: Literal `v0.5.32` beat `C0` (`HEAD` + `TourMode::Stock`) by `4.4–6.1%` at `w=1,3` (`0.9557x`, `0.9388x`), flagging runtime `rle_meta` branches in `out_scratch_flat.rs`/`wire_bands` on non-deferred paths as worth auditing post-0.5.33.

No production merge (Draft PR only; `v0.5.33` untagged) and no workstation spend. Scoped dead-end row recorded in README.

Utility: 3 | Gives a clean, mechanism-dissected negative answer against literal `v0.5.32` so future work skips deferred-tour ports on lent readers and targets non-RLE1/non-copy bottlenecks instead.
