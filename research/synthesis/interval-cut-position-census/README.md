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

## Results

### Checks

- **C1** (`cut_census selftest`): 1,847,489 intervals over all binary columns with $n\le10$, all ternary columns with $n\le7$ and 2,000 random run-structured columns, plus 1,837,518 nested pairs. 22,424,622 comparisons, **0 mismatches**. Groups, $S$, residual runs, $V$, the run partition, the residual LF (equal to the scalar first return), the transported mark and LF bijectivity all agree with the scalar reference. Nested induction matches direct induction on LF, mark and second-level strip visits, and its partition refines the direct one (Amendment A1).
- **C2** (`cut_census half`): at the half cut on held-out, $\sum V$ = **4,486,215** and $\sum S$ = **13,341,433**. All six per-block fields (`n`, `open_rows`, `reduced_open_rows`, `residual_runs`, `ticket_run_depth`, `ticket_runs`) equal `suffix-queue-half-heldout.tsv` on all 116 blocks, with 0 field mismatches (`data/half-cut-heldout-reproduction.tsv`). This independent generic bundle implementation reproduces #2597.
- **C3** (`cut_census audit`): every grid candidate on training blocks 0, 58 and 116 and held-out blocks 0, 57 and 115 matched the scalar reference, with 14,580 comparisons and 0 mismatches.
- **Inputs:** `checker/prep.cpp` decodes each column from the stream and checks it by inverting it to the RLE1 block. It applies the frozen admission rule, which admits 233 of 431 blocks. Held-out $n$ and $V_0$ equal the #2597 table block for block.

### Held-out verdict (frozen rule, applied once): **EARNS EMITTER TEST**

| Held-out, 116 blocks, 104,398,845 B | Value |
|---|---:|
| Open baseline $\sum V_0$ | 13,525,480 |
| **Chosen `fixed:GF:1:4`: displaced $\sum\Delta$** | **9,742,899 (72.0%)** |
| **Queue-building strip visits $\sum S$** | **8,870,593** ($S/\Delta$ = 0.910) |
| Residual Open visits $\sum V$ | 3,782,581 |
| Blocks with $\Delta_b\ge 10\%$ of $V_{0,b}$ | 116 / 116 (min 64.5%, median 72.9%, max 78.3%) |
| Blocks with $S_b>\Delta_b$ | 20 / 116 (per-block $S/\Delta$ 0.669–1.171) |
| Kept rows | 25,491,111 (24.4% of rows; 23.1–25.8% per block) |
| Residual groups (letters) / literal groups | 1,546,491 / 1,094 (9,327–31,306 per block) |
| Spelling pool, $\sum(\lvert w\rvert)$ over groups | 10,417,084 B |
| Residual runs | 2,206,572 |
| Per-block oracle envelope (non-deployable) | 10,085,852 displaced at 9,483,423 strip visits |

The thresholds are 2,705,096 displaced visits, $S\le\Delta$ and at least 105 blocks. All three are met with margin. Training gave 71.4% at 0.929, so the rule transferred without loss.

**References read after selection, for context only:**

| Held-out rule | Displaced | of $V_0$ | Strip visits | $S/\Delta$ |
|---|---:|---:|---:|---:|
| #2597 half cut `fixed:G:8:16` | 9,039,265 | 0.668 | 13,341,433 | 1.476 |
| `fixed:G:0:4`, lowest quarter, unsnapped | 9,445,843 | 0.698 | 7,910,158 | 0.837 |
| `nest:5:9` (training frontier) | 9,635,771 | 0.712 | 11,226,049 | 1.165 |

At the same displacement as the arbitrary half cut, the census cut builds its queues with **33.5% fewer strip visits**.

### What the chosen cut is

$G_F$ snaps $n/16$ and $4n/16$ to F-bucket boundaries. In **every** block of both splits the kept interval is exactly the rows whose **first byte** lies in `"` … `0` (71 held-out blocks) or `"` … `1` (45). These are the quotation mark, ASCII punctuation and the low digits. The exterior is the space and control buckets below, and digits `1`/`2`–`9`, letters, braces and UTF-8 above. The cut is therefore a **context interval in the single-byte sense**: $I=\bigcup_{c\in[\texttt{"},\,\texttt{0}|\texttt{1}]} I(c)$. Every return word runs from one kept position in the text to the next occurrence of such a byte. In JSON these are mostly the spans between delimiters. The run pass knows the histogram, so the rule needs nothing the run pass lacks.

### Where the displaced work goes (side by side, charged against the original baseline)

On held-out, Open spends 10,362,521 visits on exterior rows and 3,162,959 inside $I$. The cut removes all exterior visits. Tokenising raises visits inside $I$ to 3,782,581, because returning words fragment some interior runs. The exterior work reappears as **8,870,593 strip visits over 1,545,397 independent representative paths**, with a mean of 5.74 steps each. Open plus strip visits therefore total **12,653,174, only 6.4% below Open's 13,525,480**. The census does not show a reduction in dependent reads. It shows a change in their **shape**. Open's visits form four lanes of long sequential chains. The cut leaves 3.78M of them, and the remaining 8.87M are split into about 1.5M disjoint short chains. These are independent given the run records and the histogram (#2597: distinct starting targets have disjoint exterior paths). That is a change in span and memory-level parallelism, not in work. Whether it pays is exactly what the emitter test, and later a constructor timing, must decide.

### What the cut does in the GUID region (measured after the verdict; it does not alter it)

The programme lead asks every cut rule to say what it does in the GUID region. `cut_census guid` marks GUID rows with pass 3 of `open-residual-run-floor`'s `classify_syntax`: 8-4-4-4-12 hex plus an optional `Q123$` prefix, with text position $p$ mapped to the forward-walk row emitting it. Over all positions rather than $U_1$ only, it reproduces the lead's half-cut figures to within 0.01%:

| Held-out, GUID rows only (4,927,774 rows) | Half cut `G:8:16` | Chosen `GF:1:4` |
|---|---:|---:|
| Open visits on GUID rows | 4,193,211 | 4,193,211 |
| Residual visits on GUID rows | 84,278 | 836,223 |
| GUID visits displaced | 4,108,933 | 3,356,988 |
| Strip visits on GUID rows | 4,840,740 | 3,524,254 |
| Exterior GUID rows (scalar steps) | 4,843,384 | 4,022,763 |
| Grouping saving on GUID steps | 2,644 (0.05%) | 498,509 (12.4%) |

The chosen cut does not remove the GUID wall; it fragments it. The hyphen (0x2D) and the digits `0`/`1` lie in the kept range, so each GUID is cut into short hex words at hyphens and at low digits. Queues are still acquired almost byte by byte there, at **1.050 strip visits per displaced GUID visit**. Outside the GUID rows the cut displaces 6,385,911 visits at 5,346,339 strip visits (**0.837**). The census's advantage over the half cut is therefore mostly a non-GUID effect. In the GUID region the open question remains the one the lead states: per-visit cost, or a source of savings outside the permutation.

### What this changes in the programme

- The interval-cut lead's cut is **chosen**. It is the punctuation-and-low-digit context interval, `fixed:GF:1:4`, selected on training and confirmed on held-out. It is not the half cut. The half cut's 1.476 strip visits per displaced visit is a property of that arbitrary position, not of the interval form.
- No proxy score ($T_E-\kappa R_E$) and no nested suffix chain beat a fixed bucket-aligned interval under the guard. Nested chains also pay finer residual alphabets (Amendment A1).
- The emitter consumer test is **earned for this cut only**. Contract per the programme lead: feed the prebuilt exit-named residual of `fixed:GF:1:4` and its words into the actual slab emitter, paying placement, mark transport, word expansion over a 9k–31k letter alphabet, RLE1 and CRC, with no free output offsets. Register it before timing. If it saves nothing against the shipped emitter, the form has no construction budget. If it saves time, that saving bounds the cost the strip-path builder (8.87M visits on 1.5M independent paths) must beat.
- Not shown here: any wall time, any constructor cost, or any decoder improvement.

### Reproduce

```sh
# windows: bench-data a0692452 windows/wikidata-20261019; work: empty scratch directory
python3 docs/journal/2026-12-05-algebra-of-computational-structures/assembly-checks/assembly_open_prepare.py "$windows" "$work/blocks"
c++ -O2 -std=c++17 checker/prep.cpp -o "$work/prep" && "$work/prep" "$work/cols" "$work"/blocks/*.block
c++ -O2 -std=c++17 checker/cut_census.cpp -o "$work/cut_census"
"$work/cut_census" selftest
"$work/cut_census" census "$work/cols/train" 117 train > train.tsv
"$work/cut_census" census "$work/cols/heldout" 116 heldout > heldout.tsv
"$work/cut_census" half "$work/cols/heldout" 116 | cmp - data/half-cut-heldout-reproduction.tsv
"$work/cut_census" audit "$work/cols/train" 0 58 116 && "$work/cut_census" audit "$work/cols/heldout" 0 57 115
"$work/cut_census" guid "$work/cols/heldout" 116 | cmp - data/guid-heldout.tsv
python3 checker/cut_select.py train.tsv && python3 checker/cut_select.py heldout.tsv fixed:GF:1:4
sha256sum -c data/SHA256SUMS   # train.tsv / heldout.tsv lines (run where they were written)
```

**Prior-attempt search.** I ran `frontier.py evidence` on `interval-cut`, `cut position`, `suffix cut`, `context interval` and `bucket`. The closest records are #2597 (the half cut, reproduced here) the derived-BWT context sections (`extended-bwt-derivation.md`), where a context interval $I(w)$ is the kept set; and the first-letter blocks $C$ of `assembly.md`, which reconstruct inside a single-byte block. The new things here are the census over positions under the guards, the training/held-out selection, and the finding that the selected interval is a union of single-byte context intervals, chosen by count from the histogram alone.
