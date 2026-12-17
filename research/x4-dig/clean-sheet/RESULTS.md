# x4 dig, lens 7 of 8: clean sheet

Run 20261217T204856Z-ac351a. Branch `research/x4-dig-clean-sheet`. Research only: staged
copies of tag v0.5.33 (`3271d52f`), no `src/` edits on master, no i9 or queue runs.

**Host:** 4-vCPU Intel Xeon guest @ 2.1 GHz (L2 2 MiB/core, L3 260 MiB, Firecracker,
kernel 6.18, THP `madvise`), rustc as pinned by the repo. **Corpus:** `corpora/wikidata.bz2`
SHA-256 `82f65ace…29915` (11,854,933 B) x4, decoded 838,800,784 B.
**Timed call:** `placed::contiguous::budget::attempt_budget` (the direct whole-output route
that `decode_parallel` takes on the i9; its i9-only admission declines on a VM), exposed by a
one-function hook (`harness/stage.sh`). Every timed process first checks one attempt against
`mibz2::decode` byte for byte. In-API core-ms = process user+sys around the call.
**Pairing:** `harness/pair.sh` interleaves fresh processes arm by arm; each process times 3
calls, round 0 is discarded, the process median of rounds 1-2 is the sample; `score.py`
reports the median over processes and per-process paired ratios to the control.
Builds: default `cargo build --release` and JCC-32B
(`-Cllvm-args=-x86-align-branch-boundary=32 -Cllvm-args=-x86-align-branch=fused+jcc+jmp`).

Baseline on this VM (v0.5.33, W=4): ~1,690-1,730 in-API core-ms, ~435-445 ms API
(2.0 ns per output byte); W=1: ~1,675 core-ms.

## Round 1: ideas and ceilings

Idea list with best cases: [IDEAS.md](IDEAS.md) (15 mechanisms, written before measuring).

### Byte-per-step inversion family (K1 T-vector walk, K2 move structure, K3 multi-start, K5 psi-forward): killed by a free-order floor oracle

`kernels/rates.rs` records every block's L column, counts and origin through `decode_with`,
then times inversion kernels on one thread over all 431 x1 blocks
([results/r1-byte-per-step.txt](results/r1-byte-per-step.txt)):

| kernel | ns per row (one thread) | x4 core-ms implied |
|---|---:|---:|
| floor oracle: walk order given free, timed work only `out[i] = L[order[i]]` | **1.02** | ~854 |
| plain T-vector LF walk (K1) | 18.2 | ~15,000 |
| segmented 32-lane walk (K1 + K3, the crate's fallback kernel) | 2.97 | ~2,500 |
| whole current decoder, direct route, W=1 (all stages) | 1.93 ns/B | ~1,620 |

Wikidata x1: 209,706,557 rows in 431 blocks, 15,148,086 runs (13.84 rows a run); RLE1
changes almost nothing (209,700,196 B out).

Even with the LF walk order supplied for free, one byte gathered per output byte costs
~854 core-ms, more than half of the entire current decoder; adding the unavoidable reading
(~360), CRC and provisioning already reaches the current total before any LF is computed.
Any inversion that does Θ(n) data-dependent loads (K1, K2, K3, K5, q-gram doubling K-variants)
has **no positive ceiling** (< 0%), default build; the JCC-32B build was not needed because
the floor itself exceeds the budget by a wide margin. K2 (move structure) was therefore not
implemented: its step costs at least this gather plus a table probe and compare. The only
competitive inversions are word-level ones doing o(n) random work over runs (r = 0.072 n) and
retained rows (~0.127 n), which is the structure Open already is.

### K7/K8: destination provisioning

Microbenchmark `prov/prov.c` (838.8 MB fresh destination, 900 KB blocks taken in turn,
32 KiB tiles from a hot source; [prov/w4.txt](prov/w4.txt), [prov/w1.txt](prov/w1.txt), n=9/5):

| arm | W=4 cpu ms (median) | W=1 cpu ms |
|---|---:|---:|
| F demand faults (trap + zero + store) | 723.5 | 582.3 |
| P MADV_POPULATE_WRITE per block, then store | 685.3 | 510.7 |
| U UFFDIO_COPY from a hot staging tile (no zero, no trap) | 597.3 (32 KiB), 592.5 (128 KiB) | 489.4 |

Real-decoder ceiling, oracle Z (destination allocated and every page written before the
timed call; [results/r1-z-w4.txt](results/r1-z-w4.txt), n=8 processes, W=4):

| arm | cpu ms | cpu / control | wins | API / control |
|---|---:|---:|---:|---:|
| base default | 1704.2 | 1 | | 1 |
| Z default | 1392.8 | **0.8186** [0.792, 0.932] | 8/8 | 0.8325 |
| base JCC-32B | 1717.3 | | | |
| Z JCC-32B | 1412.3 | **0.8222** [0.778, 0.853] | 8/8 | 0.8223 |

Ceiling 18% (both builds): provisioning passes the 10% bar on this VM.

## Round 2: K7 paid prototype (UFFDIO_COPY destination), and why it failed

`k7/dig_uffd.rs`, `k7/arm_u.py`: the destination's page interior is registered to a
`UFFD_USER_MODE_ONLY` userfaultfd; the deferred-tour writer spells each block into a recycled
per-thread staging block, CRCs each 32 KiB tile hot, and installs every whole page into the
destination with `UFFDIO_COPY` (kernel allocates and copies, no zero-fill, no trap); block-edge
pages are stored normally after `UFFDIO_ZEROPAGE`; a server thread answers any other fault in
the range with a zero page so every route stays correct. Output byte-exact; 204k pages
installed per call, ~700 faults served.

[results/r2-u-w4.txt](results/r2-u-w4.txt) (n=8, W=4), [results/r2-u-w1.txt](results/r2-u-w1.txt) (n=4, W=1):

| arm | cpu ms | cpu / control | wins | user | sys | faults |
|---|---:|---:|---:|---:|---:|---:|
| base default W=4 | 1694.0 | | | 1332.8 | 349.1 | 209,416 |
| U default W=4 | 1762.7 | 1.0427 [1.001, 1.083] | 0/8 | 1373.9 | 374.1 | 6,918 |
| U JCC-32B W=4 (vs base JCC) | 1745.2 | 0.9962 [0.959, 1.169] | 4/8 | 1374.0 | 379.2 | 6,654 |
| base default W=1 | 1674.8 | | | 1315.1 | 362.2 | 205,898 |
| U default W=1 | 1651.8 | 0.9866 [0.941, 1.018] | 3/4 | 1366.8 | 280.6 | 2,053 |

**Killed: NO GAIN.** Cost that killed it: the in-kernel copy into a fresh page costs about
what fault + zero did (W=4 sys 374 vs 349 ms despite 97% fewer faults; W=1 saves 81 ms sys),
and staging adds ~40-50 ms user. Provisioning on this guest is per-page kernel work
(allocation, charge, PTE) plus data movement into a fresh page, which a copy pays as much as
a zero does. Split ([results/r2-provisioning-split.txt](results/r2-provisioning-split.txt)):
4 KiB touch 1.38-1.69 µs/page, THP touch 0.55 µs per 4 KiB: ~0.85 µs of each 4 KiB fault is
per-page overhead, ~0.55 µs data. Free-page reporting is not the cause (back-to-back passes
cost the same).

### Round 2, step 4: the changed mechanism (K16), from the round's surprise

Surprise: on this guest a 4 KiB fault is ~0.85 µs of per-page overhead and only ~0.55 µs of
data, and a THP touch costs 0.55 µs per 4 KiB in isolation, yet the x4-core-ms-ledger's
whole-destination `MADV_HUGEPAGE` arm (H) found no gain. The microbenchmark reproduces why:
when workers take ~900 KB blocks in turn, neighbouring workers first-touch the same 2 MiB page
at once; each faulter allocates and zeroes its own huge page and all but one are discarded.
Giving each 2 MiB span a single owner removes that
([prov/w4-thp.txt](prov/w4-thp.txt), [prov/w1-thp.txt](prov/w1-thp.txt)):

| arm (microbench) | W=4 cpu ms | sys | W=1 cpu ms |
|---|---:|---:|---:|
| F 4 KiB demand faults | 705.0 | 419.0 | 614.0 |
| H THP, blocks interleaved across workers | 581.9 | 241.8 | 450.3 |
| O THP, each 2 MiB span written by one worker | **458.6** | 124.0 | 446.6 |

**K16 (prototype, paid):** `k16/dig_thp.rs`, `k16/arm_t.py`. The destination's 2 MiB-aligned
interior is advised `MADV_HUGEPAGE`; a shared frontier provisions its huge pages exactly once
each, in address order: before spelling its interval, the deferred-tour finish calls
`ensure(lo, hi)`, which claims (one CAS per huge page) and populates
(`MADV_POPULATE_WRITE`, 2 MiB) the next unclaimed pages up to `hi` plus a lookahead of two huge
pages, waiting (yield) only if a page it needs is still being populated by another thread.
Everything is charged inside the call: advice, populate, claims, waits, the lookahead's extra
pages (released by the existing `shrink_to_fit`). Populate never alters a page already
written. Any failure (THP off, advice refused, a concurrent call holding the one slot) leaves
ordinary demand faults. Safe Rust apart from two `madvise` calls on the call's own
allocation. 402 huge pages populated per call; minor faults 209k to 5.6k.

Confirmation, W=4, n=10 processes ([results/r3b-w4.txt](results/r3b-w4.txt)); first batch n=9
([results/r3-t-w4.txt](results/r3-t-w4.txt)) agrees:

| arm | cpu ms | cpu / control | wins | API ms | API / control | user | sys | faults |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| base default | 1749.5 | | | 448.2 | | 1389.0 | 359.0 | 209,209 |
| **T default** | 1520.0 | **0.8735** [0.772, 0.988] | 10/10 | 389.9 | **0.8699** | 1372.4 | 145.5 | 5,594 |
| P default (frontier, 4 KiB pages, no advice) | 1656.7 | 0.9490 [0.864, 1.033] | 7/10 | 424.7 | 0.9549 | 1404.2 | 249.8 | 210,713 |
| base JCC-32B | 1702.2 | | | 436.2 | | 1339.7 | 359.2 | 209,323 |
| **T JCC-32B** | 1513.8 | **0.9010** [0.779, 0.953] | 10/10 | 393.4 | **0.9073** | 1381.1 | 166.6 | 5,561 |
| P JCC-32B | 1630.6 | 0.9597 [0.864, 1.003] | 9/10 | 418.5 | 0.9566 | 1382.4 | 247.1 | 210,704 |
| H JCC-32B (advice only, ledger arm as control) | 1645.6 | 0.9537 [0.832, 1.044] | 7/10 | 422.3 | 0.9479 | 1374.5 | 259.2 | 5,941 |

W=1, n=5 ([results/r3b-w1.txt](results/r3b-w1.txt)): T 0.9463 [0.891, 1.037] default (4/5),
**0.9060** [0.889, 0.946] JCC-32B (5/5); sys 323 to 170 ms.

Neither half pays alone (P ~0.95, H ~0.95); together they cut in-API core-ms by 10-13% on
this VM, almost all of it kernel time (sys 359 to 146-167 ms), with user time unchanged
within noise.

## Round 3: robustness of K16

Lookahead and waiting, JCC-32B, W=4, n=7 ([results/r3c-ahead-w4.txt](results/r3c-ahead-w4.txt)):

| arm | cpu / base | wins | API / base |
|---|---:|---:|---:|
| T, lookahead 2 huge pages | 0.9056 [0.826, 0.935] | 7/7 | 0.8909 |
| lookahead 1 | 0.8913 [0.868, 0.974] | 7/7 | 0.8971 |
| lookahead 4 | 0.8924 [0.820, 1.002] | 6/7 | 0.8844 |
| no waiting (store anyway if a needed page is mid-populate) | 0.8934 [0.814, 0.924] | 7/7 | 0.9013 |

Not sensitive to the lookahead; waits are rare at four workers (0-5k yields per call), and
the no-wait form gives the same result, so a ten-worker frontier need not spin.

Malformed input ([results/r3-malformed-parity.txt](results/r3-malformed-parity.txt)):
4 truncations and 4 bit flips of Wikidata x4, base and T builds print identical outcomes (the
attempt refuses, `mibz2::decode` reports the same error kind, block and bit). The staged
crate's `placed::` and `open::out_tail_tour` unit tests pass (30/30) on T. Peak RSS of the
driver process ([results/r3-rss.txt](results/r3-rss.txt)): 1,732,000 vs 1,734,748 KiB (+0.16%).

## Summary for ranking

| idea | measured ceiling (% of in-API core-ms, default / JCC-32B) | paid result | cost that killed it | what could still be wrong | i9 test it deserves |
|---|---|---|---|---|---|
| **K16: THP destination provisioned once per huge page, in order, from a shared frontier (advice + MADV_POPULATE_WRITE ahead of the spellers)** | provisioning oracle Z: 18.1% / 17.8% | **-12.7% / -9.9% core-ms at W=4** (0.8735 / 0.9010, 10/10 each), API 0.870 / 0.907; W=1 0.946 / 0.906; insensitive to lookahead and waiting | survives (at the 10% line under JCC-32B on this VM) | The gain is kernel time on a nested-paging guest whose 4 KiB fault costs ~1.4-1.7 µs; bare-metal faults are cheaper, so the i9 share may be well under 10% (the #3247 helper-thread first-touch reduced i9 wall but not CPU). The i9's THP availability (recorded as `madvise`) and khugepaged/compaction behaviour under ten workers are unmeasured here. At ten workers the frontier is one serial claim stream; the no-wait form exists for that. Only the deferred-tour finish calls `ensure`; other routes still first-touch on their own. | Paired v0.5.33 vs T at 10 threads on Wikidata x4, default and JCC-32B, in-API core-ms + API + sys + minflt + VmHWM, n>=16; text/random guards (small outputs never arm it); also a W=4 cell to see the share without nested paging. |
| K7: zero-fill-free destination via `UFFDIO_COPY` from a hot staging block | same oracle, 18% | 1.043 / 0.996 at W=4 (0/8, 4/8 wins); 0.987 at W=1 | the in-kernel copy into a fresh 4 KiB page costs what fault + zero did (W=4 sys 374 vs 349 ms with 97% fewer faults); staging adds ~40-50 ms user | uffd costs under ten-way contention unmeasured; needs CONFIG_USERFAULTFD and UFFD_USER_MODE_ONLY | none (superseded by K16) |
| K1/K2/K3/K5: byte-per-step inversions (T-vector walk, RLBWT move structure, multi-start, psi-forward) | **negative**: with the walk order free, the gather alone is 1.02 ns/row (~854 core-ms on x4, ~53% of the whole current decoder); segmented walk 2.97 ns/row | not prototyped (dead by floor) | Θ(n) data-dependent loads: one per output byte | the floor ran on a 2 MiB-L2 VM where a block's T fits L2; the i9's 256 KiB L2 makes every walk worse, not better | none |
| K8: MADV_POPULATE_WRITE per block on 4 KiB pages | microbench: trap share only (W=4 685 vs 723 ms) | as arm P in the decoder: 0.949 / 0.960 | per-page allocation and zeroing remain; only the trap goes | n/a | none alone (part of K16) |

Untested ideas, ranked by best case (from [IDEAS.md](IDEAS.md)): K6 identical-block cache
(75%, EXCLUDED as a benchmark artifact of four identical copies); K10 multi-symbol Huffman
tables per 50-symbol group (~5%); K12 two-cycle interleaved tour (~4.5%, Open-internal);
K9 fused Huffman-MTF-run emission (~3-4%); K5 forward walk fused with RLE1/CRC (~3-4%,
byte-per-step, dead by the floor); K13 CRC by word combination (<=2.5%); K4 bidirectional
macro-scheme decode and K14 sort-based inversion (<=0 by construction); K15 memfd/vmsplice
output (EXCLUDED: not an allocator-owned `Vec`).

What the lens concluded about inversion: from the format's guarantees, the work any decoder
must do per block is either one data-dependent load per output byte (dead: its floor alone
exceeds half the current total) or word-level work over runs and retained rows, which is the
structure Open's interval elimination and deferred tour already are. The clean-sheet lever
that survived is on the other half of "what bytes must be produced": putting 838.8 MB into a
fresh vector, where 4 KiB first touches and concurrent huge-page first touches were the cost.

## Reproduce

```sh
bash bench/corpus.sh                                   # corpora/wikidata.bz2, SHA-256 82f65ace…
S=/tmp/x4dig; H=research/x4-dig/clean-sheet
J="-Cllvm-args=-x86-align-branch-boundary=32 -Cllvm-args=-x86-align-branch=fused+jcc+jmp"
$H/harness/stage.sh v0.5.33 $S/arm-base                # control (hook + driver only)
$H/harness/stage.sh v0.5.33 $S/arm-t && python3 $H/k16/arm_t.py $S/arm-t T   # K16 (P, H: other modes)
$H/harness/stage.sh v0.5.33 $S/arm-u && python3 $H/k7/arm_u.py $S/arm-u      # K7
$H/harness/stage.sh v0.5.33 $S/arm-z && python3 $H/harness/arm_z.py $S/arm-z # oracle Z
for a in base t; do (cd $S/arm-$a && cargo build --release --example dig --target-dir $S/t-$a-def \
  && RUSTFLAGS="$J" cargo build --release --example dig --target-dir $S/t-$a-jcc); done
$H/harness/pair.sh OUT 10 4 3 base-def=$S/t-base-def/release/examples/dig t-def=$S/t-t-def/release/examples/dig \
  base-jcc=$S/t-base-jcc/release/examples/dig t-jcc=$S/t-t-jcc/release/examples/dig
python3 $H/harness/score.py OUT base-def; python3 $H/harness/score.py OUT base-jcc
# inversion-kernel rates and the free-order floor: copy kernels/rates.rs into the staged
# examples/ and run `rates corpora/wikidata.bz2 5`; provisioning microbench: prov/prov.c.
```
