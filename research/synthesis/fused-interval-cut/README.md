# The interval cut without its intermediate object: Open's own elimination on the cut

- **Investigation:** `grothendieckian-synthesis--fused-interval-cut`
- **Mechanism:** `open-interval-kept-set`
- **Base:** `origin/master` `da4bacd2ffe1aae1a249872a053371b460ff34ab`.
- **Direction:** the owner's direction C (`docs/journal/2026-12-08-recovering-the-broader-research-direction.md`, section 6): obtain the interval cut's consequence, 72% fewer dependent walk steps, without explicitly constructing the intermediate object, by fusing evaluation with construction or by another representation with the same effect. The stopped builder (#2664) is not revived.
- **Draws on:** `research/synthesis/interval-cut-position-census/` (#2599), `research/synthesis/interval-cut-emitter-consumer/` (#2616), the i9 replication (#2644), `research/synthesis/interval-cut-residual-builder/` (#2664), and `frontier/atlas/constructors/2026-12-02-anytime-endpoint-induction.md`.

---

## Frozen registration (written before any code for this investigation existed)

### 1. The reformulation

Write $\mathrm{LF}$ for the column's permutation of rows and $T_X$ for the first return of $\mathrm{LF}$ to a row set $X$, each arrow labelled by the bytes spelled on the way. The interval cut builds an intermediate object, the derived column $D$ on the rows of the interval $I$. It then runs Open's construction on $D$, keeping the rows $S'\subseteq I$ that lie in $D$-runs of width at most 16. $D$ is an ordinary BWT whose permutation is $T_I$ (the interval theorem, #2597), so the walk of #2616's residual table is $(T_I)_{S'}$.

**T1 (transitivity of first return).** For $S'\subseteq I$, $(T_I)_{S'}=T_{S'}$ as labelled maps: the arrow from $x\in S'$ lands at the first row of $S'$ on $x$'s orbit, and its word is the concatenation of the $T_I$-words, which is the concatenation of the bytes. So the residual table is the first-return table of $\mathrm{LF}$ itself on a kept set of $L$'s rows. The derived column, its token dictionary and the level-2 construction describe *how #2616 built* that table, not *what* it is.

**T2 (the kept set seen from $L$).** Every row of a $D$-run shares its token, so it shares its first byte $L[x]$; consecutive rows of $I$ with equal $L$ byte lie in one maximal run of $L$. Hence each $D$-run lies inside one piece $R\cap I$ of a maximal run $R$ of $L$. Let $K$ be the rows of the pieces $R\cap I$ of width at most 16, plus the marked row. Then $K\setminus\{p\}\subseteq S'$: a thin piece contains only thin $D$-runs. $K$ is decided by $L$'s runs and the two cut rows alone, with no return word computed.

**The fused construction.** Open's construction already computes the first-return table on *any* kept set made of whole strips. It classifies each maximal run as kept (thin) or eliminated (a thick strip), and the endpoint elimination gives every kept row its word up to the next kept row. Changing only the classification, so that every piece outside $I$ is eliminated and pieces inside $I$ are kept when at most 16 rows wide, yields the table $T_K$ in one streaming construction. There is no derived column, no return word grouped or compared, no token dictionary and no second construction. This is the precise sense in which construction and induction fuse here. Open's elimination *is* the induction, so the cut becomes a choice of kept set inside one construction.

**Question.** On the pinned corpus, does Open's own construction with kept set $K$, followed by the shipped walk, cost less per block, construction and walk paid together, than Open with its own kept set?

### 2. Prior attempt and what differs

The closest prior attempt is `permutation-constructor-golf--anytime-endpoint-induction` (`frontier/atlas/constructors/2026-12-02-anytime-endpoint-induction.md`). Its `bkt_aux_lev*` and `hyb_L16_lev*` arms also eliminate whole F-buckets and keep thin rows elsewhere. That is the same family, since $I$ is a union of F-buckets. Its law 3 ("knapsack dominance of uniform width-stratified elimination") found bucket-selective kept sets slower than Open at matched kept visits. At $|K|\approx 3.6$M it found paid C+E about 3.5 times Open's (`bkt_aux_lev1_5`, 1,052.68 ms against 298.11 ms, with $U_1/n$ = 75%). Three things differ here:

- **The kept buckets.** That family kept low-leverage buckets. This cut keeps the census-chosen punctuation-and-low-digit interval, which was chosen to retain the synchronising contexts. #2599 found it displaces 72% of Open's visits at 0.91 strip visits each.
- **The code.** That study used a research reimplementation of endpoint induction. This one uses the shipped construction (`src/open.rs`, `src/open/endpoint.rs`) unchanged except for the classification.
- **The comparison.** That study compared against its own control. This one is the paid comparison #2664 asked for, $C+E$ against Open's $C_0+E_0$ in the same worker threads.

The prior predicts STOP. This registration is a test of that prediction on the one cut that earned a consumer budget, and it closes the question of whether that budget can be paid by the fused form.

### 3. Arms

A research-only hook, compiled only under `ideal-construction`, adds `construction::set_keep_interval`. When set, Open's construction takes the generic first pass (`maximal` and `Pass::take`). It splits each maximal run at the cut rows $lo$ and $hi$, classifies pieces outside $[lo,hi)$ as thick and pieces inside as thin when at most `LIMIT` = 16 rows wide, and keeps the marked row a retained singleton inside any thick piece, as `split` does now. The hook sets no cap (`Cap::NONE`), so admission does not change between arms. Everything after the first pass is the shipped construction. All decoding is `Mode::Real` through `BzReader::parallel`.

- **A (`open`)**: the hook with $[lo,hi)=[0,n)$. Open's own kept set on the same generic first pass.
- **K (`fused`)**: the hook with $lo$ and $hi$ the census grid points 1/16 and 4/16, each snapped to the nearest F-bucket boundary, ties to the lower. This is `fixed:GF:1:4`, as in #2616's `snapped`.
- **S (`shipped`, context only)**: no hook. The shipped `slot8` first pass and caps.

### 4. Measurement and decision rule (frozen)

- **Host and cell.** As #2616 and #2664: this 4-vCPU development host, the pinned `wikidata.bz2` (SHA-256 `82f65ace…9915`, output `3f075e30…cdaf`), 8 requested threads, release build with fat LTO.
- **Exactness.** Every rep of every process hashes its output. A hash other than `3f075e30…cdaf` voids the process, and any void voids the screen.
- **Per process.** 3 reps. $P$ is the summed worker `construct_admitted_ns + walk_ns` (`PhaseStats`) of the median rep by $P$. Each rep also records $C$, $E$, wall time, admitted blocks, lanes and fallback walks.
- **Pairs.** 9 pairs of processes, alternating AB and BA. The score is $\rho=\operatorname{median}(P_K/P_A)$ over pairs.
- **FIT** if K has the lower $P$ in at least 7 of 9 pairs. This licenses an idea claim for the i9 replication of the same pair.
- **STOP** if K has the higher $P$ in at least 7 of 9 pairs, or if $\rho>1.10$. The fused form cannot pay for the cut's consequence on this cell.
- **MARGINAL** otherwise. A STOP or MARGINAL is recorded with the diagnostics of section 5.

### 5. Diagnostics and checks (not decisive)

- **Counts, before timing.** Counted per block on all Open-route blocks and on the held-out 116 (indices 117–232): $|K|$, eliminated strips, bands, words, dictionary codes, LONG edges, and lanes or fallback. #2616's residual edge count $m$ is the reference for $|K|\le|S'|+1$.
- **T1 and T2, exhaustively.** A standard-library Python checker covers every binary column up to length 10 and every ternary column up to length 7, with every primary row, every bucket-boundary interval and every limit in {1, 2, 3}. It computes $S'$ from $D$'s runs, checks that the labelled first return on $S'$ through $T_I$ equals that through $\mathrm{LF}$, and checks that $K\setminus\{p\}\subseteq S'$.
- **Cost attribution.** $C_K-C_A$ and $E_K-E_A$, set beside the strip count and the consumer budget $g$ (53 µs per block on this host, #2616).

### 6. Budget

Four active hours on this host. No workstation time. The hook compiles only with `ideal-construction`, and no production path or default changes. The harness is a separate crate that forbids `unsafe`.

---

<!-- RESULTS BELOW -->

## Results

**Order of work.** The registration above was committed and pushed at `b7e98d1fa7` before any code existed. Next came the hook (`src/open.rs` `Kernel::construct_in`, `Pass::take_in`; `src/ideal/construction.rs` `set_keep_interval`) and the harness (`harness/`). A single smoke rep of each arm checked exactness (all three hashes matched). The `count` arm ran after that, and the frozen screen after the counts. The two-second lemma checker ran on the same host while the screen's first pairs were running. That overlap is disclosed here. It cannot move a verdict decided 9 to 0 at $\rho$ = 2.9.

### Exactness

The fused construction is **byte-exact on all 233 Open-route blocks**. Every rep of every process in the screen (63 reps) reproduced the reference output SHA-256 `3f075e30…cdaf`. All blocks took the four-lane `lanes::walk` with 0 fallbacks in both arms. Open's endpoint elimination needed no change beyond the classification. A kept set restricted to the cut is a valid input to it, including eliminated strips of width 1 and the marked row inside an eliminated piece.

### T1 and T2

`checker/lemmas.py` (standard library; `python3 -I checker/lemmas.py` reproduces `checker/report.txt` in about 2 s) checks all 7,371 columns, every primary and every bucket-boundary interval: 299,312 first-return comparisons for T1 and 673,050 kept-set inclusions for T2, **0 failures**. On the corpus, the `count` arm computes $S'$ independently from return words. It finds **0 rows of $K\setminus\{p\}$ outside $S'$** on all 233 blocks, and no block where $|K|$ exceeds #2616's residual $m$ + 1.

### Counts (all 233 Open-route blocks; `data/counts.jsonl`)

| per block (mean) | Open | fused $K$ | #2616 residual |
|---|---:|---:|---:|
| kept rows = dependent walk steps | 114.0k | **27.4k** (24.0% of Open) | 32.0k ($m$) |
| eliminated strips | 3.24k | **49.3k** (15.2×) | n/a (75.2k + 44.3k strip visits) |
| edges with words over 16 bytes | 7.3k | 7.9k | |
| bytes through those edges | 81.3% | 88.3% | |

$K$ takes 76% fewer dependent steps than Open, more than the residual's 72%, because $K\subseteq S'$ (T2). It is decided from $L$'s runs and two cut rows, with no return word, token or derived column. The whole price sits in one place: **46k more strips per block for the elimination to compose**.

### Frozen screen (9 AB/BA pairs, 8 threads; `data/screen-dev.jsonl`, `data/screen-dev-score.txt`)

| per process, median rep, summed worker time | A: Open's kept set | K: fused | per block A | per block K |
|---|---:|---:|---:|---:|
| construction $C$ | 436.7 ms | 1,872.6 ms | 1,874 µs | 8,037 µs |
| walk $E$ | 248.1 ms | 206.0 ms | 1,065 µs | 884 µs |
| $P=C+E$ | 701.9 ms | 2,100.8 ms | | |
| wall, 8 threads on 4 vCPUs | 353.3 ms | 474.9 ms | | |

**Verdict: STOP.** K had the higher $P$ in **9 of 9** pairs, with $\rho=\operatorname{median}(P_K/P_A)$ = **2.907** (range 2.686–3.973). Paired per block, the fused construction costs **6,163 µs more**, and the walk saves **176 µs**, which is 16.5% of $E$ (35:1). The shipped first pass (context, 9 reps, no hook) gives $P$ = 416.0 ms. The hook's generic first pass and the absent cap cost A more than the shipped `slot8` path, so A is a matched control, not the shipped decoder.

### What this establishes

1. **The intermediate object was not the waste.** The fused form removes everything #2664 charged to representation: the derived column, return-word grouping, the token dictionary and the second construction. It still costs 8.0 ms per block against the stopped builder's 8.4 ms on the same host. The price is the induction itself, eliminating about 49k strips per block, and Open's own streaming elimination pays it at about 134 ns per extra strip in this oversubscribed cell. Direction C's question "can we obtain the consequence without constructing the intermediate object?" has the answer *yes, exactly and simply* (T1, T2, byte-exact output), and the consequence is still not worth its acquisition on this cell.
2. **The price of a dependent step.** When the walk is paid in place, the 4-lane walk saves 176 µs per block for 86.7k fewer kept rows. That is **about 2.0 ns per dependent step removed**, or 3.8 ns per extra eliminated strip. This is the exchange rate for direction C on the block-parallel cell. A representation that removes a step must acquire it for about 2 ns, which is less than one L2 access. No method that touches memory once per removed step can be paid for. Only information the decoder already holds can be. The same rate explains #2616's thin $g$ and #2644's unchanged 10T wall: the four-lane walk already hides most of each step's latency, and its cost is in the bytes it places.
3. **Where the consequence could still be worth having.** The saving is span, not work. Under T1 the cut is only a choice of kept set, and the kept rows serve as anchors. In regimes bound by span (single-block or few-block files, streamed delivery) the cut-and-glue route of `research/synthesis/in-block-cut-glue-threaded-open/` already cuts Open's own walk at anchors, without any elimination. The interval adds nothing to that route that anchors do not already supply.

### Scope and caveats

- Development host only: 4 vCPUs with 8 threads oversubscribed, as #2616 and #2664. Worker times from `Instant` include preemption. Only the paired comparison is the frozen quantity, and its margin is 9 to 0 at 2.9×.
- The STOP is scoped to `fixed:GF:1:4`, `LIMIT` = 16 inside the cut, and Open's shipped elimination. A different elimination order, or a cut with fewer outside strips per displaced step, is not tested. Point 2 bounds any of them: it would have to eliminate a strip in under about 4 ns.
- No i9 time is spent. With 46k extra strips per block against a 2 ns-per-step walk saving, nothing on this cell licenses one.
- The hook compiles only with `ideal-construction`. Without that feature the decoder is unchanged.

### Exact handoff

None is owed on this cut: the interval cut's consequence is now both obtained without its intermediate object and priced. The reusable outputs are T1 and T2, the `set_keep_interval` hook, and the 2 ns-per-step exchange rate. The hook gives Open's own construction on any interval-restricted kept set, so later kept-set questions can be priced with no new builder. The exchange rate is a test every direction-C proposal can apply on paper before implementation.

### Relation to the owner's local-evaluation note

`docs/journal/2026-12-08-local-evaluation-without-constructing-the-induced-system.md` (f88bb8e, committed while this investigation was running) asks a narrower question. Can a *local decoding certificate* $\mathcal E(A,r)=(w,r')$ emit a region's word and its exact continuation row from information the decoder already holds, *within the regions Open has found uneconomical to compose*? This record bears on that question in two measured ways, and does not answer it.

- K is exactly "compose more of Open's residual", carried out by Open's own composition machinery on the interval the census chose. The composition is exact and needs no intermediate object, but it pays about 134 ns per extra composed strip in this cell. The note's caution that recognition and exit must be charged is borne out: here the elimination *is* the recognition.
- The exchange rate gives a certificate its budget. On this cell, in the shipped four-lane walk, $\mathcal E$ must cost less than about 2 ns for each Open edge it replaces, with recognition, acquisition and continuation all charged. A certificate that reads memory once per replaced edge cannot meet that. One that replaces many edges with O(1) reads of already-held information could. Placement-against-spelling's membership obstruction (1.001 gathers per member row) is the closest prior bound on that.
