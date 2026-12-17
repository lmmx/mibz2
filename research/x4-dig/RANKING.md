# x4 dig, 17 December 2026: ranked ideas for a 10% CPU cut on Wikidata ×4

Owner-directed run `20261217T204856Z-ac351a`: eight independent sessions, one lens each, against
v0.5.33 (`3271d52f`), Wikidata ×4 (838,800,784 B), full-buffer `decode_parallel`, in-API core-ms
(user + sys around the call), paired rounds on 4-vCPU cloud VMs, every timed arm byte-exact and
built twice (default and JCC-32B). No `src/` change, no i9 or workstation run. This page stops at
the dig stage, as directed; nothing here has been disproved by a second session yet.

Percentages are of total in-API core-ms. "Ceiling" means the stage's answer was supplied free
(oracle). "Paid" means a prototype charged with all its set-up. Ratios < 1 are savings.

## Ranked

| # | idea | measured ceiling (default / JCC-32B) | what was tested | what could still be wrong |
|---|---|---|---|---|
| 1 | **K16: destination provisioned as THP in address order, `MADV_HUGEPAGE` + `MADV_POPULATE_WRITE` frontier running ahead of the spellers** (clean-sheet) | provisioning free: 18.1% / 17.8% (oracle Z); limits P\*: 21.2% / 19.6% | **Paid W=4: 0.874 / 0.901, 10/10 rounds each** (API 0.870 / 0.907); W=1 0.946 / 0.906; byte-exact, malformed parity identical; insensitive to lookahead | The gain is kernel time on a nested-paging guest (4 KiB fault ~1.4–1.7 µs); bare-metal faults are cheaper, so the i9 share may be well under 10% (#3247's helper first-touch cut i9 wall, not CPU). Three other sessions measured simpler provisioning far smaller: whole-destination THP 0.968 / 0.966 (limits), 0.973 / 0.973 (audit, W=4 n=24; W=1 0.887 / 0.912), glibc heap THP 0.963 / 0.957 (other-fields); per-block POPULATE 0.945 / 1.014. K16's extra is the ordered frontier; nobody independent has reproduced it. Only the deferred-tour finish calls `ensure`; at ten workers the frontier is one serial claim stream. i9 THP mode (`madvise`), khugepaged and compaction behaviour unmeasured. |
| 2 | **Construction link build at a counting/walk floor** (limits, empty-gap-links) | every link free (pass1 + wire + chase): 14.9% / 14.2% (measured); whole interval-exchange (IET) free 10.5–13.8%; floor gap 17–20% (theoretical: 545 ms vs ~150–200 ms) | No mechanism. Empty-word (E0) links alone: ~5–6.5% ceiling, and a rank must still be computed per link. Implicit gap nodes (#3449/#3629 P0): 0.965 / 0.991 (empty-gap-links), 0.997 / 1.002 at n=45 (audit) | The floor ignores that links form an LF-stable partition rather than a sort; Open is already the fastest known inverter for these blocks. Needs a new algorithm, not a tweak. |
| 3 | **Fewer output codes** (output-program, other-fields, limits) | whole program path free (chase + tape + spell + CRC): **26.7% / 27.8%**; spelling free 14.4% / 15.9%; tour free 8.0% / 11.1% | Moving per-code work fails: pre-spelled spans in the planner +6.0% / +4.2% CPU, inside the chase +9.5% / +2.1%; five writer rewrites already lost (#3630) | Spelling costs ~4.2 ns per code over 106M codes wherever it runs (conserved in every placement measured). Only fewer codes cuts it, and every measured route to fewer codes costs more per code in construction than a code costs downstream. Spelling already runs at ~0.8 cycles/byte. |
| 4 | **Per-worker working set at ten workers** (limits, untested) | W=4 contention on the VM is 8–11% of core-ms, concentrated in front, construction and capture | Not tested: needs the i9 (256 KiB L2, 20 MiB shared L3; ten workers' 2–3 MiB block working sets would fill L3) | Pure inference from VM W=1 vs W=4; the i9 may show less or more. Audit saw the THP gain shrink from W=1 (0.887) to W=4 (0.973) from concurrent first-toucher stalls, the same family of effect. |
| 5 | Reading: Huffman + MTF/RLE2 front (joint-reading, limits) | both free 20.4% / 20.9% (W=4), 20.7% / 21.1% (W=1); Huffman alone 11.6% / 12.0%, front alone 6.7% / 8.1%; super-additive by ~2 points | Best mechanism, cross-stage software SMT (hide the Huffman read of block i+1 inside block i's loops): measured host capacity caps it at ~7% (only the capture chase hides much: 0.52 / 0.38) | Floors leave only ~9% reachable (Huffman 4.4 vs ~3 cycles/symbol; front 5.5 vs ~2 cycles/record). The transfer ledger prices front-like ALU levers at ~0.45× on the i9. |
| 6 | Front folded into the first pass (construct-from-entropy) | in situ 2.3% / 8.1% (W=4), 4.9% / 11.5% (W=1), noisy (±15% rounds) | Paid F2 neutral: 0.992 / 1.024 (W=4), 1.000 / 1.015 (W=1) | The shipped AVX2 `slot8` first pass is already as cheap as the fused form; the record round trip was never the cost. |
| 7 | Strip chains / E0 / paired gaps supplied by the front (construct-from-entropy, audit) | free strip chains 3.4–3.7% (JCC); combined with E0 and paired gaps ≤ ~6% if additive | #3629 M1 re-run: 1.013 / 0.992 (n=21); P0 0.997 / 1.002 (n=45) | Additivity unmeasured; below the bar alone. |

## Closed tonight (do not re-run unchanged)

- #3629 P0's −5% W=4 pass: **not reproduced** (0.997 / 1.002, n=45); real work cut ~2% (Ir −2.2%).
- Byte-per-step inversions (T-vector walk, RLBWT move structure, multi-start, psi-forward): dead by
  floor; with walk order free the gather alone is 1.02 ns/row, ~53% of today's whole decoder.
- `UFFDIO_COPY` zero-fill-free destination: 1.043 / 0.996 (kernel copy costs what fault + zero did).
- PGO, BOLT, x86-64-v3 baseline: 0–3.5%, no layout term.
- Pre-spelled output spans (planner or chase), CRC by word combination, Huffman-time admission,
  pre-build E0 excision: all paid losses or ceilings ≤ 2%.
- Content-addressed block dedup / identical-block cache: excluded as benchmark gaming (×4 is four
  identical copies), flagged independently by three sessions.

## What could be wrong with all of it

- **The VMs differ.** Audit-alignment ran on Emerald Rapids (family 6 model 207, 2.10 GHz), which
  shows *no* JCC-32B penalty (Q jcc/default 0.986–1.010); #3630's 8.7% trap was a Skylake-family
  2.30 GHz VM. Other-fields reports a 2.30 GHz host. A default-vs-JCC gap on an erratum-free host is
  layout noise, not the erratum. The i9 carries the silicon fix (#1119). Future VM claims must
  record the CPU model.
- **Provisioning numbers are guest numbers.** Nested paging inflates fault cost; the top idea is
  exactly where VM and i9 may disagree most.
- **Copy-based oracles carry a `rep movsb` artifact:** glibc `rep movsb` into fresh demand-zero
  pages adds ~0.4 µs kernel time per fault (+90–120 core-ms at ×4). Output-program controlled for it
  (`GLIBC_TUNABLES=glibc.cpu.x86_rep_movsb_threshold=4294967295`); other sessions' copy oracles
  did not.
- **Noise.** Audit saw the same single-thread decode range 1.2–1.9 s of user CPU across processes
  (neighbour contention). Effects under ~3% at n ≤ 9 are not resolved.

## Recommended: four ideas to attack

1. **K16 ordered THP provisioning.** The only paid result at the 10% line. First an independent
   session should try to disprove it on the VM (same arms, a different host, the `rep movsb`
   control), then a paired i9 screen at ×4, ten threads, v0.5.33 vs K16 and vs whole-destination
   `MADV_HUGEPAGE`, recording user/sys, minflt, AnonHugePages and the THP mode, with W=1 and W=4
   cells. That i9 run needs your authorisation; #3478's registration covers the plain-THP half.
2. **A new construction link-build algorithm.** The largest pool with no mechanism: 14–15% measured
   if every link were free, 17–20% theoretical. Attack the LF-stable-partition structure directly
   rather than pruning nodes (#3627, #3629 and P0 are exhausted).
3. **Fewer output codes.** The biggest measured pool (≈27%), governed by a conservation law (~4.2 ns
   per code wherever it runs). Only a construction that emits fewer, longer codes, or emits text order
   directly and deletes the chase, can cut it; every route measured so far costs more upstream.
4. **Per-worker working set at ten workers.** Cheapest to settle: an i9 measurement of ×4 in-API
   core-ms at 1, 5 and 10 threads on v0.5.33 shows whether per-worker work grows with occupancy. If
   it does, shrinking block working sets is a lever none of tonight's VM sessions could see.

Reading (row 5) is not recommended: its floor gap is ~9% and its best mechanism caps at ~7%.

## Sources

| lens | branch @ head | rounds |
|---|---|---|
| 1 audit-alignment | `research/x4-dig-audit-alignment` @ `0537cf46` | 3 |
| 2 construct-from-entropy | `research/x4-dig-construct-from-entropy` @ `e40abefd` | 2 |
| 3 empty-gap-links | `research/x4-dig-empty-gap-links` @ `282e1d3f` | 2 (closed at ceiling) |
| 4 output-program | `research/x4-dig-output-program` @ `9cb7387e` | 3 |
| 5 joint-reading | `research/x4-dig-joint-reading` @ `c22ee0ef` | 3 |
| 6 other-fields | `research/x4-dig-other-fields` @ `ad1fa751` | 3 |
| 7 clean-sheet | `research/x4-dig-clean-sheet` @ `003e5022` | 3 |
| 8 limits | `research/x4-dig-limits` @ `1ce546ca` | 3 |

Each branch holds `research/x4-dig/<lens>/RESULTS.md` (with a "Summary for ranking"), the idea
lists, raw paired results and reproduction scripts.
