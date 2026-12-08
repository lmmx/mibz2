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
## Results

Reproduce with `sh checker/run.sh WINDOWS_DIR WORK_DIR` (about one minute; C++17 and Python's standard library). It regenerates `data/` byte for byte; `data/SHA256SUMS` lists the files. `data/summary.txt` is the rule's output.

### Theorem A: Open's first return is word-stable (proved; C1 and held-out checked)

**Theorem A.** Let `L` be any column with its stable map `LF` (the `i`-th occurrence of letter `c` in `L` goes to the `i`-th row of bucket `c`), and let `K` be any non-empty set of rows. For `r ∈ K` let `w(r)` be the letters read along `LF` until the first return to `K`, and `g(r)` the row of that return. Then for every word `u`, `g` is increasing on `Z_u = {r ∈ K : w(r) = u}`, and it is the rank-for-rank bijection from `Z_u` onto `Y_u = g(Z_u)`.

*Proof.* Take `r < r'` in `Z_u`, with `|u| = j`. For `0 ≤ i < j`, `LF^i r` and `LF^i r'` both carry the letter `u_i`. `LF` restricted to the rows of one letter is increasing, so by induction `LF^i r < LF^i r'` for every `i ≤ j`, and in particular `g(r) < g(r')`. An increasing bijection between two finite chains matches them rank for rank. ∎

So the per-row evaluation `E(r) = (w(r), g(r))` **factors through (word class, rank in class)**: given the row-sorted sets `Y_u`, `g(r)` is the `k`-th row of `Y_{w(r)}` where `k` is the rank of `r` in `Z_{w(r)}`. This is the observation–evaluation factorisation of the 8 December journal on Open's residual, with an exact kernel: two rows are interchangeable for evaluation exactly when they share a return word, and their order among themselves is all that the evaluation needs.

Theorem A contains three integrated results as instances:
- the **stable letter matching** of placement-against-spelling is the case of a one-step first return (`w` a single letter, on `S ∖ A`);
- the **fibre-order lemma** of the clock-fibre wavefront is the case of the floors of the excursion tower, where the classes are letters and the images fall in buckets;
- the **interval theorem** (#2597) is the case of a contiguous `K`, where in addition the `Y_u` are contiguous and ordered by `uv < vu`, so the induced column is again a BWT.

What Theorem A adds is that no contiguity, no BWT and no special kept set is needed for the rank matching itself. For a general `K` the `Y_u` interleave, and the induced column is not a BWT.

**Corollary B (stable concatenation).** Let `X ⊆ K` be listed in row order. Partition `X` by return word, keeping row order, map each part by `g`, and concatenate the parts in increasing lexicographic order of the reversed words `ū`. If no two of these words nest (one reversed word a proper prefix of another), the result is in row order.

*Proof.* Each part's images are increasing by Theorem A. Every row of `Y_u` reads `ū` forward: its first letter is `u`'s last, and so on. Take `s ∈ Y_u` and `s' ∈ Y_v` with `ū < v̄`, not nesting, and let `i` be their first differing position. If `i = 0`, `s` and `s'` lie in different buckets, ordered by letter. Otherwise both are `LF`-images of rows carrying the same letter, so their order is that of their preimages, which read `ū` and `v̄` from position 1. Induction on `i` gives `s < s'`. ∎

So a row-sorted frontier advances to a row-sorted frontier by a stable partition by word, with no sort, and merges arise only where words nest.

| C1 (`data/c1.txt`) | value |
|---|---:|
| columns (every binary `n ≤ 10`, every ternary `n ≤ 7`) | 5,325 |
| row sets `K` (every non-empty subset) | 1,728,697 |
| word-stability violations | **0** |
| sets whose words do not nest; descents of their stable concatenation | 401,303; **0** |
| sets with nesting words; of these with a descent | 1,327,394; 928,175 |

**PASS.** Nesting is common in small cases and does produce descents, so Corollary B's condition is needed.

On the held-out blocks, Theorem A holds on all 13,525,480 kept rows (**0 violations**). They fall into 107,899 return-word classes (about 930 a block), about 125 rows a class. Training: 13,042,101 rows, 98,179 classes, 0 violations. The guard holds exactly: `Σ V` = 13,525,480 = the census's `V0`.

### The frontier walk (C2; held-out, 116 blocks)

All costs are per Open visit (`÷ V`). `E = A + R + W` at `M = 4,096` lines; `E32k` uses `M = 32,768` lines. Descents are the stable concatenation's, summed over rounds.

| `c` | skeleton `A` | read jumps `R` | write misses `W` (4k) | write misses (32k) | **`E`** | `E32k` | rounds | descents | in rounds wider than `M` |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 2 | 0.500 | 0.104 | 0.952 | 0.688 | 1.556 | 1.291 | 1,987 | 0.008 | 0.946 |
| 4 | 0.250 | 0.245 | 0.862 | 0.283 | 1.357 | 0.778 | 4,459 | 0.014 | 0.878 |
| 8 | 0.125 | 0.465 | 0.697 | 0.125 | 1.287 | 0.715 | 8,860 | 0.021 | 0.740 |
| 16 | 0.063 | 0.756 | 0.400 | 0.063 | 1.219 | 0.881 | 16,762 | 0.028 | 0.455 |
| 64 | 0.016 | 0.923 | 0.016 | 0.016 | **0.954** | 0.954 | 59,006 | 0.038 | 0.000 |

Training gives the same picture (every entry within 0.02); its minimum `E/V` is at `c = 64` (0.954), so `c* = 64`.

**Verdict (frozen rule, applied once): OBSTRUCTION.** `ρ = E_64 / V = 0.954` on the held-out blocks (every block 0.947–0.959), and `E_c / V ≥ 1.0` for every other `c`. Even with an 8x larger cache (`E32k`), no spacing goes below 0.71.

The table reads as a trade with no good corner:
- **Dense anchors stream their reads.** At `c = 2` only 0.104 reads per visit are fresh lines, the best any form of Open's residual has shown, and the stable concatenation needs a merge at only 0.8% of visits. Collective *realisation* works.
- **But then the output does not.** Dense anchors mean wide rounds: 95% of visits at `c = 2` happen in rounds with more than 4,096 lanes active, and 95% of writes miss.
- **Sparse anchors keep writes in cache but lose the reads.** At `c = 64` no round is wider than 4,096, and writes cost only each lane's first line. But the frontier is too thin to share lines, and 92% of reads are fresh.

### Proposition C: rows read in one order, written in another

Why every spacing fails comes down to two orders. The frontier walk reads in **row order**, which Corollary B supplies for free, and writes in **lane order**, which is the output's.

**Proposition C.** (i) *Writes.* Suppose each lane owns its own output lines, and lanes are processed in any order within each round. Then the mean LRU reuse distance, over the lanes active in round `t+1`, of each lane's line from round `t` to round `t+1` is at least `(f_{t+1} − 1)/2`, where `f_{t+1}` is the number of those lanes. (ii) *Reads.* A row-sorted round with `f ≤ M` elements over a table of `V/8` lines, with `V > 8M`, touches on average fewer than one element per line, so it streams only as far as its elements cluster.

*Proof.* (i) Take a lane `l` active in round `t+1` (and so in round `t`). Between its touch in round `t` and its touch in round `t+1`, every lane processed after `l` in round `t` and every lane processed before `l` in round `t+1` touches a line of its own, distinct from `l`'s. A lane may fall in both groups, so the number of distinct lines between the two touches is at least `max(f_t − 1 − p_t(l), p_{t+1}(l)) ≥ ((f_t − 1 − p_t(l)) + p_{t+1}(l))/2`, where `p` is the position in processing order. Sum over the `f_{t+1}` lanes of round `t+1`. Their positions in round `t+1` are `0, …, f_{t+1} − 1`, which sum to `f_{t+1}(f_{t+1} − 1)/2`. The values `f_t − 1 − p_t(l)` are distinct non-negative integers, so they sum to at least the same. The mean is therefore at least `(f_{t+1} − 1)/2`, **whatever the processing orders**. (ii) is counting. ∎

The protocol's wording of (i) (section 4: every append misses once the round exceeds `M`) was too strong for an arbitrary processing order. The proved form is this bound on the mean. The verdict does not use Proposition C; it rests on the census.

So under LRU with `M` lines, rounds wider than about `2M` lanes evict most lanes' lines, whatever order they are processed in. Rounds narrower than `M`, on a table of more than `8M` entries, are sparse in row space. Every visit is then charged a fresh line on one side or the other, unless the frontier clusters. On Wikidata it barely does: at `c = 64`, 7.7% of reads are free or streamed. The census matches (i): at every spacing, write misses track the visits made in rounds wider than `M` (0.952 against 0.946 at `c = 2`, 0.697 against 0.740 at `c = 8`).

The bound in (i) holds for any processing order, so re-ordering a round's work cannot escape it. Only reducing the number of lanes live at once can: by processing them in batches, which is again a walk, or by sorting the round's output into lane order. The atlas prices that sort at 2.4x the four-lane chase in cache (`frontier/atlas/products/2026-12-07-sort-gather-vs-chase-prescreen.md`).

### What this changes in the programme's picture

- **Determination and realisation on Open's residual are solved; acquiring the order is all that is left.** Theorem A gives the exact kernel of Open's per-row evaluation (return-word classes, matched by rank), and Corollary B gives a sort-free collective realisation (0.8–3.8% of visits need a merge). Neither saves anything by itself, because Open's construction already pays for `(w, g)`. The residual's cost lies entirely in producing output **in order**.
- **That cost is a conflict between two orders**, not a missing piece of structure. A collective evaluator observes in row order and must emit in text order. Proposition C shows the conflict costs a fresh line per visit unless the frontier clusters, and the census shows it does not cluster on Wikidata. The four-lane walk takes the other corner: it reads at random and writes in order, and 0.954 is the best the frontier walk gets against that walk's 1.0.
- **A scope for the clock-fibre builder.** The clock-fibre wavefront priced its reads (E/Δ = 0.155) and left the spelling unpriced: 10,417,084 word bytes, written group by group as each floor passes. Writing the spelling is the same transpose. Proposition C(i) applies whenever more than about `M` groups are open at once. `interval-cut-wavefront-builder` should therefore price spelling writes with an explicit cache model, or spell through a piece tree read back in group order, before timing.
- **One pilot observation outside the rule** (training blocks 0–2 only, not reproduced by the checker): in coordinates of (word class, rank), `g` has about as many translation bands as in retained-rank coordinates, about 2 rows a band, so this coordinate exposes no composable structure that #2810 and assembly.md section 4 missed.

### Scope

- Open's kept set with `LIMIT = 16` on the pinned Wikidata corpus, the 116 held-out blocks. Theorem A and Corollary B are general; the census is not.
- The cost model is a paper estimate and deliberately optimistic. Appends, partitions, merges and streamed lines are free. Writes stream per lane at any number of lanes. A fresh line costs one Open visit. With these prices, a frontier walk that pays its output does not beat the walk. That is a scoped dead-end for frontier-synchronous evaluation of Open's kept set at line granularity. It is not a statement about decoders that do not emit in text order, such as delivery in pieces with a later gather. That route would move the transpose, not remove it, and is not priced here.
- The skeleton is priced as a plain chase of `A` steps. Recursing on it, as ruling-set list ranking does, lowers `A` but leaves `R + W`, which already exceed 0.95 at every spacing.

### Handoff

No engineering claim is opened, and no decoder, timing or queue entry has changed. A collective evaluation of the residual that escapes Proposition C would need one of:
1. a frontier that **clusters in row space** while staying narrower than the cache. A clock over a base of large measure (the clock-fibre case) is the only known one, and it moves the conflict into its spelling;
2. output that need not be **placed in text order** at evaluation time (delivery in pieces), priced including the later placement;
3. a representation in which a lane's next write is **predictable from the row order**, so both orders agree on long stretches. That is a band structure, and the pilot found none in word-class coordinates.
