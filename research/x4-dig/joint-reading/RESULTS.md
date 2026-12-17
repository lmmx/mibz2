# x4-dig joint-reading: results (lens 5, run 20261217T204856Z-ac351a)

Branch `research/x4-dig-joint-reading`. Research only: nothing in src/, no i9 or queue spend.
Baseline v0.5.33 (3271d52f), staged by `stage.py` (git archive, then timers and a record/replay
oracle). Corpus corpora/wikidata.bz2 (SHA-256 82f65ace…29915) x4 = 838,800,784 B. The timed call
is the #3481 direct placement (`placed::contiguous::budget::attempt_budget`), which
`decode_parallel` runs on the i9 cell; its i9-only admission declines on this VM, so the driver
calls it directly (as the 17 Dec ledger did). Every timed round's output is compared byte for
byte with `mibz2::decode_parallel` (all rounds exact). In-API core-ms = process user+sys
(getrusage) around the call. VM: 4 vCPU Xeon @ 2.10GHz (48 KiB L1d, 2 MiB L2), W=4.
Builds: default `cargo build --release`, and JCC-32B (`-x86-align-branch-boundary=32
-x86-align-branch=fused+jcc+jmp`). Paired runs: 7 cycles, each (build, arm) a fresh process
of 3 rounds (round 0 discarded, median of rounds 1-2), arm order reversed on even cycles.

## Round 1: oracle ceilings (results/ceilings-w4.txt, score in ceilings-w4.score.txt)

Oracle arms replay each block's own recorded symbols (H: Huffman read skipped) and/or run
records (F: `runs::front_compact` skipped) by zero-copy swap; C also skips the candidate
search. Medians, paired ratios vs `none` [min, max] over 7 cycles:

| build | arm | in-API core-ms | core ratio | API ms | API ratio | core saved |
|---|---|---:|---|---:|---|---:|
| default | none | 1813.8 | 1 | 462.6 | 1 | -- |
| default | H | 1601.8 | 0.884 [0.875, 0.908] | 409.7 | 0.888 | **11.6%** |
| default | F | 1685.9 | 0.933 [0.895, 0.989] | 432.8 | 0.935 | **6.7%** |
| default | HF | 1440.7 | 0.796 [0.777, 0.828] | 368.0 | 0.801 | **20.4%** |
| default | HFC | 1416.7 | 0.795 [0.765, 0.803] | 360.0 | 0.796 | 20.5% |
| JCC-32B | none | 1823.2 | 1 | 467.0 | 1 | -- |
| JCC-32B | H | 1611.3 | 0.880 [0.859, 0.912] | 413.7 | 0.885 | **12.0%** |
| JCC-32B | F | 1649.2 | 0.919 [0.871, 0.930] | 423.7 | 0.924 | **8.1%** |
| JCC-32B | HF | 1441.7 | 0.791 [0.736, 0.846] | 367.2 | 0.786 | **20.9%** |
| JCC-32B | HFC | 1403.9 | 0.776 [0.732, 0.809] | 357.7 | 0.769 | 22.4% |

Stage timers in `none` (thread CPU): Huffman 218-220 ms (12.0%), front 166-169 ms (9.2%).

Readings:
- **Every MTF/RLE2-only mechanism is capped below 10%**: the front-free oracle saves 6.7% /
  8.1%. Even crediting the front's whole timer (9.2%, i.e. ignoring that the oracle's replayed
  records arrive cold), it stays under 10%. This kills SP's overlap (it can hide at most the
  shorter chain, the front), FF (fold), CF, DC and LB as standalone 10% levers.
- **Huffman-only mechanisms are capped at 11.6% / 12.0%**: reaching 10% would need ~85% of the
  Huffman read removed or hidden. Only NX (hiding Huffman under another stage) has headroom in
  principle.
- **Joint ceiling 20.4% / 20.9%** (super-additive by ~2 points: in H alone the front reads a
  cold replayed SymBuf, +10 ms front; in F alone construction reads cold records). A joint
  mechanism must remove about half of both stages' work to reach 10%.
- Candidate search: HFC - HF = 0.1% / 1.5%, within noise; no lever.

## Round 1: NX mechanism probe (can Huffman hide under the spelling stage?)

NX is the only listed mechanism whose stage ceiling clears 10% (Huffman-free 11.6/12.0%), but
only if nearly all of the Huffman read hides under another stage. `stage_nx.py` measures how
much *can* hide in the shipped spell loop (`Program::emit`/`spell`, ~21% of core-ms): a
synthetic chain with the shipped fast path's shape (10-bit peek into a 4 KiB u32 LUT, K<=3
packed 4-byte store, shift, an unconditional MSB-first refill every 4 lookups; 64 KiB private
stream and ring) is run for each program block's real lookup count (symbols / 2.08), either
after the block's spelling (S) or threaded through the spell loop's 16-code groups (I: a fixed
number of 4-step batches a group, remainder after). Output untouched and checked exact.

Run 2 (results/nx-overlap-w4-r2.txt, 9 paired cycles x 4 timed rounds; deltas vs none, median
[min, max]; `finish` = thread-CPU around the program finish, where S/I add their work):

| build | arm | finish delta ms | in-API core delta ms | hidden (S-I)/(S-none), finish timer |
|---|---|---:|---:|---|
| default | S (standalone) | +159.5 [154.0, 176.0] | +163.2 | |
| default | I (interleaved) | +123.1 [93.3, 135.9] | +133.0 | **0.24** (per-cycle median; S-I 37.7 ms [25.3, 66.1]) |
| JCC-32B | S | +162.0 [142.9, 191.2] | +169.4 | |
| JCC-32B | I | +118.9 [107.6, 143.3] | +112.9 | **0.27** (S-I 41.7 ms [14.7, 83.6]) |

Calibration: the synthetic chain costs ~160 ms where the real Huffman read costs ~225 ms
(0.7x), so the per-group load is below the real one; the hidden fraction is if anything an
upper bound. Run 1 (3-round processes, results/nx-overlap-w4.txt) agreed in sign but was too
noisy on whole-process core-ms to read (host contention; paired deltas -100..+650 ms).

**Verdict NX (spell-loop host): dead.** The spell loop hides only ~25% of a Huffman-shaped
chain: 0.25 x 12% = ~3% of in-API core-ms at best, before paying a resumable Huffman decoder
(state spilled across ticks), a next-block-before-finish schedule and a second live symbol
buffer. **Killing cost:** the host loop is itself issue- and branch-bound (the per-group
`while mask != 0` loop mispredicts and squashes younger interleaved work; stores compete), so
it has about a quarter of a Huffman chain's cycles free.

### Changed mechanism NX2: host the chain in the capture's 8-lane pointer chase

Killing cost above: the spell loop has no idle issue capacity. Changed mechanism: thread the
same chain through a latency/MLP-bound loop, the capture's `run_out_u16_v2_fast` (8 lanes x 32
steps of dependent loads over a multi-MiB `links` table), `stage_nx2.py`. Arms: S (after the
chase), I (one burst per 256-load chase round), J (one 4-lookup batch every ~k chase steps,
fixed-point paced). Results/nx2-chase-w4.txt, 9 paired cycles x 3 timed rounds; `host` =
thread-CPU around `chase_pages` (none: ~169 ms default):

| build | S delta | I delta | J delta | hidden, I | hidden, J (per-cycle median [min, max]) |
|---|---:|---:|---:|---:|---|
| default | +168.6 ms | +154.2 ms | +87.0 ms | 0.12 | **0.52 [0.11, 0.64]** |
| JCC-32B | +159.9 ms | +151.0 ms | +101.7 ms | 0.03 | **0.38 [0.19, 0.65]** |

The burst form hides nothing (a 256-load chase round is longer than the reorder window; the
burst overlaps only at round edges). Fine pacing hides 38-52%. Whole-process core-ms deltas are
too noisy on this host to read (results/nx2-chase-w4.delta.txt).

**Verdict NX (both hosts): dead as a 10% lever.** Hidden work is bounded by the host's own
length: the chase is ~165 ms of thread-CPU and absorbs ~60-90 ms; the spell loop absorbs
~40 ms. Both together hide ~100-130 ms of a ~225 ms Huffman read (5.5-7% of in-API core-ms)
**before** paying for a resumable Huffman decoder (its registers spilled at every tick), a
schedule that decodes block i+1 while block i is captured/spelled, and a second live symbol
buffer. **Killing cost:** host capacity, not latency: no stage on the worker is both long
enough and idle enough to swallow ~12% of core-ms of L1-latency work.

## Round 2: where the Huffman read's cost sits, and a third NX host

Surprise from round 1: the synthetic fast-path chain costs ~0.7x the real read. `stage_hd.py`
times the block header (bit map, selectors, delta code lengths, both LUT builds) inside the
compact read and counts slow-path entries. Two processes (default build, W=4): Huffman
254-268 ms, of which header + table builds **39.4-41.6 ms (15.5%, ~2% of in-API core-ms)**;
**682,116 slow-path entries** per x4 decode (sub-LUT codes over 10 bits, EOB, symbol 256: about
1.4% of the ~48 M lookups). So ~80% of the read is the batched fast path plus per-selector-run
set-up and tails. No Huffman sub-cost is anywhere near 10%: table-build ideas (BH) and
long-code ideas are capped at ~2% and <1%.

### NX3: construction wiring as host (stage_nx3.py; results/nx3-wire-w4.txt, 5 paired cycles)

Paced (J) through `wire_fwd_edges`/`wire_xor_edges` bands (the OutQ-to-edges scatter of the
construct finish, ~94-104 ms of thread-CPU on the 932 blocks that wire):

| build | S delta | J delta | hidden (per-cycle median [min, max]) |
|---|---:|---:|---|
| default | +162.0 ms | +142.5 ms | **0.06 [0.02, 0.13]** |
| JCC-32B | +164.2 ms | +147.7 ms | **0.08 [-0.05, 0.18]** |

The wiring is a streaming SIMD copy: issue/store-bound, no room. With the spell loop (~40 ms
absorbable) and the chase (~60-90 ms), the measured host capacity for a cross-stage reader is
**~110-140 ms, 6-8% of in-API core-ms, as an upper bound before the resumable reader's own
costs**. Only the latency-bound chase is a good host, and it is short. (Endpoint induction is
untested as a host; it would need ~200 ms of free capacity at the chase's 40-50% efficiency,
i.e. a 400 ms latency-bound loop, which the ledger's whole construct finish (~333 ms, wiring
included) does not have.)

## Round 3: the last candidate host, endpoint elimination

The NX3 note above priced induction by length alone. Measured instead: `stage_nx4.py` paces
the same chain through `FlatSliceElim::eliminate` (the flat route's endpoint elimination: one
dependent linked-list chain, ~209 ms of thread-CPU on 932 blocks), by rows eliminated.
results/nx4-elim-w4.txt, 5 paired cycles x 3 timed rounds:

| build | S delta | J delta | hidden (per-cycle median [min, max]) |
|---|---:|---:|---|
| default | +157.7 ms | +175.3 ms | **-0.09 [-0.12, -0.03]** |
| JCC-32B | +159.7 ms | +176.3 ms | **-0.13 [-0.14, -0.06]** |

Interleaving costs *more* than running the chain separately: elimination is latency-bound
but its list-surgery branches (`aw <= bw`, `aw == bw`, spiral tests) are data-dependent, so
each mispredict squashes the younger interleaved Huffman work too, and the extra live state
crowds the loop.

**NX closed.** Host-timer hidden fractions of a paced Huffman-shaped chain on the worker's
four big loops: spell 0.24 / 0.27, capture chase 0.52 / 0.38, wiring 0.06 / 0.08,
elimination -0.09 / -0.13 (default / JCC-32B). Absorbable capacity in all four together is
~40 + ~75 + ~8 + 0 = **~125 ms, ~7% of in-API core-ms**, against a ~225-260 ms read, before the
resumable reader's own costs. Only a long, latency-bound, **predictable** loop hosts well
(the 8-lane chase), and the worker has one, of ~165 ms.

### W=1 cross-check of the round-1 ceilings (results/ceilings-w1.txt, 7 paired cycles)

One worker, same binaries and arms (`ceilings-w1.score.txt`); far less host noise:

| build | H (Huffman free) | F (front free) | HF (both) |
|---|---:|---:|---:|
| default | 12.4% [0.865, 0.900] | 8.3% [0.892, 0.931] | 20.7% [0.763, 0.803] |
| JCC-32B | 11.6% [0.864, 0.907] | 7.9% [0.886, 0.942] | 21.1% [0.771, 0.809] |

(core saved; paired core ratio [min, max].) The W=4 shares hold at W=1: the reading share is
per-block work, not contention.

## Summary for ranking

Lens: joint reading (Huffman + MTF/RLE2 front + candidates), v0.5.33, Wikidata x4, VM W=4 and W=1
(W=1 cross-check above). In-API core-ms, paired; every timed round byte-exact. Percentages are
of total in-API core-ms. No i9 or queue spend; no src/ change.

**Bottom line: the reading lens holds ~20-21% of in-API core-ms, but no mechanism found or on
record removes half of it. Single-stage ceilings are 6.7-8.1% (front) and 11.6-12.0% (Huffman);
the one mechanism whose stage ceiling cleared 10% (hiding the Huffman read inside other worker
loops) is capped by measured host capacity at ~7%. Nothing here deserves an i9 mechanism run.**

| idea (one line) | measured ceiling, default / JCC-32B | paid result | killing cost | what could still be wrong | i9 test it would deserve |
|---|---|---|---|---|---|
| Lens ceiling: Huffman + front free (HF oracle) | 20.4% / 20.9% at W=4; 20.7% / 21.1% at W=1 (HFC with candidates 20.5% / 22.4%) | (oracle) | -- | VM shares; the transfer ledger prices front-like ALU levers at ~0.45x on the i9, scanner-like Huffman at ~1.0x, so the i9 reading share is likely smaller | stage.py arms none/H/F/HF on the i9 cell, to price the reading share there (cheap, oracle only) |
| SP: software-pipelined Huffman(k+1) / front(k) in one loop | <= F: 6.7% / 8.1% (the overlap can hide at most the shorter stage) | not prototyped (killed by ceiling) | ceiling: the front-free oracle is below 10%; both stages are issue-bound (~25 instructions a lookup, ~26 a record), so even F is optimistic | the F oracle replays cold records (front timer is 9.2%); still < 10% | none |
| NX: thread the Huffman read of block i+1 through block i's worker loops (cross-stage software SMT) | stage ceiling H: 11.6% / 12.0%; **mechanism ceiling ~7%** (measured host capacity) | synthetic Huffman-shaped chain hidden fractions (host thread-CPU, paced): spell 0.24 / 0.27, capture chase 0.52 / 0.38, wiring 0.06 / 0.08, elimination -0.09 / -0.13 | host capacity: only the 8-lane chase (~165 ms) is long, latency-bound and predictable; spell and wiring are issue/store-bound, elimination's branches squash interleaved work | synthetic chain = 0.7x the real read's cost and has no slow paths; a real resumable reader adds spills, a block-ahead schedule and a second symbol buffer (all would lower it further); hidden fractions noisy per cycle (min..max 0.1-0.65 on the chase) | none (a chase-only host, ~4%, would first need a real resumable reader on the VM) |
| FF: fold the front into the construction's OutQ fill (mtf-fold revival) | <= F + record traffic: < 10% | not prototyped (killed by ceiling) | ceiling; also the shipped fold is wired only into the old `decode_owned` path, not the qbase route | its earlier -7.6% worker CPU (older pipeline) came mostly from A5+A6a, now a smaller share | none |
| Huffman header/table-build reduction (BH) | <= header share: 15.5% of the read, ~2% of total (stage_hd.py) | not prototyped (killed by ceiling) | ceiling | -- | none |
| Candidate-search removal (CE) | HFC - HF: 0.1% / 1.5% (noise) | not prototyped | ceiling | -- | none |

Untested ideas, ranked by best case (all below the 10% bar by their measured bounding oracle):
1. FF, fold front into OutQ fill: 3-5% best case (bounded by F 6.7-8.1% plus record traffic).
2. CF, chunk-fused front (front on each L1-hot 1 KiB Huffman chunk, no SymBuf round trip): ~1.5-2.5%.
3. DC, deferred byte counts (drop the per-record store-forwarded `cnt[c] +=` from the front): ~2%.
4. BH, lazy/partial table builds: <= ~2% (header share measured).
5. CE, candidate search removal: <= ~1.5% (measured, noisy).
6. LB, LUT-carried literal/RUNB bitmaps replacing front Pass 1: ~0.5-1%.
Discarded with reasons (IDEAS.md): RUN-digit LUT absorption (does not escape #30), recency/dated
MTF on Wikidata (does not escape #3505/#3510), producer/consumer thread split (adds CPU), wider
records, rank-keyed construction (invalid).

Composition note for the ranking: the front and Huffman removals are super-additive by ~2 points
(HF 20.4% vs H + F 18.3%), because each single-stage oracle leaves the other stage reading a
cold replayed buffer. A cross-lens composition that removes reading work *and* shortens the
stage that consumes its output should be priced against HF, not H + F.

## Pins and reproduction

- Baseline: tag v0.5.33 = 3271d52f; harness: `stage.py` (oracles, timers), `stage_nx.py`
  (spell host), `stage_nx2.py` (chase host), `stage_nx3.py` (wiring host), `stage_nx4.py`
  (elimination host), `stage_hd.py` (Huffman decomposition), `driver.rs`, `run.sh`,
  `score.py`, `delta.py`, `hidden.py`. Binary SHA-256 prefixes are in each results header.
- rustc 1.99.1 (58cf8f9c3 2026-10-13), cargo 1.99.1 (5f94df478 2026-08-27); VM: 4 vCPU Intel Xeon @ 2.10GHz, 1 thread/core,
  48 KiB L1d, 2 MiB L2, 15 GiB RAM.
- Corpus: corpora/wikidata.bz2, SHA-256 82f65ace0731962d… (bench/corpus.sh), x4 in memory.

```sh
git archive v0.5.33 | tar -x -C BASE
python3 -B research/x4-dig/joint-reading/stage.py BASE ORACLE
(cd ORACLE && cargo build --release --example jr --target-dir ../t-def)
(cd ORACLE && RUSTFLAGS="-Cllvm-args=-x86-align-branch-boundary=32 -Cllvm-args=-x86-align-branch=fused+jcc+jmp" \
   cargo build --release --example jr --target-dir ../t-jcc)
BUILDS="def=t-def/release/examples/jr jcc=t-jcc/release/examples/jr" \
   research/x4-dig/joint-reading/run.sh OUT 7 4 none H F HF HFC
python3 -B research/x4-dig/joint-reading/score.py OUT
# hosts: python3 -B stage_nxN.py ORACLE NXN; arms none S I|J; hidden.py OUT J host_ms
```
