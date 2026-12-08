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
