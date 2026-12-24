# R1 inventor: phrase-end-ranks (ranks at phrase ends without the chase)

Status: COMPLETE (checkpoint 3). Verdict: **IMPOSSIBILITY (scoped)**; the residual is a reduction, not a mechanism.
Build-free. Scripts and raw outputs are in `rounds/R1/phrase-end-ranks/`. Source pins: work tree 7bec472d17 (branch
claude/peaceful-hamilton-f8pwye); `tools/blocks.py` sha256 bb649ada..., `map/census-text/ct.py` 0486faa4...;
prices from map/prices.md (master 9792490c, cost map 0.5.35, hole pricer e7c6cb45).

## Question
The typed-hole campaign concluded that copy decoding needs the rank (row) at each phrase end, "the chase's own
output". It put the constructor's cost below 85.7 ms x1 at 10t_direct. The census-text repricing at measured z
gives 83.32 ms direct / 58.10 ms pf, which is 14.3 / 10.0 ns per end. The changed premise attacked here is
threefold:
- a parse whose phrase ENDS fall on rows whose ranks are structurally known without the chase: run heads, tails,
  thin-run boundaries, Open-retained rows, width-1 runs, psi-piece starts LF(heads), F-bucket starts;
- or a resume rank computed from the source's rank by run-space arithmetic;
- or a decoding order that is not text order.

## Plan (all done)
1. Formalise what a resuming copy decoder needs per phrase: (E) the end row, (S) the source time, (Len) the length.
2. Prove the run-space laws governing arithmetic resume (G, X, J), the context bound (K), class circularity (C)
   and the dependency structure (D). Check every law exhaustively on 24 blocks.
3. Count: class-restricted parses, crossings, forced crossings, and the walks needed to obtain source rows
   (forward, two-sided, decoder-side detection, retained visits inside them). Also count three self-consistent
   and self-discovering parses.
4. Price every family against the constructor ceilings, the 10 GB/s constructor ceiling and Runs->Output.
   Report break-evens, and label every allowance.

## Mechanism (exact)

### Frame and ceilings
The frame is holes.py `copies(oracle=True)` on branch e7c6cb45. The copy oracle sits in **Links -> Output**.
Open's construction (pass1..wire) is kept and paid outside the hole. The chase and spelling (84.0 pf) are replaced
by z copies. Each copy is charged one hop (1.433 pf / 1.605 direct) plus `word_copy_le64_avx2` (1.02), and each
byte `word_copy_chunk32_byte` (0.017). That copy body costs 17.85 ms pf. The constructor that supplies
(E, S, Len) must fit inside these ceilings:

| ceiling (x1 ms) | pf | direct |
|---|---:|---:|
| bar: net 66.15 minus bar 8.05 (census-text oracle_value.md) | **58.10** (10.0 ns/phrase) | **83.32** (14.3 ns/phrase) |
| 10 GB/s: Links->Output cap 28.92 minus copy body 17.85 (map/prices.md s2) | **11.07** (1.90 ns/phrase) | none (Links->Output has no 10 GB/s cap) |

### Families
A resuming copy decoder needs (E), (S) and (Len) per phrase. Four acquisition families were examined:

- **F1, arithmetic resume (gap law).** For the copy t <- s of length l, keep g = x_t - x_s. Then
  x_{t+d} = x_{s+d} + g_{d-1} while the strands share an L-run. At a crossing,
  x_{t+d} = select_c(rank_c(x_{s+d}) + g_{d-1}). The end row is x_{t+l}. The source rows x_{s+d} must come from
  somewhere. The variants differ in where:
  - **F1a**: an oracle parse supplies (S, Len). The source rows come from walks: forward psi from the last cut,
    two-sided psi/LF from the nearest cuts, all source-interval offsets (decoder-side crossing detection), pi_R
    walks over the Links, or IPC (below).
  - **F1b**: the self-consistent zero-crossing parse. Copies are taken only where both strands stay in one run,
    with the start and end rows held.
  - **F1c**: a self-discovering parse. At each phrase start the decoder finds the rank-nearest held cut row
    (pred or succ), walks that source path by psi, derives the crossings and the end row, and logs walked rows
    for reuse (`pe_f1c.py`).
  - **F1d**: IPC, ISA propagation through copies. Every position's row (and run-boundary distance) is derived by
    gap arithmetic from its source and stored as per-position state, so nothing is walked.
- **F2, context identification.** Backward search over the decoded left context of each phrase end.
- **F3, induction onto a structural class.** A first-return map of psi on class rows (an elimination over C).
- **F4, non-text decoding order.** A bidirectional macro scheme resolved in run space.

## Exactness

### Conventions
- L is the BWT column and F = sorted(L).
- psi[j] is the L-row of F-row j's occurrence (stable).
- x_0 = p (primary), x_{t+1} = psi[x_t], T[t] = F[x_t], and L[x_{t+1}] = T[t].
- All 233 blocks are primitive: psi is one n-cycle, so distinct times have distinct rows.

### Laws

**Lemma G (gap law).**
- Statement: let x_s < x_t share the prefix T[s..s+d) = T[t..t+d), and let c = T[s+d-1]. Then
  g_d = g_{d-1} + #{y strictly between x_{s+d} and x_{t+d} : L[y] != c}, so g is monotone non-decreasing.
- Proof:
  - x_{s+d-1} and x_{t+d-1} lie in F-bucket c, and so does every row between them, because F is sorted.
  - psi restricted to bucket c is the order-preserving bijection onto {y : L[y] = c}.
  - So the g_{d-1} - 1 rows between them map exactly onto the c-rows strictly between the images. Every other row
    between the images has L != c.

**Corollary G2 (crossing law).** g_d > g_{d-1} if and only if x_{s+d} and x_{t+d} lie in different maximal L-runs.
At a crossing, the new row is one select, x_{t+d} = select_c(rank_c(x_{s+d}) + g_{d-1}): one data-dependent
access to the run structure. Off a crossing, the new row is an add.

**Lemma X (forced crossings).**
- Statement:
  - if x_s < x_t, every head-cut inside the copy forces a crossing at that offset (head-cut: x_{t+d} is a run
    head, 1 <= d <= l);
  - if x_s > x_t, every tail-cut does;
  - hence for ANY source choice, crossings >= min(H_in, T_in).
- Proof: g_d > 0, and a maximal run containing both x_{s+d} < x_{t+d} would contain x_{t+d} - 1 with L = c.
  That contradicts x_{t+d} being a head. Apply G2.

**Lemma J (twin break).** If g_{d-1} = 1 and offset d is a crossing, then x_{s+d} is the tail of its c-run, and
x_{t+d} is the head of the next c-run in row order. This is run-space arithmetic, still one lookup per crossing.

**Lemma K (context length).**
- Statement: any procedure determining x_{t+l} from left context must read at least l + 1 symbols. Summed over a
  parse, that is at least n + #phrases backward-search steps.
- Proof: x_{t+l} != x_{s+l} (primitive block), and both rows have the identical left context T[t..t+l).
- The forward (right-context) version is symmetric.

**Lemma C (class circularity).**
- The class C is a function of L, so it is computable from runs.
- The assignment "phrase i ends on element e of C" is a function of text order. It is the sub-sequence of the
  first-return order of psi on C (the tour of C) at phrase-end times.
- So restricting ends to C fixes the candidate set, not the assignment.
- Producing the assignment needs one of:
  - a tour of some C' that contains the used rows, i.e. an induction over C', which is a retained-set choice;
  - a walk (F1 or F2);
  - non-walk time samples (F4 / visit-lower-bound C2).

**Claim D (one dependent chain per block, cost-model claim).**
- In a self-discovering left-to-right decoder (F1b, F1c, F1d), the access chain is:
  - phrase k+1's source search is addressed by phrase k's end row;
  - its source fetch is addressed by the search result;
  - each crossing's select is addressed by the gap after the previous crossing;
  - the end row is the last crossing's result.
- The primary row is the only row-time pair known without decoding.
- So each block is one chain of data-dependent accesses, and memory-level parallelism exists only across blocks
  (k interleaved blocks per thread).

Per-block working sets (computed from r/233 = 65K runs and n/233 = 900K rows per block) against the i9 (256 KiB L2,
20 MiB L3 shared by 10 threads):

| structure | size per block |
|---|---|
| psi move table, >= 65K pieces x 5 B | >= 325 KB |
| run-boundary bitvector + rank, per-byte next-run lists, run table (select) | ~390-630 KB |
| held cut set (bitvector + times) | ~230 KB |
| F1c reuse log (0.547 n x 2.6 B) | 1.28 MB |
| IPC state (>= 20-bit row + boundary distance, >= 3 B/position) | >= 2.7 MB |
| output | 0.9 MB |

- With 10 concurrent blocks, each thread's share of L3 is about 2 MiB. Interleaving k >= 2 blocks per thread spills
  structures to DRAM.
- So a chain access costs at least the L3 dependent hop divided by k, with k <= 3-5 (rand_hop_l3_1m 21.27 ns 10T).
  That is at least the MLP-open L3 price of 4.45 ns.
- Even an L2-resident chain would cost 3.91 ns per access (rand_hop_l2_128k 10T).

**Dominance (Links walks).**
- If the source rows come from pi_R walks over the Links, the walks land only on retained visits. So they cost at
  least |U & R| hops, plus forced crossings x select.
- The full chase costs m hops and gives every retained time's row. That makes (E) free on the retained-class parse
  (0.956 z copies, 1.33% of bytes stepped).
- Measured |U & R| = 0.614 m (forward). The hops saved are (m - |U & R|) x hop = 14.7 pf / 16.5 direct. That is at
  most the forced selects, 13.07M x 1.33 = 17.4 ms.
- So the partial chase plus arithmetic costs at least the full chase:
  - forward variant: 40.7 vs 38.1 pf, 43.5 vs 42.6 direct;
  - the in-band steps to non-retained crossing sources (19%) make this strict.
- The two-sided variant (|U2 & R| = 0.452 m) needs an LF-first-return map, the inverse of pi_R. That costs m
  scatter writes, at least 35.3 ms, so it totals 69.9 pf / 72.0 direct.

### Checks and counterexamples
**Checks.**
- G (monotone), G2 (crossing iff different runs), X (head/tail cuts force crossings) and J (below/above) hold at
  every offset 0..l of every LZ77 copy in all 24 blocks: 619,005 copies, 22.2M offsets. J covers 314,080 twin
  phrases.
- The two-sided min-cover formula equals its rebuilt cover mask on all 24 blocks (`walk_cross_2sided_check`).

**Counterexamples and limits.**
- "The end step is a crossing" is not a law: 14 of 619,005 copies end without a crossing (11 in S1, 3 in S2).
- Lemma J needs gap 1. For |g| > 1 the target after a crossing is select(rank + g), not a run head.
- X is a lower bound only: forced = 0.649 of actual crossings.
- The zero-crossing parse (F1b) is optimistic: it takes the twin range (the next head/tail cut) as known, which a
  real decoder can only learn from the source rows.

### Boundary conditions
- **Periodic blocks:** none in the 233. The gap law needs no primitivity. Lemma K and the distinct-rows step do,
  and periodic blocks go through the periodicity-cyclic Q1 wrapper (reduce to the primitive root).
- **Primary row:** time 0 has row p, which is held from the start. Phrase 1 starts there. Every F1 variant starts
  its only chain at p.
- **RLE1 seams:** copies act on the BWT text (RLE1-encoded) and inverse RLE1 runs after them in settle. So cuts
  inside RLE1 patterns (4,710 in the census) need no special handling, provided the RLE1 state is carried across
  phrase boundaries in a fused settle.
- **CRC:** computed over the post-RLE1 output in settle; unchanged.
- **Malformed runs:** arithmetic rows are bounds-checked against n (cheap). None of the families changes the
  validation surface.

## Counts

### Samples and laws
Samples:
- S1 = census 12: fit 47 120 194 85 5 41; held 359 367 305 321 399 387.
- S2 = a disjoint 12 drawn with seed 2412: fit 81 118 3 164 53 180; held 311 333 293 423 377 415.
- 24 blocks in total: n 21,599,718, z 621,127, m 2,857,149.
- x1 scaling: per-byte counts by n (9.708), per-copy by z (9.377), retained visits by m (9.299).

Raw outputs: `pe12.jsonl`, `pe12b.jsonl`, `f1c24.jsonl`; aggregates `pe12_aggregate.txt`, `pe12b_aggregate.txt`;
x1 counts `priced.json`. All laws are True on all 24 blocks.

### Counts table

| quantity | S1 | S2 | x1 |
|---|---:|---:|---:|
| LZ77 copies; copied bytes | 310,775; 10,798,899 | 308,230; 10,798,697 | z = 5,824,154 |
| crossings along copies (nearest-in-rank source) | 1,079,811 (3.47/copy) | 1,069,057 (3.47) | **20.15M** (3.46 z) |
| forced crossings, min-side H_in/T_in (any source) | 706,275 (0.654) | 687,324 (0.643) | **13.07M** (2.24 z) |
| end step is a crossing | 310,764 / 310,775 | 308,227 / 308,230 | |
| crossing source positions that are LZ77 cuts | 0.269 | 0.264 | |
| crossing source rows that are Open-retained | 0.812 | 0.793 | |
| twin-prefix share of copied bytes | 0.548 | 0.556 | |
| >= 64 B phrases: crossings per phrase / per byte | 6.16 / 0.0202 | 6.24 / 0.0207 | |
| W_f: forward walk from last cut to each crossing source | 0.617 n | 0.637 n | 131.46M (0.627 n) |
| W_2: two-sided min cover (psi from cut a, LF from cut b) | 0.276 n | 0.282 n | 58.51M (0.279 n) |
| W_src: union of source intervals (decoder-side detection) | 0.617 n | 0.633 n | 131.01M (0.625 n) |
| W_full: forward walks covering whole source paths | 0.748 n | 0.755 n | 157.53M (0.751 n) |
| retained visits inside W_f / W_2 / W_full | 0.613 / 0.460 / 0.727 m | 0.614 / 0.445 / 0.727 m | 16.30M / 12.02M / 19.32M |
| zero-crossing two-sided parse: copies; stepped | 1.56 z; 0.260 n | 1.53 z; 0.252 n | |
| F1b self-consistent (start+end held): copies; stepped | 1.48 z; 0.338 n | 1.45 z; 0.340 n | 8.51M; 71.14M |
| F1c self-discovering parse (24 blocks): copies; crossings; walk union | | | 6.72M (1.153 z); 21.85M (3.25/copy); 114.78M (0.547 n) |
| LZ77 cut-row set: components / rows | 0.728 | 0.729 | ~4.24M components |

The two-sided cover is computed per gap between consecutive cuts a < b:
cost = (b - a + 1) - max spacing of a-1 < q_1 <= ... <= q_k < b.

### Class-restricted parses
Copies must END on a row of the class; elsewhere bytes are stepped. S1 shown; S2 is within 1-4%.

| class | % of LZ77 cuts (base % rows) | copies / z | stepped / n | stepped / m |
|---|---:|---:|---:|---:|
| run head | 67.31 (7.58) | 0.864 | 0.0612 | 0.462 |
| run tail | 65.97 (7.58) | 0.846 | 0.0867 | 0.655 |
| run boundary | 76.80 (9.73) | 0.900 | 0.0368 | 0.278 |
| thin-run boundary | 75.58 (9.04) | 0.894 | 0.0402 | 0.304 |
| Open retained | 85.62 (13.24) | **0.956** | **0.0133** | 0.101 |
| width-1 run | 56.47 (5.42) | 0.802 | 0.1396 | 1.054 |
| psi-piece start LF(head) | 65.28 (7.58) | 0.889 | 0.0573 | 0.433 |
| F-bucket start | 0.11 (0.01) | 0.003 | 0.9884 | 7.466 |
| (unrestricted) | 100 | 0.997 | 0.0001 | 0.001 |

### Reading
- Restricting phrase ends to a structural class is cheap in VALUE. Retained rows lose 4.4% of copies and step 1.3%
  of bytes. The class was never the obstruction; acquisition is (Lemma C).
- Run heads almost all fall inside phrases: H_in 818,145 vs r 818,480 in S1. So arithmetic resume pays about one
  forced select per run.

## Charged budget
All rows are ms x1; full table in `priced.md` (`price_pe.py`). Prices cited by line in the price_pe.py header:
- MLP gathers (i9p:4961/4968): L2 1.33, L3 4.45.
- Dependent hops (i9p:4912/4919): L2 3.91, L3 21.27.
- Navigation: screen 0.736 (decoder-algebra README:284-295, STOP); chase floor 0.933 (i9f); Open chase stage
  1.433 / 1.605 (i9f:56-58).
- Byte and row costs: le64 1.02, chunk 0.017/B, wire 0.214.
- DRAM streams: read 0.3035 / write 0.6196 per B, 10T (i9p:4881/4889).
- Settle: pf 14.50; direct 16.38 + 41.34.

### Constructor (Links->Output), x1 ms

| variant | pf | direct | vs 58.10 / 83.32 |
|---|---:|---:|---|
| any chase-free arithmetic resume: forced selects alone, L2 / L3 | 17.4 / 58.2 | same | vs **10 GB/s 11.07: excluded** (L1 price 8.8 needs a run structure <= 32 KiB; actual >= 260 KB) |
| same, with selects replaced by an IPC state stream (6 B/position, hot) | 21.4 | | vs 11.07: excluded |
| F1a forward walks W_f, free detection, screen nav, L2 select | 114.1 | 114.1 | excluded both |
| F1a two-sided W_2, free detection, screen nav, L2 select (partial: no tables, no (S, Len)) | 60.4 | 60.4 | pf excluded; direct under |
| F1a two-sided W_2, Open chase-stage nav, L2 select | 101.2 | 111.3 | excluded both |
| **F1a FULL**: W_2 + psi/LF move tables (2 x r x 0.86 analog) + minimal (S, Len) (1 L2/phrase), screen nav | **94.2** | **94.2** | **excluded both** |
| F1a FULL at chase-floor nav | 105.8 | 105.8 | excluded both |
| F1a decoder-side detection (rows on W_src), screen nav, L2 select | 113.8 | 113.8 | excluded both |
| F1a-IPC (oracle parse), all-L2 + hot state + minimal (S, Len) | 63.3 | 63.3 | pf excluded; direct under; **contradicted**: select structures >= 390 KB and state >= 1.7 MB/block vs 256 KiB L2 |
| F1a-IPC, L3 selects/fetch + hot state | 122.2 | 122.2 | excluded both |
| F1a-IPC, L3 + DRAM state | 539.3 | 539.3 | excluded both |
| F1a-Links forward pi_R walks + L2 selects | 40.7 | 43.5 | **dominated**: >= full chase 38.1 / 42.6 (not chase-free) |
| F1a-Links two-sided + pi_R inverse | 69.9 | 72.0 | dominated |
| F2 context identification, (n + z) steps x screen | 158.6 | 158.6 | excluded (2 rank ops/step at 5.2: 2241) |
| F3 induction onto C | Open variant | | covered: DE:14/78, visit-lower-bound A1/B1 (tour of C = chase) |
| F4 non-text order | | | covered: DE:119/134, visit-lower-bound C2 (needs SA samples at >= z rows) |
| **REDUCTION**: full chase + retained-class ends, (E) free | 38.1 | 42.6 | leaves (S, Len) <= **20.0 pf / 40.7 direct = 3.60 / 7.31 ns per phrase**; vs 10 GB/s 11.07: excluded |

### Whole decoders (Runs->Output; bar 180.85 / 260.99, cap 119.16 / 90.72), x1 ms

| variant | pf | direct | status |
|---|---:|---:|---|
| F1b self-consistent zero-crossing (free twin-range detection) | 237.7 | 280.9 | excluded both |
| F1c, screen nav (STOP) | 173.4 | 216.7 | under bar; over cap; nav price not attainable by a single chain (Claim D) |
| F1c, chase-floor nav | 200.3 | 243.6 | pf excluded; direct under; the floor needs Open's intra-block lanes, which F1c lacks |
| F1c, Open chase-stage nav | 268.7 | 335.4 | excluded both |
| F1c, single chain at L2 dependent hop (contradicted: table > 256 KiB) | 607.1 | 650.3 | excluded both |
| F1c, L3 MLP (>= 3 blocks/thread) | 680.9 | 724.1 | excluded; **break-even 0.790 pf / 1.061 direct ns per step** |
| F1d, all-L2 MLP + hot state (contradicted twice: MLP within one chain; L2 residency of >= 4 MB/block) | 106.2 | 149.4 | the only sub-cap figure (pf); void |
| F1d, all-L2 dependent chain + hot state (residency contradicted) | 197.3 | 240.5 | pf excluded |
| F1d, residency-consistent MLP + hot state | 204.3 | 247.5 | pf excluded; direct under (MLP contradicted by Claim D) |
| F1d, dependent chain (L2 search, L3 fetch/crossings) + hot state | 741.4 | 784.6 | excluded both |
| F1d, MLP + DRAM state (3 B r + 3 B w per position, 10T) | 763.6 | 806.8 | excluded both |
| F2' context whole decoder, chase-floor nav | 246.5 | 290.7 | excluded both |

### Conditional allowances (all are used only to make exclusions robust)
- Screen navigation 0.736 ns/B: 32 concurrent segments, construction given away, the M law is STOP.
- Chase floor and chase-stage prices applied to walks without Open's lane structure.
- L2 MLP prices for structures above 256 KiB.
- Hot 0.017 ns/B streaming for IPC state above L2 and L3. The sheet has no L3 stream price.
- Per-run table construction at the pass1_thin_run analog of 0.86 ns per run.
- (S, Len) at one L2 access per phrase: no known mechanism reaches this.
- Oracle parse and free crossing detection (F1a); free twin-range detection (F1b).

## Verdict
**IMPOSSIBILITY (scoped): no phrase-end-rank constructor without the chase in families F1-F4 clears the bound.**

**Scope.** Exact laws on the measured parses of 24 Wikidata blocks, the i9 price sheet at 0.5.35 and the Open
Links frame. Lower bounds use the LZ77 parse for forced crossings, and the F1c and F1b parses for the
self-discovering decoders.

**At 10 GB/s, ceiling 11.07 ms pf (no direct cap).**
- Any chase-free arithmetic resume pays at least 2.24 z forced selects, each a data-dependent access into a run
  structure of at least 260 KB per block: >= 17.4 ms at the L2 MLP price.
- Replacing those selects with streamed per-position state costs >= 21.4 ms even at hot prices.
- Any chase-including constructor costs >= the chase, 38.1 ms.
- Context identification costs >= n + z steps.
- F3 and F4 are covered by earlier ledger entries.

**At the bar ceilings, 58.10 pf / 83.32 direct.**
- Every chase-free F1 constructor is excluded in pf.
- In direct it is excluded once its navigation structures and a minimal (S, Len) are charged. The cheapest is
  F1a FULL at 94.2 ms, even at the STOP screen navigation price and with crossing detection given free.
- The only sub-ceiling figure (F1a-IPC all-L2, 63.3 direct) assumes L2 residency for at least 2 MB per block.
- Links-walk variants are partial chases dominated by the full chase.

**Whole decoders.** The sub-bar figures (F1c, F1d) all need memory-level parallelism inside one dependent chain,
or cache residency that the working sets contradict, or both.

**Changed premises established here (new to the ledger):**
1. Arithmetic resume is exact (G, G2, J). Crossings are forced at run heads/tails (X): about one select per
   maximal run. The class choice is cheap in value but does not address acquisition (C).
2. Arithmetic resume over Links walks is never cheaper than the chase (dominance).
3. **Reduction:** once the full chase is accepted, retained-class ends give (E) free. The phrase-end-rank
   obstruction becomes an (S, Len) obstruction with budget 20.0 pf / 40.7 direct (3.60 / 7.31 ns per phrase).
   This target cannot reach 10 GB/s: 38.1 > 11.07, and there is no direct cap.

**Single most informative next step.** Price (S, Len) acquisition given the tour for retained-class phrase ends
(0.956 z phrases) against 20.0 pf / 40.7 direct.
- First sub-question: does the source search need an m-entry structure, either a row-ordered PSV/NSV over
  retained-row times or a dynamic predecessor over retained rows?
- At the 0.86 ns/entry analog, one such pass costs 22.8 ms, which already exceeds the pf residual.
- If it is needed, the Links->Output copy route is closed at the pf bar, and it is closed for 10 GB/s in every
  mode.
- Separately, kempa-lz should check that its LZ77-from-runs schedule navigates fewer than W_src = 0.625 n rows.
  Otherwise this round's walk bounds apply to it unchanged.

## Replay
```sh
cd /home/user/mibz2/research/inversion-discovery/rounds/R1/phrase-end-ranks
python3 pe_counts.py 47 120 194 85 5 41 359 367 305 321 399 387 > pe12.jsonl    # ~25 s, laws + counts
python3 pe_counts.py 81 118 3 164 53 180 311 333 293 423 377 415 > pe12b.jsonl  # ~25 s (seed 2412 sample)
python3 aggregate.py pe12.jsonl > pe12_aggregate.txt; python3 aggregate.py pe12b.jsonl > pe12b_aggregate.txt
python3 pe_f1c.py 47 120 194 85 5 41 359 367 305 321 399 387 81 118 3 164 53 180 311 333 293 423 377 415 > f1c24.jsonl  # ~10 s
python3 price_pe.py > priced.md    # writes priced.json; every row of the two budget tables above
```
`pe_counts.py` uses the captures through `tools/blocks.py` and `map/census-text/ct.py` (lpf, greedy, sparse_table).
sa, lcp and isa serve only as analysis oracles for counting; no mechanism priced here is given them.
