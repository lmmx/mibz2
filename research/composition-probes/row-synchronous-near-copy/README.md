# Row-synchronous near-copies in Open's once-used residual

- **Investigation:** `decoder-composition--row-synchronous-near-copy` (across `grothendieckian-synthesis`)
- **Mechanism:** `row-synchronous-copy-census`
- **Protocol frozen** on 8 December 2026 at base `origin/master` `3d7edebbb576c9a0189508f50d58f3b1646bb639`, before any checker code or corpus measurement.

## Frozen pre-data protocol

### 1. Question

`residual-square-tails` (#2783, branch head `0cafb667`) placed periodicity: no operation that generates bytes from a period `p <= 256` of order `>= 2` can remove more than 4.86% of Open's held-out `U_1` visits. It left one structure standing. Near-copies at a distance of order `>= 1.5` hold 17.5% of `U_1` visits against 6.2% in a shuffled null, mostly entity IDs (68.7%) and UTF-8 (46.3%). Its next step reads: state any generating operation on `U_1` as a copy or dictionary operation at distance, priced against `residual-visit-contraction`'s load-conservation wall.

That wall (`research/composition-probes/residual-visit-contraction/RESULTS.md` §4) says a residual contraction must pay strictly less than one random load per two or more eliminated walk hops, without `O(m)` remapping or `LONG` spelling copies. The reason a copy does not escape it for free: a copy supplies bytes, but the walk also needs the **row** it lands on, and Open's walk visits each kept row once per block, so composing `edges` to learn a destination costs as many loads as it saves.

There is one way a copy can supply rows as well as bytes. Suppose the target stretch's walk rows follow the source stretch's rows at a constant offset: `v[i+s] = v[j+s] + delta` for `s = 0..t`, including the destination row `v[i+t]`. The source was walked less than 256 bytes earlier, so its rows sit in a short ring of recent rows (sequential and L1-resident). The decoder can then replay the copy: emit the bytes from its own recent output, read the rows from the ring, and add `delta`. Call such a copy **row-synchronous**. Its only random load is the one that tells the decoder a copy starts here.

This investigation settles one question: **how many walk hops can near-copies within 256 bytes remove from Open's held-out `U_1` visits, first with bytes alone (an unpriced ceiling) and then when the copy must also supply its rows by constant-offset replay (the priced form)?**

### 2. Material drawn on (paths and pins)

mibz2 `0cafb667296c940b6b5f79b1c95aa133a3ed88d4` (`residual-square-tails`, PR #2783):
- `research/synthesis/residual-square-tails/checker/src/reused.rs`: block loader, BWT column, induced system `S_16` (`kept`, `g_fl`, `len_fl`), the `U_1` mask (`top_3gram` one-use return words) and the syntactic classifier, reused unchanged. It carries the run-floor record's loader and theorems.
- `research/synthesis/residual-square-tails/README.md`: the parity figures (E1) and the order-`>= 1.5` observation.

mibz2 `3d7edebb`:
- `research/composition-probes/residual-visit-contraction/RESULTS.md`: the load-conservation wall (§4), `F1_lit_k2_t2_d1k` (37.6% of all visits in an oracle, 2 KiB per block) and its paid scoped obstruction.
- `frontier/dead-ends.tsv` row `permutation-product-discovery--cross-block-return-word-reuse` (whole-word reuse across blocks; this investigation stays inside one block and within 256 bytes).
- `frontier/atlas/products/2026-12-02-selective-partial-contraction.md` (shortcut words keyed by row; their fallback obstruction on `U_1`).

Prior attempts at the operation (a copy from recent output that also supplies the walk's next state) were searched with `frontier.py evidence` for `near-copy`, `residual-visit`, `dictionary` and `cost wall`. The closest is `residual-visit-contraction`'s `V2`/`V3` 1-hop pre-wire, which obtains each destination by composing `edges` and so meets the wall. The ring-replay route, which takes destinations from rows already walked, was not found.

### 3. Definitions

Per Open-admitted block, the induced system `S_16` has kept rows indexed `a in 0..m` in row order, a successor `g_fl[a]` and a word length `len_fl[a]`. The walk from the row of `orig_ptr` gives visits `i = 0..V` with rows `v[i]`, byte starts `k[i]` and words `w[i] = x[k[i]..k[i+1])`; they partition the text (checked, E1). A visit is a `U_1` visit when `k[i]` lies in `U_1`. `D = 256`.

- **Byte copy `N`.** An operation at visit `i` with distance `1 <= d <= D` and length `t >= 2` visits exists when `x[k[i]..k[i+t]) = x[k[i]-d..k[i+t]-d)` (LZ77 semantics; overlap allowed). It removes the hops of visits `i+1..i+t-1`, but it does not say what row `v[i+t]` is.
- **Row-synchronous copy `P`.** An operation at visit `i` with source visit `j < i`, `k[i] - k[j] = d <= D`, and `t >= 2` exists when, for every `s = 0..t-1`, `len_fl` of `v[j+s]` equals that of `v[i+s]` and the bytes agree as in `N`; and, for every `s = 0..t`, `v[i+s] - v[j+s] = delta`, with `delta = v[i] - v[j]`. When `j + s >= i` the source row is itself a row produced by the same operation, as in LZ77 overlap. Replaying it is exact by construction: rows come from the ring plus `delta`, and bytes from the output.
- **Cost model (from the wall).** An operation is charged **one random load**, the load that reveals it starts at `v[i]` and gives `(d, t)`. It removes `t - 1` walk hops. Its **net** saving is `t - 2` random loads. Ring reads and output copies within 256 bytes are charged as L1-resident and not counted against the wall here (stated as an assumption, not measured).
- **Parse.** A set of non-overlapping operations over the visit sequence. The census computes the **exact optimum** by dynamic programming over visits, for each objective below, not a greedy parse. A prefix of a valid operation is valid, so the per-start maximum length `T(i)` suffices.

Objectives, each restricted to operations whose `t` visits all start in `U_1` (`U_1`-wholly) and, separately, over all Open visits:
- `G_N`: maximum gross hops removed by `N` operations, `sum (t - 1)`. Unpriced ceiling.
- `G_P`: maximum gross hops removed by `P` operations.
- `F_P`: maximum net loads saved by `P` operations, `sum (t - 2)` over operations with `t >= 3`. This is the priced figure.

### 4. Form of result sought

Type **(b) or (c)**: an exact census with the optimum over all parses in this operation model, giving either a bridge with a paper estimate against Open's visits, or a precise obstruction with its witness. There is no wall timing, no constructor and no `src/` or `bench/` edit.

### 5. Checks

- **E0 (synthetic, 0 mismatches required):**
  - The DP optimum equals brute-force enumeration of every parse, on all visit sequences built from exhaustive binary words `n <= 10` and seeded random BWTs (`n <= 64`, alphabets 2 to 6), for each objective.
  - The `T(i)` computation (per-distance match runs and row-offset runs) equals a direct pairwise check on the same inputs.
  - **Replay exactness:** a reference decoder that walks `g_fl` but executes the optimal `P` parse by ring replay (`rows = ring + delta`, bytes from output) reproduces the text and the full row sequence exactly on every synthetic input.
- **E1 (parity):** pinned `wikidata.bz2` (SHA-256 `82f65ace…c29915`), 233 Open-admitted blocks, 117 train and 116 held-out. Held-out must reproduce `U_1` = 17,720,930 B, 13,525,480 Open visits and 8,485,986 `U_1` visits exactly, and the visit words must partition each block.
- **E2 (real replay):** on every held-out block the optimal `F_P` parse, replayed by the reference decoder, reproduces the block text and row sequence exactly.
- **E3 (null for `N`):** the `G_N` census is repeated on #2783's shuffled-`U_1` null (same seed rule), which keeps visit cuts and letter frequencies and removes sequential structure.

### 6. Frozen decision rule (held-out, `U_1`-wholly, `D = 256`)

Let `V_U1` = 8,485,986, `f_P = F_P / V_U1`, and `g_N = G_N / V_U1`.
- **BRIDGE** if `f_P >= 10%`. A paper estimate against Open's visits is written, with the constructor question (detecting row-synchronous starts in row space) stated, and an idea claim for a bounded probe may be opened in `decoder-composition`.
- **OBSTRUCTION** if `f_P < 2%`. Near-copies within 256 bytes cannot supply their own rows on Open's residual; the gap `g_N - f_P` is recorded as the share the wall withholds, and no claim is opened.
- **SCOPED** otherwise: the census is recorded with the classes and offsets that carry it, and no claim is opened.

Reported alongside, not part of the rule: train; all Open visits; `G_P`; the distribution of `t`, `d` and `|delta|`; and per class (GUID, entity IDs, numeric/time, UTF-8, ASCII text, JSON punctuation).

### 7. Budget

One working session on one cloud host (4 vCPUs), at most three hours of wall time for checker and census together. Wikidata only.

---

## Results (after the freeze; protocol commit `9d5a7060`)

Checker: `checker/` (`#![forbid(unsafe_code)]`; `cargo run --release -- selftest`, then `census WIKIDATA.bz2 data`). Raw tables and environment are in `data/`, checked by `data/SHA256SUMS`. The census took 23.7 s on 4 vCPUs.

### Checks

- **E0 passed with 0 mismatches** over 20,676 synthetic cases: every primitive binary word with `n <= 10` at `tau` 1 to 3 and `D` in {2, 4, 256}, plus 3,000 seeded words (`n` 8 to 64, alphabets 2 to 6, half of them built as mutated repetitions so that copies occur). That is 41,352 `T` checks against the pairwise definition, 165,408 DP optima against exhaustive enumeration of every parse, and 82,704 ring replays (579,468 visits, 6,206 operations) that reproduced text and rows exactly.
- **E1 parity is exact.** Held-out gives `U_1` = 17,720,930 B, 13,525,480 Open visits and 8,485,986 `U_1` visits. In all 233 blocks the visit words partition the text and `g_fl` is the walk successor at every visit. Every block re-passes Theorems 1, 2A and 2B.
- **E2: the ring replay is exact on 116 of 116 held-out blocks** (and 117 of 117 train) for both priced parses, with every copy distance at most 256 B.
- **E3:** the shuffled-`U_1` null is reported beside `G_N` below.

### Frozen verdict: SCOPED (held-out, `U_1`-wholly, `D = 256`)

`f_P = 394,610 / 8,485,986 = 4.650%`. That is above the 2% obstruction bar and below the 10% bridge bar, so the verdict is **SCOPED** and no claim is opened. Train gives 4.967%.

| held-out, `D = 256` | optimum | operations | hops removed | share of visits in scope | `U_1` B/visit after |
|---|---:|---:|---:|---:|---:|
| `G_N` byte copies, `U_1`-wholly (ceiling) | 1,790,094 | 964,551 | 1,790,094 | **21.09%** | 2.088 → 2.647 |
| `G_N` on the shuffled null | 874,228 | 831,248 | 874,228 | 10.30% | 2.328 |
| `G_P` row-synchronous, gross | 464,687 | 70,077 | 464,687 | 5.48% | 2.209 |
| **`F_P` row-synchronous, net of one load per operation** | **394,610** | 54,108 | 448,718 | **4.650%** | 2.205 |
| `F_P` over all Open visits | 474,418 | 75,467 | 549,885 | 3.51% of 13,525,480 | 8.05 B/visit overall (from 7.72) |

The wall withholds most of what the bytes offer. Byte copies within 256 B could remove 21.1% of `U_1` hops (10.8 points above the null), but once each copy must also supply its rows by constant-offset replay, only 5.5% gross and 4.65% net survive. About three quarters of the near-copy headroom is copies whose target rows do not follow their source rows.

By class (held-out, `U_1`-wholly; share of the class's own `U_1` visits; operations attributed to the class of their first byte):

| class | `U_1` visits | `G_N` byte-copy ceiling | `F_P` priced net |
|---|---:|---:|---:|
| entity IDs | 327,058 | 65.70% | **22.66%** |
| JSON punctuation | 840,844 | 53.21% | 27.80% |
| UTF-8 | 417,510 | 40.06% | 4.35% |
| ASCII text | 2,028,538 | 21.28% | 3.36% |
| numeric/time | 679,305 | 14.07% | 0.05% |
| GUID | 4,192,731 | 10.33% | 0.0006% |

- **JSON punctuation and entity IDs carry the priced lever.** Operations starting on JSON punctuation give 233,751 of the 394,610 net loads, and those starting on entity IDs give 74,127 (22.7% of entity-ID `U_1` visits, as #2783's observation suggested). Together that is 78.0% of `F_P`. The census attributes an operation to the class of its first byte only, so it does not say how much of a punctuation-led copy is the identifier after it.
- **UTF-8 does not.** Its bytes recur nearby (40.1%), but the rows almost never follow: 4.3% priced.
- **GUIDs are closed to copies too.** 10.3% byte-copy coverage (chance-level reuse of hex digit pairs, consistent with #2783's i.i.d. certificate) and essentially zero priced. Hex GUIDs are 49.4% of `U_1` visits and 31% of all Open visits, so they stay at the walk's one visit per word.

Shape of the priced operations (held-out, `U_1`-wholly, `data/t_hist.tsv`, `data/distance_delta_hist.tsv`):
- **Short.** 78.7% have `t` from 3 to 5 visits; the mean is 8.3 hops removed per operation (`t - 1`), from a long tail of runs of up to and beyond 64 visits.
- **Near.** 53.0% copy from 9 to 16 B back; 99.6% from 9 B or more.
- **Row-local.** `|delta| = 1` in 77.3% of operations, and `|delta| <= 16` in every one. Source and target are adjacent or nearly adjacent kept rows.
- **Not an L-run property.** Only 18.1% (9,796 of 54,108) have source and target rows in the same `L`-run of the full column at the start step. So the synchrony is not the trivial consequence of sharing a thin run; it comes from the kept-row coordinates of `S_16`. This line is a post-freeze observation (the counter was added after the frozen census and changes no frozen figure, which reproduced identically).

### Paper estimate against the decoder

The priced figure is a ceiling for this operation model. An optimal oracle parse, each operation charged exactly one random load, ring reads and output copies charged nothing, removes 3.51% of all held-out Open visits (474,418 net loads of 13,525,480). If walk time scaled one-for-one with visits, that is at most about 2.3 ms of the destination cell's 65.66 ms median per-worker walk span (decoder-composition's 6 December ground). It comes before any constructor and before the cost of telling the walk where an operation starts. For scale: `residual-visit-contraction`'s `V3` saved 1.10 to 1.29 M hops on held-out Wikidata and still lost 3.9 to 7.4% of paid CPU to the selection and branch overhead. The 549,885 gross hops here are less than half of that.

### What this changes in the programme's picture

- Near-copies are now priced. Bytes within 256 B cover 21.1% of `U_1` hops, but a copy that must bring its rows with it, at one load per copy, reaches only 4.65%. The structure #2783 found in the residual is mostly copies whose walk positions do not follow.
- The `U_1` share that is both copyable and row-synchronous starts on JSON punctuation and entity IDs. GUIDs, UTF-8 and numeric fields are closed to copies in this sense.
- The surviving operations are row-local (`|delta| <= 16`, mostly 1) and short. A constructor that found them in row space, without the walk order, would need to detect kept-row pairs `(a, a + delta)` whose successors stay `delta` apart for three or more steps. The census does not test whether that can be done in `O(bands)`; the 3.5% ceiling says it is not worth a constructor on Wikidata alone.
- Residual contraction on Open's `U_1` is now bounded from three sides: periodicity at 4.86% (#2783), row-synchronous near-copies at 4.65% net, and the paid 1-hop pre-wire at a 4% loss (`residual-visit-contraction`). What is left is information that the walk alone carries: rows that no recent row predicts.

### Reading against the `residual-near-copy-at-distance` card

An idea card for the same lead (`frontier/claims/residual-near-copy-at-distance.toml`, #2784) reached master at 01:22Z on 8 December, minutes before this protocol was frozen on an older base, and was not seen until the census was done. Its stop test was also frozen before data: STOP if the oracle displacement is under 5% of held-out `U_1` visits or the acquisition-inclusive net is non-positive; otherwise consider a constructor.

Read on this census, with the row-honest operation (a copy must supply its rows), the displacement is 5.48% gross and the acquisition-inclusive net is 4.65%, positive. So the card's screen passes narrowly and admits considering a constructor. Read with byte copies alone, which ignore the rows, the displacement is 21.09%. This record's own frozen rule, which governs it, gives SCOPED. The constructor was considered in the paper estimate above: at most about 2.3 ms of walk span before any construction or dispatch cost, under half the hops that `V3` saved while still losing 4 to 7%. No probe claim is opened. The card is marked done with this record and the dead-ends row as its terminal state.
