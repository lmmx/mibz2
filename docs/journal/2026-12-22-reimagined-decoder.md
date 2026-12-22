# Reimagined decoder: three end-to-end algorithms, and what killed them

**Question (owner direction).** Starting from one bzip2 block (exact bytes, CRC), what would a decoder designed from scratch compute that today's does not, and what would it never compute? Three different end-to-end algorithms were proposed, each was attacked with real-block counts and measured machine prices, and the strongest was taken to a reference, a census and a paired kernel. Research only: nothing in `src/` changed and no i9 run was queued.

**Verdict: no proposal survives.** P (places first) is killed by its own kernel against today's representation: it is slower in all 12 paired rounds, with a median of **1.0755**, on a machine whose cache favours it, and its i9 ceiling is ≤ 4–11 % even if emission were free. Q (phrases first) is killed by a hop bound that alone exceeds the 10 GB/s budget. S (settled pieces) is killed by measured CRC-combine prices; its whole ceiling is below a double-digit gain.

## Worked example: `mississippi_missouri`, decoded places-first

`reference.py` builds the BWT of the 20-byte text, retains m = 10 rows and gives each retained row k a *word*: the text it spells before the next retained row. Today's decoder learns things in this order: visiting order, then bytes, then CRC. It chases ψ from the start row (tour 3 → 7 → 6 → 1 → 0 → 4 → 5 → 9 → 8 → 2) and appends each word:

```
tour  k:   3          7   6   1   0   4      5   9   8   2
word:      mississi   p   p   i   _   miss   o   u   r   i    -> mississippi_missouri
```

P changes the order in which the decoder learns things. It learns **where** each word goes before it learns **what** follows what. The same chase runs with lengths only, storing `off[k]` = bytes spelled before row k:

```
row k:  0   1   2   3  4   5   6  7  8   9
off[k]: 11  10  19  0  12  16  9  8  18  17      (words in row order: _ i i mississi miss o p p r u)
```

It then emits rows **in row order**, 0..m, each word written straight to `dst[off[k]..]`. Words and lengths are read sequentially, and only the store address is random. The tour-order spell pass (gather by code) and the codes array disappear. The settle pass (RLE1 and CRC) remains. Every block in `reference.py` decodes exactly under all four decoders (`ALL EXACT`).

**The awkward case breaks P outright.** `abababab` (BWT `bbbbaaaa`, p = 0) retains **m = 1** row, but its tour visits that row **4 times** to spell `ab` four times. `off[k]` is then not a function of k, so P has nowhere to put the second visit. `reference.py` refuses it (`4 visits > m = 1 (periodic)`), and the same holds for `{"a":1},` repeated 4 times. Any P implementation needs a periodicity check and the existing tour as a fallback. The Lean development already knows the boundary: `readoutTourLength = m` is proved only on a single cycle.

## Most surprising result

**The same row-order scatter is 11 % faster or 7.5 % slower, depending only on where the word bytes live.** Against a tour-order gather that reads each word through `off[k]` then `bytes[...]` (two *dependent* random loads), P won on the VM (round 1 median P/T **0.888**, round 2 with the settle copy kept **0.931**). The phase split shows why: that gather costs 278 ms, while the row-order emit costs 123 ms, because P turns dependent random loads into independent random **stores**, which the store buffer absorbs. Production does not pay that gather. `src/open.rs` keeps per-row `edges`/`lens`/`inline16` arrays, so a visit reads its word by direct index and over-copies 16 bytes freely into the tile. Against that layout, P loses every round (round 4: **1.0755**, range 1.031–1.107). The scatter also *cannot* over-copy, because a 16-byte store would clobber neighbours that are already placed, so it pays exact-length copies. The lever was never "random reads vs random writes". Today's representation has already removed the expensive half of the gather.

The second surprise concerns the target itself. In the release evidence for gate (b) (`bench/release-decode-parallel-x4/20261221T024256Z-61f817308192`, pin `61f81730`, i9, 10T), the `decode_parallel` call on Wikidata ×4 measures **api_s = 143.6 ms** inside a **252.9 ms** process wall (read 16.9 ms, hash verify 57.5 ms, the rest exit/munmap). 83.88 ms is therefore 58 % of today's API time. A fresh 838.8 MB output at the i9's measured 16.14 GB/s 10-thread write bandwidth needs **≈ 52 ms of wall for the stores alone** (62 % of the 10 GB/s budget), plus ≈ 84 ms CPU (≈ 8.4 ms wall) of first-touch faults. Whatever the algorithm, at 10 GB/s fresh output leaves about 25–30 ms of wall for everything else.

## What a from-scratch decoder would and would not compute

| | P: places first | Q: phrases first | S: settled pieces |
|---|---|---|---|
| idea | learn offsets before bytes; emit rows in storage order | describe the output as a copy program (LZ-style phrases) derived from run structure, then execute it | do inverse BWT, RLE1 and CRC as one computation over pieces: per (word, incoming RLE1 state) memo of expansion, exit state and zero-seeded CRC; block CRC by `reg = shift(reg, len) ⊕ crc0` |
| learns | offset of every row → bytes → CRC | text position of every row → phrase boundaries → bytes | piece expansions and CRC transfers → block CRC without a byte pass |
| would compute that today doesn't | `off[k]` per row (a prefix sum along the tour) | text positions for all n rows; a phrase list | per-piece CRC/RLE1 transfer functions |
| would never compute | the codes array; the tour-order gather | the retained-row tour; per-row words | the per-byte CRC fold; the separate RLE1 scan |
| passes removed | spell (gather); codes | chase, spell | settle's byte loop (replaced by combines) |
| periodic block | **breaks** (off not a function; fallback needed) | fine (positions are per text row) | fine |
| tiny-block trace (`reference.py`) | 10 offsets, 10 scatters | 20 hops, 14 commands (`json_toy`: 43 hops, 21 commands) | 10 combines |

Non-Open blocks: all three keep today's fallback route. On Wikidata ×1 they are 198 blocks carrying 8,892 post-RLE1 bytes, which is negligible on this corpus and unchanged by any proposal.

## Kills, with whole-cost bounds

Counts are Wikidata ×1, 233 Open blocks (×4 for the target): n = 209,697,662, m = 26,567,581 (12.67 %), mean word 7.89 B, literal rows 81.58 %, LONG (> 16 B) visits 1,708,133. Prices are i9 atlas primitives (`research/cost-map/results/i9-prices.json`), with κ ≈ 0.104 wall/CPU at 10T. The target is `decode_parallel` fresh, API 143.6 ms; a double-digit gain means ≥ 14.4 ms wall ≈ ≥ 138 ms CPU ×4.

**Q, phrases first: killed by hop count.** Copy commands need text positions; with only ψ and p available, every position costs a hop, so Q needs **n hops** rather than m (8× more on ×4, 4.3× on the distinct sample). Even at the optimistic L2 MLP price, the bound is 4 × 209.7 M × 1.33 ns = **1,116 ms CPU ≈ 116 ms wall**. That alone exceeds 83.88 ms and is 81 % of today's whole API time. The ψ table over n rows is 3.6 MB, an L3 working set, so 4.45 ns is the honest price, which gives ≈ 390 ms wall. Any route that reaches positions in m hops is P. The copy program itself would hold ≥ ≈ 18.5 M commands (0.70 m), consistent with the earlier copy-program census (3.34 M commands + 15.1 M literal intervals; whole-span reverse emission STOP).

**S, settled pieces: killed by combine price.** A piece-level CRC replaces about 0.095 ns/byte of fused settle (`settle_l1_byte`) with one serial combine per visit. The measured dictionary-CRC combine is **14.7 ns** (L07, stopped), which puts break-even at ≈ 155 B per piece, against observed means of 7.89 B (×4) and 4.26 B (distinct). Cost: 4 × 26.57 M × 14.7 ns = 1,562 ms CPU against ≈ 80 ms for the settle it replaces. An unmeasured, optimistic 3.5 ns combine still costs 372 ms. The ceiling is independent of price: the whole fused settle is ≈ 80 ms CPU ×4 ≈ **8.3 ms wall**, so S cannot reach double digits even at zero cost. The per-word memo (206,078 distinct words per-block summed) adds a lookup per visit and is not priced: **unknown cost, not given a price.**

**P, places first: the strongest survivor on paper, killed by measurement and ceiling.**
- *Ceiling.* P can delete only production's tour-order spell: short-word copies `word_copy_le16` 0.52 ns × m = 13.8 ms CPU ×1, and the LONG exit branch, up to 14.11 ns × 1.708 M = 24.1 ms. LONG bytes (63 % of output) still have to be copied in some order. A free emission would save ≤ 37.9 ms ×1 = 152 ms CPU ×4 ≈ **15.8 ms wall (11 %)**; deleting only the short-word part saves ≈ 5.7 ms (4 %). P adds an offsets store per hop, which is random over 4m bytes, and a scatter.
- *i9-geometry stream census* (`src/bin/streams.rs`, every load and store of both kernels replayed through L1d 32 KiB/8-way + L2 256 KiB/4-way): P has **1.82×** the random L2 misses of T (1.945 vs 1.066 per word; 0.847 of them stores) and 5× the dirty writebacks (0.946 vs 0.181 per word). On the distinct sample the figures are 2.42 vs 1.51 per word. At the VM's 2 MiB L2 the same replay gives 0.256 vs 0.163, so the VM is P's best case.
- *Kernel* (below): P loses against the production layout on that best case.
- *Row-order page traffic:* 0.867 page switches per word against 6,649 in total for tour order. Fresh output pages would be faulted in permutation order, which loses the sequential first-touch path. This is **unknown cost, flagged**; it only adds to P's deficit.

## Real-block census, including a distinct sample

| | Wikidata Open 233 (×1) | distinct sample: dump start, 362 blocks n ≥ 800 k |
|---|---|---|
| n / m | 209.7 M / 26.57 M (12.67 %) | 325.8 M / 76.48 M (**23.48 %**) |
| mean word | 7.89 B | 4.26 B |
| P row-order L2 misses (dst only) | 0.318 / word (2.58× compulsory) | 0.388 / word (5.84×) |
| words ≥ 64 B | 2.51 % (63.3 % of bytes) | 0.70 % (24.6 % of bytes) |

The distinct dump-start blocks retain **about 2× as many visits per byte** as the ×4 benchmark (m/n quartiles 0.22/0.24/0.256 against 0.106/0.113/0.131), and every per-visit cost above scales with that ratio. Caveat: the distinct sample was not filtered by Open admission. Repeated copies are not what made any proposal look good. Every proposal is worse on distinct data, because its costs are per visit or per word.

## Pre-registered prediction (algorithm P, "places first")

Experiment: `research/explorations/reimagined-decoder/src/bin/price.rs` on the
233 Open blocks of `corpora/wikidata.bz2` ×1, development VM (4 cores, 2 MiB
L2 per core, which holds a whole 900 KB block destination and therefore
*favours* P's row-order scatter). Arms: T = today's order (chase writes codes,
spell in tour order into an 8 KiB tile, CRC+copy to dst); P = length-only chase
that stores `off[k]`, then row-order put of each word to `dst[off[k]]`, then
CRC over dst. Both arms validated byte-for-byte and CRC-equal before timing.
9 rounds, round 0 unscored, alternating first arm.

Prediction: median paired P/T ≥ 1.05 (P slower), emission phase alone ≥ 1.2.
Decision rule: P survives to an i9 request only if the median paired P/T ≤ 0.95
on this VM. Otherwise STOP; no i9 run is asked for.

*(The section above was committed and pushed as `866d46bf12` before any timing ran.)*

## Experiment results (VM, single thread, warm recycled buffers, 233 Open blocks)

| round | arms | median | range | reading |
|---|---|---|---|---|
| 1 `price` | T (codes, gather via `off`/`bytes`, tile, CRC+copy) vs P (scatter straight to dst, CRC) | **P/T 0.888** | 0.664–0.929 | prediction falsified against *this* T |
| 2 `price` | + P2 (scatter into recycled text, then CRC+copy: the settle a real decoder keeps) | P/T 0.913, **P2/T 0.931** | 0.869–0.961 | win persists with settle kept |
| — `phases` | phase split | T chase 400 ms, T gather 278 ms; P chase 462 ms, P emit 123 ms | 7 rounds | the win is the dependent gather (`off` → `bytes`) |
| 3 `slots` | 32 B slot (next, len, 24 inline) for both | P3/T3 1.49 | 1.22–2.17 | slot footprint (32 B × m) spills both; diagnostic only |
| 4 `layout` | **production layout** (`edges`, `lens`, `inline16`, tape): T4 fused walk with 16 B over-copy vs P4 exact-length scatter + settle copy | **P4/T4 1.0755** | 1.031–1.107, 12/12 rounds P slower | **prediction holds against today's representation** |

All arms are validated byte-for-byte and CRC-equal before timing. Every round used the same blocks, rotated, with arm order alternated or permuted. Rounds 1–2 compared P against a T arm that was not today's decoder. Comparing against an arm production does not resemble is exactly the trap the brief warns about, and the phase split is what exposed it. No fresh-output or i9 numbers were produced; this round does no i9 queue work.

## Correctness claim and proposed Lean statement (P)

*Plain English.* Suppose the retained rows form a single cycle under ψ (the tour visits each row exactly once). Let `off k` be the total length of the words visited before row k, starting from the start row. Then writing each word `w k` at `off k`, in **any** order of rows, produces exactly the tour readout. If the cycle condition fails (a periodic block), `off` is not well defined and the claim does not apply.

```lean
-- proposed, against LeanBwt.Cost (tourReadout, readoutTourLength, spelledLength_eq)
theorem placedReadout_eq_tourReadout {α ι : Type*} [DecidableEq ι]
    (S : WordIET α ι) (hS : S.WellFormed) (hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    (p : ℕ) (hp : p < S.totalWidth) (n : ℕ)
    (hcyc : readoutTourLength S hS hw p hp 0 n = S.totalWidth)   -- single cycle
    (σ : Equiv.Perm (Fin S.totalWidth)) :                         -- any emission order
    placeAll S (offsets S p) σ (List.replicate n default) = tourReadout S p 0 n
-- and its boundary: ¬ hcyc → ¬ Function.Injective (visitRow S p)  (periodic counterexample `abababab`)
```

`placeAll` folds `Function.update`-style block writes over σ; `offsets` is the prefix sum of word lengths along the tour. The statement is proposed only; it was not proved this round, since the kernel killed P first.

## What would have to be true for P to beat today

1. Today's spell would have to pay a dependent second load per visit. It does not (`inline16`/`lens` by direct index), and round 4 measures the result.
2. The row-order scatter would have to stay in cache. The i9's 256 KiB L2 cannot hold a 900 KB destination (1.82× random L2 misses, 5× writebacks).
3. The ceiling would have to exceed 10 %. With free emission it is 11 %, and a realistic deletion is about 4 %.

None holds. The cheapest settling experiment was round 4: the same machine, the most favourable cache, and today's layout. It settled the question against P without an i9 run.

## Ruled out, and what is still open

- *Ruled out (scoped to the mechanisms and prices above):* places-first emission as an end-to-end algorithm; position-first copy programs (n-hop bound); piece-level CRC/RLE1 settlement (combine price; ≤ 8.3 ms ceiling).
- *Open:* nothing here argues for a new decoder shape. The binding facts are the 52 ms fresh-store floor and m/n roughly doubling on distinct data. A route to 83.88 ms has to shrink per-visit work on high-m blocks *and* overlap the output stores. A reordering of the same per-visit work does neither.
- *Not attempted:* fresh-output timing (`price --fresh` exists but was not run as evidence); any i9 measurement.

## Reproduce

```
python3 -I research/explorations/reimagined-decoder/reference.py          # ALL EXACT, traces
cd research/explorations/reimagined-decoder && cargo build --release && cd -
R=research/explorations/reimagined-decoder/target/release
$R/reimagined-decoder corpora/wikidata.bz2                   # census (results/census-open233.*)
$R/reimagined-decoder --sample <dump-start chunk> 400        # distinct sample
$R/streams corpora/wikidata.bz2                              # i9-geometry stream replay; STREAMS_L2=2048,16 for VM
$R/price corpora/wikidata.bz2 12; $R/phases corpora/wikidata.bz2 7
$R/slots corpora/wikidata.bz2 12; $R/layout corpora/wikidata.bz2 12
```
