# Where to cut: a census of interval cut positions for Open's residual

- **Investigation:** `grothendieckian-synthesis--interval-cut-position-census`
- **Mechanism:** `interval-cut-position-census`
- **Frozen protocol base:** `origin/master` `4432f609a4f2a8144d6838e457372fdf64a6077e`. Frozen on 6 December 2026 before any census code ran on a block. Only the block-admission prep (`checker/prep.cpp`) had run, which reports counts of admitted blocks and nothing about cuts.

---

## Frozen pre-data protocol

### 1. Question

The interval theorem of #2597 (`docs/journal/2026-12-05-algebra-of-computational-structures/interval-return-words-and-occurrence-queues.md`) holds for **any** contiguous row interval $I=[l,h)$. Its return words form an ordinary (extended) BWT $D_I$ in the inherited row order, and they can be acquired as per-byte queues of maximal equal-word groups by walking one representative path per group through the exterior strips. #2597 fixed the arbitrary half cut $I=[\lfloor n/2\rfloor,n)$. On the 116 held-out blocks it measured Open's retained visits falling from 13,525,480 to 4,486,215, at 13,341,433 representative strip visits.

The programme lead (`frontier/claims/grothendieckian-synthesis.toml`, "Consumer ceiling for an interval cut", with census guards) asks for a census of the cut before any emitter work:

> Is there a rule, driven only by features the run pass already sees, that chooses a cut (or a nested cut of the residual) and consistently removes a meaningful amount of Open work on held-out blocks? Report the displaced Open visits and the queue-building visits side by side, and charge every nested level against the same original Open baseline.

If such a rule exists, it names the cut that the emitter consumer test then prices. If none exists, the investigation stops there and does not tune the half cut.

### 2. Material (exact paths and pins, at the base above)

- `frontier/claims/grothendieckian-synthesis.toml` (lead text and census guards).
- `docs/journal/2026-12-05-algebra-of-computational-structures/interval-return-words-and-occurrence-queues.md` (the theorem, the queue construction, the bundle constructor and the half-cut receipts).
- `docs/journal/2026-12-05-algebra-of-computational-structures/assembly-checks/{suffix_queue_census.cpp,suffix_queue_bundles.cpp,suffix-queue-half-heldout.tsv,suffix-queue-bundles.tsv,assembly_open_prepare.py,assembly_open_census.cpp}`. These hold the counting conventions, the half-cut totals to be reproduced and the admission rule.
- `src/open.rs` (`maximal`, `split`, `LIMIT = 16`): Open's retained rows are every row of an L-run of width ≤ 16, plus the marked row inside a wider run.
- Corpus: `bench-data` `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`, `windows/wikidata-20261019`, corpus SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`. 431 CRC-checked blocks. The admission rule of `assembly_open_census.cpp` admits 233. The **first 117 admitted blocks are training** and the **next 116 are held out**, which is the existing numbering.

### 3. Definitions (frozen)

For a block column $L$ of length $n$ with primary $p$:

- $V_0$ is Open's retained rows on $L$ with mark $p$ (the rule above). The baseline is $\sum V_0 = 13{,}525{,}480$ on held-out.
- For $I=[l,h)$, $D_I$ is the residual token column on $I$. Its tokens are maximal equal-word groups, with literal targets of a byte forming one group, as in #2597's exit naming. $V(I)$ is Open's retained rows on $D_I$, with the mark transported to the first LF-iterate of $p$ lying in $I$.
- **Displaced visits:** $\Delta(I)=V_0-V(I)$.
- **Queue-building strip visits:** $S(I)=\sum_{\text{groups}}(|w|-1)$. This is the number of exterior strips the representative path of each maximal equal-word group visits, the same quantity as #2597's `ticket_run_depth`.
- **Nested cut** $I_2\subset I_1$ (in the inherited row coordinates): the second induction acts on the column $D_{I_1}$ with its own LF and its own token strips. $S_{\text{nest}}=S(I_1)+S_{D_{I_1}}(I_2)$. The residual is $D_{I_2}$ by transitivity, so $\Delta_{\text{nest}}=V_0-V(I_2)$, charged against the original $V_0$.
- A cut whose marked cycle never meets $I$ is not a candidate for that block.

### 4. Candidate cuts and rules (frozen)

Grid $G=\{\lfloor kn/16\rfloor : k=0..16\}$. The bucket-snapped grid $G_F$ replaces each interior grid point by the nearest F-bucket boundary (a prefix sum of the histogram, which the run pass has). Candidates are all intervals $[g_a,g_b)$, $a<b$, other than the full column: 135 per grid.

Run-pass features of an exterior $E=[0,l)\cup[h,n)$ use only the L-run records (byte, width, position) and the histogram:

- $T_E$: exterior rows lying in L-runs of width ≤ 16 (runs split at $l$ and $h$ are classified by their full width);
- $R_E$: L-runs in the exterior, with runs counted separately on each side of a boundary.

Rules:

1. **Fixed interval** `fixed(G or G_F, a, b)`: the same grid fractions in every block.
2. **Proxy score** `score(G or G_F, κ)`: in each block, choose the candidate maximising $T_E-\kappa R_E$, with $\kappa\in\{0.25,0.5,1,2,4,8\}$.
3. **Nested suffix chain** `nest(a, b)`: $I_1=[g_a,n)$, $I_2=[g_b,n)$, $a<b$, on $G$.

### 5. Selection on training only (frozen)

On the 117 training blocks, sum $\Delta$ and $S$ for each rule and parameter. Choose the rule with the largest training $\sum\Delta$ subject to $\sum S\le\sum\Delta$, breaking ties by smaller $\sum S$. Then publish the training Pareto frontier of ($\sum\Delta$, $\sum S$) for all rules. Held-out blocks are not read for any cut until this choice has been committed to this file. The per-block oracle, which takes the best candidate in each block subject to $S_b\le\Delta_b$, is reported on both splits as a non-deployable envelope.

### 6. Held-out decision rule (frozen)

Applied once to the chosen rule on the 116 held-out blocks:

- **EARNS EMITTER TEST:** $\sum\Delta\ge 0.20\sum V_0$ (at least 2,705,096), $\sum S\le\sum\Delta$, and $\Delta_b\ge 0.10\,V_{0,b}$ in at least 90% of held-out blocks (at least 105 of 116). The chosen cut is then the one the emitter consumer test prices.
- **MARGINAL:** $\sum\Delta\ge 0.10\sum V_0$ with $\sum S\le\sum\Delta$, but the full test fails. Record an exact handoff. No emitter test is run.
- **STOP:** otherwise. No run-pass rule removes meaningful Open work at no more than one strip visit per displaced visit. The half cut is not tuned.

The comparison of one strip visit with one Open visit is a structural admission, not a cost claim. Both are dependent LF-chasing reads, but they have different machine costs. Pricing is the emitter test's job.

### 7. Checks

- **C1, exhaustive small cases:** a scalar reference independently follows LF from every entrance. On all binary columns with $n\le 10$, all ternary columns with $n\le 7$ and 2,000 random columns ($n\le 64$, up to 5 letters), over every interval, it must agree with the bundle census on groups, $S$, residual token runs, residual LF (checked as first return) and $V(I)$. Every nested pair must agree with direct induction on residual run partition, LF up to naming, and $V$. Zero mismatches are required.
- **C2, reproduction:** at the half cut on held-out, $\sum V(I)=4{,}486{,}215$ and $\sum S=13{,}341{,}433$, with per-block `open_rows`, `reduced_open_rows`, `residual_runs` and `ticket_run_depth` equal to `suffix-queue-half-heldout.tsv`.
- **C3, block audit:** on 3 training and 3 held-out blocks, every candidate's bundle $S$, $V$ and residual runs must equal the scalar reference.

### 8. Budget

Four active hours in this session, local CPU only. No timing runs, no workstation queue entries, no `src/` or `bench/` edits.

---

### Amendment A1 (before any block was read by the census; only the C1 self-test had run)

C1 found that the nested residual is **not** the direct residual $D_{I_2}$ as a token column. Rows, residual LF, transported mark and flattened bytes agree. However, nested exit names can split a run that direct induction keeps whole, because two different sequences of level-1 tokens can spell the same bytes. Among 1,837,518 small nested pairs, 45,086 had a strictly finer nested partition, and the nested partition always refines the direct one. The nested producer therefore delivers the finer column. Merging names would require comparing flattened spellings, which is extra work not counted here. Section 3's nested $\Delta_{\text{nest}}$ is accordingly amended to $V_0-V(\text{nested-named }D_{I_2})$. This is conservative. The C1 nested check becomes "partition refines direct; LF, mark and second-level strip visits equal". Everything else is unchanged.

<!-- RESULTS APPENDED BELOW THE FROZEN PROTOCOL -->

## Selection on training (committed before any held-out block was read for a cut)

Run with `cut_census census COLS/train 117 train` and `select.py`. The raw rows are in `data/census-train.tsv.xz`; the uncompressed TSV has SHA-256 `5964ecdf61f07d7b7f36c19cdb2064b14394d00adcc8ae8bbe55995d4a83b8b5`. The full table and Pareto frontier are in `data/selection-train.txt`. C3, the audit of every candidate on training blocks 0, 58 and 116 against the scalar reference, found 7,290 comparisons and 0 mismatches.

Training baseline: 117 blocks, 105,298,817 bytes, Open $\sum V_0$ = 13,042,101.

| Rule | Displaced $\sum\Delta$ | of $V_0$ | Strip visits $\sum S$ | $S/\Delta$ |
|---|---:|---:|---:|---:|
| **chosen: `fixed:GF:1:4`**, keep $[\approx n/16,\approx 4n/16)$ bucket-snapped | **9,306,075** | 0.714 | **8,641,318** | 0.929 |
| `fixed:G:0:4`, keep the lowest quarter of rows | 9,022,066 | 0.692 | 7,770,121 | 0.861 |
| #2597's half cut `fixed:G:8:16` (reference) | 9,137,153 | 0.701 | 13,782,468 | 1.508 |
| the other half `fixed:G:0:8` | 2,122,345 | 0.163 | 1,288,846 | 0.607 |
| best nested chain on the frontier, `nest:5:9` | 9,636,870 | 0.739 | 11,640,544 | 1.208 |
| per-block oracle envelope (non-deployable) | 9,466,242 | 0.726 | 9,008,603 | 0.952 |

**CHOSEN RULE: `fixed:GF:1:4`.** No proxy-score rule and no nested chain reached the admissible frontier near this displacement.
