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
