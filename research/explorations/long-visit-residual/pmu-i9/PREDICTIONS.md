# bench-long-visit-pmu-i9: registered predictions and decision rule

Frozen before any timing or counter run of this recipe, at the commit that adds this file.
Research only: the recipe builds the 0.5.35 source (`de62367f`, `src/` identical to candidate
`f90814c8` and to master at registration) in a scratch copy with the research hooks of
`../setup_worktree.py` and changes nothing under `src/`, `Cargo.*` or `Justfile`. The result is an
exploratory record; it qualifies no production change.

## What is measured

The production spelling kernel `spell_codes_fast` as reached from Track P (`Program::emit` ->
`spell_program_page`) on the Open blocks of Wikidata x1 (233 blocks, 209.7 MB; x4 repeats them) and
of two distinct-block chunks (c00 and c07 of `bench/wikidata-distinct.json`, 150 blocks each, evenly
strided). Track T (`spell_direct_settle`, evacuation, `PageSettlement`) shares the same spelling
function but adds evacuation and per-tile RLE1+CRC around it; those are NOT measured here and stay
priced by the stale regression (evacuation and settle are listed unmeasured in the result).

Streams, all edited in the code tape or the per-code tables only (the kernel is untouched):

| stream | what it is | contrast it buys |
|---|---|---|
| `short` | the real tape with every LONG code deleted | the floor: same shorts, no visits |
| `real` | the real tape | the production visit |
| `long` | only the LONG codes | LONG visits with no shorts in between |
| `fix64` | `real` with every LONG copy set to 64 B | same visits and order, bytes fixed |
| `sorted64` | per 256-code page, shorts first then LONGs, all 64 B | same visits and bytes as `fix64`, entry and length branches near-perfectly predictable |
| `hot` | `real` with every LONG copy from slab offset 0 | same lengths, source always L1-hot |
| `per` | LONGs evenly interleaved among the shorts | same counts, regular spacing |

Identification (replaces the stale 3-term fit of 233 settled-walk block times): per-visit price =
(counter(real) - counter(short)) / visits(real), both on the same blocks, reps and buffers, so the
shorts cancel and nothing is regressed across correlated block totals. Control-flow price =
(counter(fix64) - counter(sorted64)) / visits. Bytes price = (counter(real) - counter(fix64)) / visits.
Perf is bracketed with `perf stat --delay=-1 --control fifo` (the `bench/kernel_bench` pattern), so
dump loading, stream building and teardown are excluded; every counter group holds at most three
programmable events beside the fixed counters (no multiplexing; `enabled` must read 100%).

Fresh pages are accounted apart: `count-warm` writes into a pre-touched buffer; `count-fresh` maps a
new anonymous region per block repeat and brackets the first touch inside the counted region, with
`cycles:u`, `cycles:k`, `minor-faults` and the #3884 RFO/L2 group (same encodings as
`research/composition-probes/direct-prefault-128k-i9/counters_rfo.py`, so the two joins). It tests no
provisioning arm; huge pages, prefault and chunked populate belong to #3884 and the output-memory
claim (#3871, #3882, `docs/journal/2026-12-22-fresh-output-matched.md` section 10).

Builds: `default` (the 0.5.35 Cargo default: inline-long kernel), `jcc32`
(`-C llvm-args=-x86-branches-within-32B-boundaries`, as every i9 kernel comparison) and `b034`
(`--no-default-features --features out-scratch-flat,par-fused`: the 0.5.34 `Program::spell`
movemask kernel) on `real` and `short` only, for the consistency check P8.

## Predictions (i9-10900K, per LONG visit, `default` build, warm; the VM's values are the prior)

| id | quantity | registered interval | if it fails |
|---|---|---|---|
| P1 | `real - short` mispredicts per visit (`br_misp_retired.all_branches`) | 1.2 to 1.8 on x1 and on both distinct chunks | below 0.8: the control-flow account is wrong on this machine |
| P2 | `sorted64 - short` mispredicts per visit | at most 0.1; cycles at most 20 | above 0.3: a second source (stores, loads) remains in the sorted kernel |
| P3 | `real - short` cycles per visit | 38 to 52 (VM: 14.4 ns at 2.73 GHz is 39 cycles, 15.7 short codes); stale unit 14.1 ns at 4.7 GHz is 66 | at or above 60: the 14.1 ns unit was right and the VM ratio is wrong; the exit/re-entry and cache terms explain |
| P4 | share of that cycle price explained by mispredicts: mispredicts x 17 cycles over cycles per visit | 0.45 to 0.80 | below 0.4: control flow is not the dominant term; name the term from G3/G4 |
| P5 | `fix64 - sorted64` cycles per visit (pure ordering, same bytes) | 0.55 to 0.80 of the `real - short` cycle price | below 0.4: bytes or loads, not branches, own the visit |
| P6 | `real - hot` cycles per visit (source locality) | at most 10 (the i9 L2 is 256 KB; VM tape+source term was 0.01 to 0.05 warm) | above 15: a source-miss term is real and a prefetch candidate exists |
| P7 | `mem_load_retired.l2_miss` per visit, `real - short` | 1.0 to 3.0, at least 80% of them L3 hits | above 4 or L3 hits below 60%: DRAM-bound visit, reprice |
| P8 | `b034 / default` for `real - short` cycles per visit | at least 1.05 (the inline-long kernel is cheaper per visit, matching the P6 vs P0 ratio 0.862 from the kernel bench) | below 1.0: the kernel is not the lever and the earlier P6 gain was layout |
| P9 | warm identified price vs the settled-walk regression: ns per visit on the i9 | between 7.5 and 12.0 (the stale 14.1 included evacuation, settle context and a 3-term fit with correlation 0.86) | above 13: the unit stands; below 6: the stale unit was mostly collinearity |
| P10 | fresh: kernel cycles (`cycles:k`) per 4 KiB page | 2,500 to 6,500 and within 10% across `short`, `real`, `long` (first touch scales with bytes, not visits) | otherwise first touch depends on the stream: account it per stream |
| P11 | fresh minus warm user cycles of `real - short` per visit | within 10% of the warm value (control-flow gains transfer to fresh output single-threaded, 98% on the VM) | more than 15% apart: the transfer claim of the VM does not hold on the i9 |
| P12 | `jcc32` vs `default`: `real - short` cycles per visit | within 5% either way | more than 8%: the visit price depends on 32 B alignment; report both |

Distinct blocks: the same intervals are registered for c00 and c07 with one change. The entry/length
split moves from 0.20/0.19 to about 0.47/0.12 (VM), so P1 may sit at its upper end and P5 near 0.8.

## Decision rule (frozen)

Visits for Wikidata x4 are 4 x 1,708,051 = 6.83 M. For each corpus and build:

- `Cw = visits x4 x (fix64 - sorted64) ns per visit / 10 threads / 143.6 ms` (warm whole-decoder
  ceiling if every LONG entry and length branch cost nothing; the two streams have the same visits,
  bytes and order of work and differ only in how predictable the branches are; 143.6 ms is the fresh
  api_s). `real - sorted64` is reported as a looser variant because it also contains the byte saving.
- `Cf = Cw x transfer`, transfer = P11's ratio, capped at 1.
- `Cpay` = what a candidate must additionally spend (extra stores, a longer spell stage, a second pass),
  priced in the same units; a candidate's net is `Cf - Cpay`.

Verdicts:

1. **Close and merge.** If `Cf` is below 0.05 on x1 and on both distinct chunks (upper CI), the
   control-flow term is below a worthwhile paid improvement. Replace the stale LONG coefficient in the
   cost map with the identified `real - short` price, record that Track T's evacuation and settle are
   unmeasured here, and merge #3877 (research only; STOP rows stay).
2. **Name a candidate.** If `Cf` is at least 0.05 and P1 and P5 hold: write the candidate (what stops
   being branched on, what it spends, its fresh transfer) and register it through the constructor-first
   gate in a new round; do not implement in this one.
3. **Explanation rejected.** If P1, P4 or P5 miss, the control-flow account is wrong: report the term
   the G3/G4 groups point to and re-open the residual (the STOP rows `long-visit-residual--control-flow-ceiling`
   stay, but its mechanism line is amended).

Scoring is mechanical (`score.py`); a miss is reported as a miss and never re-fitted.
