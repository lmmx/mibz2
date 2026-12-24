# Check of C-huff-2: sparse magic scan completed by end-of-block chaining (`SparseStarts`)

Independent adversarial check of one candidate from `huffman.md` (cell-huffman, wave INV1), investigation
`explore--paid-inversion-climb`. Build-free: Python 3 + numpy on the corpora and the atlas; nothing compiled,
no capture rebuilt. Pins: decoder 10ffe9de12b6 (shipped source `/home/user/scratch/pic/base/src`), corpora by
SHA-256 in section 7, repository HEAD at writing 4e78abe304. Checker's own scripts (none imports the
inventor's): `../C/scripts/huff2chk_chain.py`, `huff2chk_sched.py`, `huff2chk_price.py`; outputs in
`../C/scripts/out/huff2chk_*.json`. Search effort (about two minutes of Python CPU) is never charged; no body
here has a wall time.

**Verdict: STOP** (not refined further; a refined seeding is kept for composition only, section 6).

- Exactness of chained discovery is **checked exhaustively** on x1, x4, dev and held-out: the chained block
  starts equal the full scan's list everywhere, with zero false magics and every stream's combined CRC
  reproduced. The inventor's first UNKNOWN is closed: yes.
- The inventor's counts and arithmetic **reproduce** (431 blocks, 12 streams, 233 large; 3.60 - 0.90 - 0.13
  = 2.57 ms x1), but the stall allowance does not: "a segment is 2-5 blocks, <= 0.76 ms serial" is
  **refuted** (x4 has 7 of 181 windows without a start, giving a 13-large-block segment and a 2.13 ms serial
  chain; held-out has 94 of 347 empty windows and a 3.37 ms chain). A model of the shipped pool puts the
  stall at **0.81 ms wall median on x4 (about 2.0 ms x1)**, against the 0.5 ms x1 allowed. That makes the
  specified body's realistic saving **about -0.1 ms x1** (range -4.4 to +2.6).
- The **whole family is bounded below the bar** (PRICED): removing the entire pre-scan at zero cost is worth
  at most 3.60 ms x1 at the DRAM price, 4.05 with one thread-spawn round, and 6.43 even at the stale
  pre-AVX2 price, against 10.58. On the held-out corpus the whole pre-scan is 1.29% of the call, against a 3%
  bar. This repeats the recorded local-finish-schedule bound and the "small stage share" STOP class.

## 1. Reproduction of the candidate's counts and prices

| claim (huffman.md:172-211) | checker's value | status |
|---|---|---|
| x1: 431 blocks, 12 streams, 233 large | 431, 12 (all `BZh9`), 233 with >= 48 selectors | reproduced |
| large x1 blocks average 50.9 KB | 50.8 KB mean span (35.2-109.0 KB); file / 233 = 50.9 KB | reproduced |
| captured blocks 41-108 KB | all 233 large blocks are 35.2-109.0 KB | consistent |
| Huffman ~153 us a block x1 | 24,971,004 symbols / 233 x 1.4259 ns = 0.153 ms; held-out 0.259 ms (181.9k symbols a block) | reproduced; held-out 1.7x |
| x4 has 181 segments of 256 KiB | 181 windows, but 458 seeds (every start in a window); 7 windows without a start | count reproduced; segment claim refuted below |
| full pre-scan 3.60 ms x1 | 11,854,933 B x 0.3035 ns = 3.598 | reproduced (unmeasured, see below) |
| sparse scan 25% = 0.90 ms x1 (0.58 compute-bound) | 0.8995; 0.581 | reproduced |
| publication 431 x 0.3 us = 0.13 ms x1 | 0.129 | reproduced (floor only) |
| ceiling 2.57 ms x1 | 3.598 - 0.8995 - 0.129 = 2.569 | reproduced |
| segment 2-5 blocks, chain <= 5 x 153 us = 0.76 ms | x4: max 13 large (21 blocks), chain 2.13 ms; held-out: max 14 large, 3.37 ms; dev: 14, 3.46 ms | **refuted** |
| Plan stalls 0.5 ms x1 allowance | model median 0.81 ms wall x4 = 2.03 ms x1 (18 variants: -0.44 to +2.52 ms wall) | **not reproduced** |
| realistic ~1.5 ms x1 | -0.15 ms x1 (range -4.4 to +2.6) | **not reproduced** |

The 3.60 ms price itself is a reasonable DRAM-bound estimate, but its compute-bound alternative rests on a
mixed basis. The 0.5.33 route counters (map/prices.md:48,79; evidence report.md:28,54) give the old
`magic_scan` 23.93 ms CPU x4, 6.79 instructions and 2.47 cycles an input byte at IPC 2.75, and 2.36 ms on the
calling thread. That is compute-bound and about 2.4 ms wall. The hill-climb ratio 0.386x
(docs/journal/2026-12-20-atlas-hill-climb.md:178) compares I1b with a scalar reference that ran 3.51 GB/s on a
2.0 GHz Xeon (about 0.57 cycles a byte). That reference is not the old route kernel, so 2.48 x 0.386 / 4.881 =
0.196 ns a byte overstates I1b's compute price. On the i9 at ten threads I1b is DRAM-bound either way, and the
"2.31 if cached" figure is too high: a cached input would scan at about 0.5-0.8 ms x1. In the fresh-process
harness the input was just `read()`, so up to 20 MB of it may still be in L3. The shipped pre-scan is
therefore about 2.2-3.6 ms x1, plus a spawn round. **UNKNOWN until measured.**

## 2. Exactness: counterexample search

`huff2chk_chain.py` runs a full bit-level magic scan (all eight phases, numpy). It then walks the format from
bit 0, parsing every block header and Huffman-decoding every symbol with the real selectors and canonical
codes up to EOB. Each next item starts at the bit after EOB; an end-of-stream item is followed by its CRC,
padding and the next `BZh` header. Each stream's block CRCs are folded and compared with its stored combined
CRC. The decoder is exact: on x1, the 233 large blocks give n = **209,697,662** (`T.N["n"]` exactly) and
24,971,004 symbols (`T.N["syms"]` 24,970,771 plus one EOB a block).

| input | full-scan block / end magics | chained blocks / ends | chain == scan | false magics | combined CRCs | levels |
|---|---:|---:|---|---:|---|---|
| x1 `wikidata.bz2` | 431 / 12 | 431 / 12 | yes | 0 | 12/12 | 9 |
| x4 `wikidata-x4.bz2` (byte-identical to 4 x x1) | 1,724 / 48 | 1,724 / 48 (shifted x1 chain) | yes | 0 | (as x1) | 9 |
| dev `pic-distinct-dev.bz2` | 400 / 1 | 400 / 1 | yes | 0 | 1/1 | 9 |
| held-out `pic-distinct-heldout.bz2` | 1,110 / 1 | 1,110 / 1 | yes | 0 | 1/1 | 9 |
| synthetic: streams at levels 1, 5, 9 (Python `bz2`) | 11 / 3 | 11 / 3 | yes | 0 | 3/3 | 1, 5, 9 |

So the discovery rule is exact on every corpus the objective uses (format-definitional: libbzip2 and
`stream::Scanner` read the next magic right after EOB). Acceptance must still come only from the true chain
from bit 32: a false seed's speculative "chain" is accepted only where it lands on a true start, and there it
is the true block. The primary row, LIMIT cut, RLE1 and periodic-block questions do not arise, because
`Plan(bit, level)` is unchanged and only the provenance of `bit` changes.

Three of the candidate's stated mechanics are false for the **direct** route at 10ffe9de12b6. They are not
exactness failures, but each is unbuilt code with a cost or a refusal regime:

1. "Its Plan is discarded, as the shipped route discards a failed candidate." On the direct route, a failed
   plan returns `None` through `worker` (`placed/contiguous.rs:350`, `?`), `pool.cancel()` (:498, :508) and
   `epoch` refuses (:515), so the **whole attempt** falls back to production. Only `pooled.rs` discards. A
   false seed therefore needs a new non-cancelling path. Its cost is nil on these corpora (zero false
   magics).
2. "`valid()` unchanged." `valid()` requires the candidate list to equal the chain (:404, :415) and
   `plan.level == level` (:404). A seed in the middle of a stream has no stream header behind it, so its
   level is unknown (synthetic: 2 window seeds, 1 of them mid-stream in a level-1 or level-5 stream).
   Planning at level 9 gives the same plan for every valid block (`level9_decode_differs` 0 of 11; the level
   only bounds `orig_ptr <= 10 + 100k x level` and `n <= 100k x level`, `block.rs:577-579`, `mtf.rs:101,112`). With `valid()`
   unchanged, such inputs refuse and are decoded twice. The exact fix replaces the level equality by those
   two bounds on arrival. Every objective corpus is level 9.
3. "`budget()` uses `len x 24`." That is fine for the capacity (lazily zeroed: 1.138 GB x4, 2.18 GB held-out).
   But `workers` also needs the candidates: `limit = if eof > weight {8} else {10}` (budget.rs:39) and
   `.min(bits.len())`. The held-out margin is only weight/eof = 901.0M / 726.8M = 1.24x, and dev 1.21x, so
   any estimate of the weight from samples must stay within 20%. "Always 10" works on the objective's corpora
   (cost 0 there) and changes the worker choice elsewhere (UNKNOWN).

## 3. STOPs, prior records, novelty

- **Recorded bound, same mechanism.** research/composition-probes/local-finish-schedule/README.md:28
  (frontier/deltas/2026-12-23-local-finish-schedule.md; map/live.md:257) lists "the whole input is searched
  for block starts first" as an unnecessary ordering: "No. Each Huffman decode ends at the next start. Not
  built. The whole pre-pass is 4.8 ms of 443 at 4 workers (1.1%), 3.5 of 284 on distinct (1.2%)." That is
  the candidate's novelty fact with its binding cost already attached. The candidate does not remove that
  cost: no body that only removes pre-scan bytes can exceed the pre-scan's share.
- **STOP class repeated:** stops-a.md:821, lesson 9 "small stage share (share x cut < bar)" (L4, L80, ...).
  The whole pre-scan is about 1.1% of the x4 call and 1.29% of the held-out call, below the 3% bar.
- **Partly repeated:** lesson 17 / L61. A serial chain is the scanner station again, now one per segment,
  and it binds where segments are long (section 4). L9 (pooled scan KILL) is a different mechanism (it moved
  scan work onto workers); L49 is not relevant (no in-block speculation).
- **Novelty: recombination.** The pieces are the I1b finder on a subset of the input, `stream::Scanner`'s
  end-of-block chaining (also `valid()`'s walk, contiguous.rs:372), and speculative-plan discard from
  `pooled.rs`/`pooled_inc.rs` (incremental candidate publication). `SparseStarts` is a re-parameterisation of
  the candidate list: a subset, completed by a rule the decoder already applies. It is not a new operation.
- **duplicate_of: none.** Pool entry c3 (C-huff-1, the cell STOP) already carries this body as its "magic
  scan" family row (2.57 / ~1.5) but is a bound, not this mechanism. With this check, that row's realistic
  value becomes ~0 for the specified seeding (~1.7 refined), so c3's realistic composition moves from ~4.4 to
  ~2.9-4.6 ms x1, and its STOP is unaffected.

## 4. Charges the candidate missed (bookkeeping on the whole set)

State that keeps the result exact, charged on every block: a known start for every block (a seed, or a
publication after its predecessor's Huffman), a confirmation or refutation for every seed, a per-block
level bound check on arrival, dynamic plan and pending maps in place of `Vec<Option<Plan>>` indexed by
candidate, and the chain-order walk. The added terms:

- **Segment geometry (PRICED from the real block lists).** W = 64 KiB windows miss every start whenever one
  block covers the window. That happens in 7 of 181 windows on x4 (blocks reach 109 KB), 94 of 347 on the
  held-out corpus and 38 of 116 on dev (blocks average 91-93 KB, so a 64 KiB window catches a start only
  about 70% of the time).
- **Chain stall (MODEL, UNKNOWN in reality).** `huff2chk_sched.py` replays the shipped pool rule
  (contiguous.rs:309-333: Finish(front) first, else Plan(next) within `workers x 4` = 40). Per-block job times
  are stage prices apportioned by each block's own symbols and n (chase corrected to 29.2). Shipped model:
  131.28 ms epoch on x4, against an ideal 130.90. In the chained model a block becomes plannable only when
  its start is known; the lowest index is taken first and waiters wake after 10 us. A long segment's chain
  advances at Huffman time plus the wait for a free worker (about 0.23 ms per large block). The front crosses
  a 40-block window in about 3 ms, so 13-large-block segments stall it. Stall on x4 with the specified
  seeding: **+0.93 ms wall** (18 sensitivity variants over Huffman x0.8-1.25, finish x0.85-1.15 and wake 5-30
  us: median +0.81, range -0.44 to +2.52). Held-out: +0.30 (median +0.16, -0.49 to +1.67). Enlarging the
  window removes it (w56: -0.08 ms wall) but raises peak buffers from 44 to 58.
- **Extra buffers' first touch (MODEL).** Chained discovery plans further ahead, so the model's peak of held
  buffers rises from 25 (shipped) to 44. At the measured marginal 136 pages a buffer
  ((14,826 - 10,876) / (44 - 15), local-finish-schedule results/window-pages.txt) and 0.807 us a page
  (map/prices.md spelling decomposition), that is +2.09 ms CPU x4 = **0.52 ms x1** in a fresh process, plus
  about 10 MB of RSS. The shipped peak on the i9 is unmeasured; the VM's 44 came from ten workers on four
  vCPUs. UNKNOWN, 0-0.52.
- **Wake CPU.** 130 waits in the model, at about 5 us of futex wait and wake each, add 0.16 ms x1 on top of
  the 0.13 floor.
- **Credit the candidate did not take.** If the windows were scanned by the epoch's own threads, one of the
  route's two spawn rounds (map/code.md:118) would go: at most about 9 x 20 us serial, 0.45 ms x1. It is not
  in the candidate as written.
- CRC, RLE1, first touch of the output and the kernels: unchanged. Fallback: none on these corpora.

**Ledger (x1 ms on x4; held-out as a share of its call and as x1-equivalent = share x 352.677; `huff2chk_price.py`):**

| body | scan removed | sparse scan | publication + wakes | stall | extra buffers | ceiling | realistic |
|---|---:|---:|---:|---:|---:|---:|---:|
| as specified (W64, D256), x4 | 3.598 | 0.899 | 0.129 + 0.163 | 2.03 (0.81 ms wall) | 0.52 | **2.57** | **-0.15** [-4.4, +2.6] |
| as specified, held-out | 27.57 CPU ms | 6.89 | 0.33 + 0.17 | 1.63 | 1.76 | 0.95% (3.36) | 0.79% (2.78) |
| refined: first start at or after jD, D 256 KiB, x4 | 3.598 | 0.367 (10.2%) | 0.129 + 0.094 | 0.98 (0.39 ms wall) | 0.30 | 3.10 (3.55 with fused spawn) | **1.72** [0.1, 3.1] |
| refined, held-out | 27.57 | 4.72 (17.1%) | 0.33 + 0.08 | 0 | 0.88 | 1.06% (3.72) | 1.01% (3.57) |

## 5. Family bound (PRICED; a bound because every removable term is listed)

No body of this shape can remove more than the shipped pre-scan, together with at most one spawn round if it
fuses the scan into the epoch. On x4 that is 3.598 + 0.45 = **4.05 ms x1** at the measured DRAM stream price,
and **6.43 ms x1** even at the stale pre-AVX2 counter price (5.98 + 0.45); the shipped kernel is faster than
that one. Both are below 10.58. On the held-out corpus, 90.85 MB x 0.3035 ns = 27.57 ms CPU, or 1.29% of a
modelled 2,133 ms CPU call (x1-equivalent 4.56), against 3%. The page faults of a freshly read input are not
removable either, because they would move to the Huffman readers. A body of this shape could reach the bar
only if the shipped pre-scan cost at least 1.6x its stale scalar price, which the shipped kernel's measured
speedup excludes.

## 6. Verdict and next action

- **Verdict: stop.** The family's charged ceiling is below the bar on both corpora (section 5). The specified
  body's realistic saving is about zero once its unpriced chain stall is charged, and it repeats the
  local-finish-schedule bound.
- **Plausibility** of saving at least 10.58 ms x1 on x1 and held-out: 0.005. **Uncertainty** of the realistic
  saving: 0.5 (model, not a measurement; -4.4 to +2.6 ms x1).
- **For composition only**, the refined seeding ("first start at or after jD", D = 128-256 KiB) scans 10-21%
  of x4 and 17-34% of held-out, and is worth about 1.7 ms x1 realistically (ceiling 3.1, or 3.55 with the
  spawn round fused).
- **Refine hint / next action (cheapest falsifier):** take one i9 readback of the shipped `candidates()` wall
  at ten workers on x4 and held-out in the fresh-process harness. That figure is everything the family can
  remove. Drop the family if it is under about 1.0 ms wall on x4 (about 2.5 ms x1). Otherwise replace the
  W/D windows by first-start-after-jD seeds before any build, and replay the pool with a chain-aware window
  to measure the stall and the peak buffers.

## 7. Witness

Run from `research/explorations/paid-inversion-climb/synth/C/scripts`:

```
python3 huff2chk_chain.py x1 dev x4scan heldout synth   # ~115 s; out/huff2chk_chain_{x1,dev,x4scan,heldout,synth}.json
python3 huff2chk_sched.py                               # ~3 s;   out/huff2chk_sched.json
python3 huff2chk_price.py                               # <1 s;   out/huff2chk_price.json
```

Key outputs (printed lines, abridged):

```
x1      full_scan 431/12, chained 431/12, streams 12, levels [9], combined_crc_ok true, chain_equals_full_scan true,
        false_block_magics [], blocks_ge48_selectors 233, nsym_ge48 24971004, n_ge48 209697662
dev     400/1 = 400/1, crc ok, chain == scan, 327 large, n_ge48 294284853
x4scan  x4_is_four_x1 true, full_scan 1724/48, chain_equals_full_scan true, eos_equal true
heldout 1110/1 = 1110/1, crc ok, chain == scan, 1001 large, nsym_all 181867314, n_all 900847318
synth   streams [[1,5,true],[5,3,true],[9,3,true]], chain == scan, window_seeds 2, seeds_in_level_lt9_streams 2,
        seeds_at_stream_start 1, level9_decode_differs 0, decoded_equals_input true
sched x4  shipped epoch 131.282 ms (ideal 130.904), peak buffers 25
   win W64 D256 (as specified): seeds 458, windows 181 without start 7, large/seg max 13, chain_max 2.13 ms,
        w40 stall +0.932 ms wall, peak 44, waits 130; w56 -0.075 (peak 58); sens median +0.812 [-0.440, +2.521]
   first D256: scan 10.2%, seeds 181, large/seg max 7, chain_max 0.80, w40 +0.262 (peak 36), sens +0.393 [-0.259, +1.043]
sched heldout  shipped 208.636 ms; as specified: windows 347 without start 94, chain_max 3.365, w40 +0.296, sens +0.163 [-0.486, +1.674]
price   inventor ceiling 2.569; family_bound dram 3.598, +spawn 4.048, stale+spawn 6.433 (below_bar true);
        held-out share 0.0129; specified x4 realistic -0.146 [-4.418, 2.569]; refined x4 ceiling 3.102 realistic 1.723
```

Inputs (SHA-256): `corpora/wikidata.bz2` 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
(11,854,933 B); `corpora/wikidata-x4.bz2` 0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e;
`corpora/pic-distinct-dev.bz2` ee08edee33420801738812eb3439b84a22c7118a6cd1e3c227a6d6be40553b39;
`corpora/pic-distinct-heldout.bz2` 6f90cb6d4e337ba700100a57137d9fa454d520bd90e63ccea2a4d5b85b6e9ee5. Prices:
`tools.atlas()` `seq_read_dram_byte` 0.3035 ns (vocab/prices.md:46), `T.STAGE_MS`, `T.N`; old counters
map/prices.md:48,79 (origin/evidence:stage-counters-i9/run-20261219T092751Z report.md:28,54); buffer pages
research/composition-probes/local-finish-schedule/results/window-pages.txt. Scripts at this checkpoint:

```
5367bc8d4cb8e741ae35f327b19a20066bc1ecbad0d5e5b94fe46f1f8739ed11  huff2chk_chain.py
f5db17eb888499b7edebc15ba1a90e77f07844e461f1b13a5414b12ed8daea28  huff2chk_sched.py
006550c2de3f2ccaabf5550376ef31bc7f5b3a4c7592c00a055cbc1681ab2cfc  huff2chk_price.py
```
