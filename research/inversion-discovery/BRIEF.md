# Campaign brief: algorithm discovery for exact bzip2 inversion (map part 0)

Owner direction, 24 December 2026: find a **fundamentally cheaper route from the compressed BWT/run
structure to the original checked bytes** — not another optimisation of the shipped Open/BM8 pipeline,
not dependent on new i9 measurements. Work should scale with actual compressed structure. Every round
yields an executable exact novel construction or a rigorous scoped impossibility/price bound.

## 1. The exact problem

Input per block (all a decoder legitimately has after Huffman+MTF/RLE2): the last column **L** as
maximal runs (byte, width) — Open's records are cut at width 127 (src/runs.rs CAP; thin/thick is decided on the maximal run width) — the primary row **p** (origPtr),
**n** (<= 900,000), the stored block **CRC**. Output: the pre-RLE1 text **T** (n bytes), then RLE1
expansion (runs of 4 equal bytes followed by a count byte; seams cross any internal cut), then CRC-32
(bzip2 polynomial, MSB-first) over the post-RLE1 bytes, equal to the stored CRC; malformed input must
fail exactly as today (bad origPtr, CRC mismatch, RLE1 overrun).

Conventions (verified on every captured block): F = sorted(L); psi[j] = L-row of F-row j's occurrence
(stable); x_0 = p, x_{t+1} = psi[x_t]; T[t] = F[x_t]; LF = psi^-1; L[i] = T[sa[i]-1 mod n]. LF and psi
are interval exchanges: an L-run of width w maps by LF to a contiguous F-interval of width w. psi is a
single n-cycle iff T is primitive; a periodic block (T = u^k) has k cycles and bzip2's tie order —
any construction must handle it (or route it to the existing fallback, charged).

## 2. The shipped route (Open) and its measured shape on Wikidata x1 (233 Open blocks)

n = 209,697,662; maximal L runs r = 15,141,602 (n/r = 13.85); MTF run records 16,320,934;
thick strips (runs > 16) 755,021 cover ~87% of rows; retained rows m = 26,567,581 (thin runs <= 16
plus the primary mark; n/m = 7.89 bytes per visit); elimination steps 2,668,970; bands 827,858;
distinct words 368,867; long spells (>16 B) 1,707,792; RLE1 runs 12,026.

Stages: Pass 1 (split thin/thick, per-byte thin queues) -> arena -> right-end Rauzy elimination
(`WordIET.step`, four cases, words concatenated on a flat tape) -> seal (bands, dictionary) -> wiring
(link per retained row) -> chase (tour of the first-return map on m rows, 4-12 lanes) -> spelling
(inline <= 16 B, long from tape) -> settle (RLE1 + CRC, fused in L1 tiles on the streaming path).
Lean: research/lean-bwt (FirstReturn, Elimination.step_represents, Cost conservation laws,
TwoStepSelection, RankGaps). Python reference of every stage: research/explorations/bulk-operation-
synthesis/dsl.py (exact mirror of LeanBwt.RankGaps etc.).

## 3. Budgets (the hole pricer, cost map 0.5.35 prices, x1 core ms for the 233 blocks, after the 3% bar)

From `holes.py` (research/explorations/synth-operation-holes on branch claude/exciting-shannon-0vsbqx;
a worktree is at /tmp/claude-0/s/613950128668/scratchpad/holes-wt; output saved in holes-output.txt):

| replaced span (hole) | par_fused budget | direct budget | per unit |
|---|---:|---:|---|
| Runs -> Output (whole inversion incl. RLE1+CRC) | **180.85 ms** | 260.99 ms | 11.08 ns/run |
| ThinQ+Strips -> Output | 147.44 | 226.46 | 5.55 ns/m |
| ThinQ+Bands -> Output | 99.60 | 173.20 | 3.75 ns/m |
| Links -> Output (chase+spell+settle) | 90.61 | 159.89 | 3.41 ns/m |
| Tour -> Output | 52.53 | 117.25 | 1.98 ns/m |
| Strips -> Bands | 39.8 | | |

Route stage prices par_fused (x1 ms): pass1 33.4, arena 8.8, eliminate 29.4, seal 9.7, wire 9.0,
chase 38.1, spell+check 60.6 (route total 268.4 incl. scan+huffman 40.9, mtf 32.3; bar 8.05).
Necessary floors inside any Output-producing body: CRC ~10.1 ms, byte stores ~3.6 ms, first touch
41.3 ms on `direct` only. i9 1T unit prices (stages/index.md): chase 1.25 ns/row (floor 0.51),
spelling+settle 3.59 ns/row (floor 1.09), elimination 9.73 ns/step (floor 4.91), pass1 1.82 ns/run,
wiring 0.39 ns/row + 17 ns/band. VM (this container, Xeon 2.1 GHz): Open `invert_runs` alone
0.94-1.06 ns/row (baseline-vm.csv). VM timings may only *reject* clearly unaffordable bodies.

Rule: charge **every** operation needed to acquire a representation, expand it and verify it — no free
ranks, anchors, parsed phrases, SA samples, LCPs or oracle metadata. Conditional allowances (e.g.
"pooled for free") must be labelled as such.

## 4. Premises already tested (do not repeat without a changed mathematical premise)

- Thick-strip limit sweeps (LIMIT 16 is the knee); Open^2/Open^d iterated contraction and OneHop
  (#104: cross-strip coalescence <= 0.5% of m; two-level words 1.4-1.9x, spelling 1.6-3.1x; loses 2.6-3.3x).
- Post-Open row-graph contraction (#21: chasing 13.5M row edges costs more than emitting).
- Labelled powers LF^k as interval maps (#25: pieces = runs of the preceding-k-mer column, 0.064n at
  k=1 to 0.25n at k=32); word-capped labelled doubling by gathers (#26).
- Induction orders: monodromy/free-first orders cut steps <= 16.7% (floor 31%) but cost 6.5-34x/step
  (rauzy-census); recompression rounds as an acquisition kernel 41x the Rauzy steps (#178).
- Derived column / derived BWT / section slices / move structures over derived runs (#114-#121).
- r-index Phi-phrase chains; global certificate = run-boundary SA samples at 1.68r (#119).
- LF-text anchors by cyclic interval powers, Kempa §5.1 (#4007): 0.35 map probes/row, 5.8-10.7x.
- Minimum variable-length prefix groups (#4020) and their decoder (#4024): 17.6M visits but 12.4x Open
  (cells 5.9x bands, terminal pieces 1.46 rows, scattered command writes).
- Nested strip composition (typed holes, #282): 2x Open's construction (mispredictions 2.57x).
- Twin copies from the adjacent rank (#283): exact but short; per-visit bookkeeping 3.2x the chase.
  **LZ77 phrases average 42.5 B vs 7.89 B per Open visit; an oracle parse is worth 96.2 ms net on
  10t_direct, but needs ranks at phrase ends — "the chase's own output". A constructor of phrase-end
  ranks without the chase must cost < 85.7 ms.** This is the central open obstruction.
- Grammar-cut emission (#177): emission fast, acquisition 10x the saving; reimagined decoder #3872:
  places-first scatter, phrases-first n-hop acquisition, tiny independent CRCs — killed.
- Row renumbering/cycle-order layout (#20), permutation-pattern encodings (#23), F-bucket/digram
  contracted return maps (#24, #28), labelled first-return bands at width-rule anchors (#94).
Full rows: frontier/dead-ends.tsv; `python3 frontier/tools/frontier.py evidence TERM`.

## 5. Shared immutable inputs (read-only; do not rebuild)

- Captures: research/inversion-discovery/data/wikidata/bNNN.{L,T,sa,lcp} + manifest.tsv, all 233
  Open blocks, loader `tools/blocks.py` (numpy; `B.load(id)`, `.runs()`, `.psi()`, `.lf()`, `.isa()`,
  `.open_retained()`, `.tour(mask)`, `B.split()` = 117 fit / 116 held-out). `sa`, `lcp`, `T` are
  ANALYSIS ORACLES: a mechanism that uses them must charge their acquisition.
- Pricing: holes.py (above), research/cost-map (plan.py, results/*.tsv, price-provenance.json),
  docs/site/stages/*.md (per-stage counts, prices, floors), bulk-operation-synthesis/prices.py.
- Lean 4.37.1 is installed (`export PATH=$HOME/.elan/bin:$PATH`); research/lean-bwt builds with lake.
- Harness binary (already built; do NOT rebuild): research/inversion-discovery/harness/target/release/
  inversion-discovery-harness {extract|baseline}.

## 6. What the campaign is looking for

Mechanisms whose charged work scales with compressed structure (runs r, bands, a grammar/parse size,
cycles), not with n or m per-row traversal, and which survive full charging against the budgets above.
Candidate areas (non-exhaustive): run-length BWT and its interval-exchange dynamics (Rauzy-Veech-Zorich,
S-adic/substitutive codings, cylinders and cut orbits), compressed permutations, grammar-like
representations (SLPs, LZ-End, BMS) and their decoding orders, text periodicity and cyclic structure,
work-efficient parallel list/orbit decompositions, lower bounds on visits/probes for classes of decoders.
