# Word-stable first return and the frontier walk: can Open's residual be evaluated collectively?

- **Investigation:** `grothendieckian-synthesis--residual-frontier-evaluation`
- **Mechanism:** `word-stable-frontier-walk`
- **Frozen protocol base:** `origin/master` `f7698c774a4441aa0ae7e9cd795ff031d4c85694` (8 December 2026). Written before any checker code and before any held-out block was read. Beforehand, only the existing column preparation ran (`assembly_open_prepare.py` and the census's `prep.cpp`: 431 CRC-checked blocks, 233 admitted, 117 training and 116 held-out). Two throwaway pilots read training blocks 0–2 only, to see orders of magnitude before fixing the catalogue below. They found the word-stability check below at zero violations; band counts in word-class rank coordinates about equal to those in retained-rank coordinates (about 2 rows a band); and, for the frontier walk with reads only, read jumps of 0.10, 0.25, 0.47, 0.76 and 0.92 of |K| at anchor spacings 2, 4, 8, 16 and 64. Writes, the skeleton and every held-out block were not looked at.
- **Draws on (provenance only):** `grothendieckian-synthesis--clock-fibre-wavefront` and `grothendieckian-synthesis--placement-against-spelling`.

---

## Frozen pre-data protocol

### 1. Question

The 8 December journal on observation and evaluation (`docs/journal/2026-12-08-observation-evaluation-and-representation-families.md`, sections 2, 3 and 4) separates three problems: **determination** (is the evaluation constant on the observation's fibres?), **realisation** (can it be computed directly, without reconstructing a representative?) and **acquisition** (can the observations be had cheaply at the decoder boundary?). Its representation table names **collective evaluation** ("joint production of ordered words or fragments without assigning a rank to every row") as mathematically open beyond the sorting-based list ranking of #2755. The clock-fibre wavefront (#2845) showed one collective form that streams: the floors of the excursion clock over an interval, produced in row order by a stable partition by letter.

This investigation applies the same three problems to **Open's own residual**, the kept set `K` that Open walks, and asks:

> (A) Is Open's first return `g` on `K` *word-stable*: increasing on each class of rows that share a return word, so that the per-row evaluation `E(r) = (w(r), g(r))` factors through (word class, rank in class), and a row-sorted frontier advances to a row-sorted frontier by a stable partition by word, without a sort, except where return words nest?
>
> (B) With that collective realisation, does a **frontier-synchronous walk** of `K` from anchors (all lanes advanced together, one round at a time, the frontier kept in row order) stream: are its fresh table reads, its lane-ordered output writes and its anchor skeleton together far below Open's visits? Or does an obstruction separate reads from writes?

Form: **(a)** a general statement (word-stable first return) that contains the stable letter matching of placement-against-spelling, the fibre-order lemma of the clock-fibre wavefront and the rank matching inside the interval theorem as instances, with **(b)** a bridge with its paper estimate before any implementation, which may end as **(c)** a precise obstruction.

**Not in scope.** No decoder change, no timing, no queue entry. The live hold `grothendieckian-synthesis--fused-interval-cut` concerns Open's elimination order restricted to the interval cut; this record concerns the walk of Open's own kept set and builds no table.

### 2. Material (exact paths and pins, at the base above)

- `docs/journal/2026-12-08-observation-evaluation-and-representation-families.md`, `docs/journal/2026-12-08-local-evaluation-without-constructing-the-induced-system.md`.
- `research/synthesis/clock-fibre-wavefront/README.md` (fibre-order lemma, the line-touch convention, the pricing of a jump at one Open visit).
- `research/synthesis/placement-against-spelling/README.md` (stable letter matching lemma for any row set).
- `research/synthesis/interval-cut-position-census/checker/cut_census.cpp`, **included by path and unmodified**: `from_bytes`, `retained`, `retained_mask` are the reference for `L`, `LF`, the mark and `K`.
- `frontier/dead-ends.tsv`, row "word-capped labelled doubling of Open T by independent gathers" (one independent-gather round costs about one four-lane walk visit); `frontier/atlas/products/2026-12-07-sort-gather-vs-chase-prescreen.md` (in cache, one radix sort costs 2.4x the four-lane chase).
- `docs/journal/2026-12-05-algebra-of-computational-structures/assembly.md` section 4 (exact descriptor minimisation in retained-rank coordinates saves 0.108%) and #2810 (no elimination order widens Open's residual pieces past 1.03 rows).
- Corpus and columns exactly as the census: `bench-data` `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`, `windows/wikidata-20261019`, corpus SHA-256 `82f65ace…9915`. The **116 held-out blocks** decide; the 117 training blocks choose the anchor spacing and are reported.

### 3. Definitions (frozen)

- Column `L` of `n` rows with stable `LF` and mark `p`, from `cut_census.cpp::from_bytes`. `K` = `retained_mask(L, p)`: every row of a run of width at most 16, and the marked row (`src/open.rs`, `LIMIT = 16`). `κ(r)` is the rank of `r` in `K` in row order. `V = |K|` = `retained(L, p)`, Open's visits.
- For `r ∈ K`: `j(r)` is the least `j ≥ 1` with `LF^j(r) ∈ K`; the **return word** `w(r) = L[r] L[LF r] … L[LF^{j−1} r]`; `g(r) = LF^{j(r)}(r)`. `Z_u = {r ∈ K : w(r) = u}`, `Y_u = g(Z_u)`. `ū` is `u` reversed.
- **Word-stability violation:** a pair `r < r'` in one `Z_u` with `g(r) > g(r')` (counted as descents of `g` along each `Z_u` in row order).
- **Stable concatenation** of a row-sorted set `X ⊆ K`: partition `X` by `w` keeping row order, map each part by `g`, and concatenate the parts in increasing lexicographic order of `ū`. Its **descents** count the places where the result is not increasing. Two words **nest** when one reversed word is a proper prefix of the other.
- **Frontier walk with anchor spacing `c`.** Anchors are the rows of `K` with `κ ≡ 0 (mod c)`; `A_c` is their number. A **lane** starts at an anchor and follows `g` until the next anchor (exclusive). Round 0's frontier is the anchors; round `t+1`'s frontier is the `g`-images of round `t`'s frontier that are not anchors, in row order. Each frontier element is **processed** once: one read of its table entry (`w`, `g`) and one append of `w` to its lane's output. `Σ_t |frontier_t| = V`.
- **Read jumps `R_c`.** In each round, the entries are read in increasing `κ`, 8 entries to a 64-byte line. A line equal to the previous line of the same round is free, one past it is streamed, anything else is a jump (the clock-fibre convention).
- **Write misses `W_c`.** Each lane owns a contiguous output region; an append of `|w|` bytes touches the 64-byte lines it covers. Writes are simulated through an LRU cache of `M = 4,096` lines (256 KB, the i9-10900K's per-core L2), in processing order (rounds in order, row order within a round). A touched line not in the cache is a miss. Reported also at `M = 32,768` lines (2 MB).
- **Skeleton:** ordering the lanes is the walk of the induced map on anchors, `A_c` dependent steps.
- **Collective cost** `E_c = R_c + W_c + A_c` (at `M = 4,096`). Also reported: rounds, the stable concatenation's descents summed over rounds, and the frontier elements processed in rounds whose frontier exceeds `M`.

### 4. Claims and checks (frozen)

- **Theorem A (word-stable first return).** For any column with a stable `LF` and any row set `K`, `g` is increasing on each `Z_u`, and `Z_u → Y_u` is the rank-for-rank bijection. Consequently `E` factors through (`w(r)`, rank of `r` in `Z_{w(r)}`) given the sorted sets `Y_u`. *Proof in the record.*
- **Corollary B (stable concatenation).** If no two words of a row-sorted `X` nest, the stable concatenation of `X` is increasing: the frontier walk needs no sort, and merges arise only from nesting. *Proof in the record.*
- **Proposition C (read–write conflict), to be proved in the record:** under LRU with `M` lines, if every lane active in round `t` writes its own lines and `|frontier_t| > M`, every append of round `t+1` from a lane whose previous append did not end mid-line misses; and a row-sorted round with `|frontier_t| ≤ M` and `V > 8M` has average density below one element per table line, so it streams only through clustering. The census measures how much clustering there is.
- **C1 (exhaustive small cases):** every binary column with `n ≤ 10` and every ternary column with `n ≤ 7`, every non-empty row set `K` (all `2^n`), with `LF` the stable column map (mark ignored): zero word-stability violations; for `X = K`, the stable concatenation has no descent whenever the words of `K` pairwise do not nest. Zero mismatches required; nesting cases with descents counted.
- **C2 (held-out census and guards):** on all 116 held-out blocks, `Σ V` = 13,525,480 exactly (the census's `V0`); word-stability violations = 0. Per block and per `c ∈ {2, 4, 8, 16, 64}`: `A_c`, rounds, `R_c`, `W_c` at both `M`, descents, and elements processed in rounds wider than `M`. Training blocks the same.

### 5. Paper estimate and decision rule (frozen; applied once, held-out)

Price one read jump, one write miss and one skeleton step each at one Open visit (the clock-fibre convention: an independent non-sequential line costs about one four-lane walk visit). Price streamed lines, appends, the stable partition and every merge at zero. This makes `E_c` **optimistic** for the frontier walk.

The anchor spacing `c*` is the `c` with the smallest `Σ E_c / Σ V` on the **training** blocks. On the held-out blocks, `ρ = Σ E_{c*} / Σ V`:

- **STREAMS** if `ρ ≤ 0.25`. An idea claim is opened for a frontier-walk emitter probe, priced by a frozen microbenchmark.
- **OBSTRUCTION** if `ρ ≥ 0.6`, and also `Σ E_c / Σ V ≥ 0.6` for every `c` in the catalogue on the held-out blocks. Recorded as a scoped dead-end for frontier-synchronous walks of Open's kept set, with Proposition C as its reason.
- **MARGINAL** otherwise, with an exact handoff.

### 6. Budget

This session, about two active hours. Checker in C++17 and Python's standard library, single-threaded, under 30 minutes for C1 and both splits. At most one repair of the checker for a bug found by C1 or a guard before the census is read; the frozen rule is not changed after data.

---

### Amendment 1 (before any held-out block was read)

Recorded at 13:05Z, after the checker's first output on training blocks 0 and 1 and before any held-out read. The write-miss definition of section 3 charged every first touch of an output line, including a lane's next line in sequence. That charges the frontier walk for output that Open also writes (Open writes its lanes sequentially and the clock-fibre convention prices a line one past the previous one at zero). Amended: a write touching a line not in the cache is a **miss** unless that line is exactly one past the line of the same lane's previous write, in which case it is **streamed** and free (it still enters the cache). Both counts are reported; `W_c` is the misses. This favours the frontier walk (no hardware tracks thousands of write streams), consistent with the optimistic pricing of section 5. Nothing else changes.

<!-- RESULTS APPENDED BELOW THE FROZEN PROTOCOL -->
