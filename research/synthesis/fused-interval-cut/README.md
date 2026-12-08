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
