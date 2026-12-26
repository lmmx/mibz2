# W1 inventor, angle "short-context-blocks": the short-context regime does not alternate, and the retained set's exchange rate

Status: FINAL for W1 (inventor). The forecast section (s5) is **FROZEN**. Build-free: Python 3 + numpy on the
`tools/blocks.py` captures, no crate build, no hardware, no VM timings. HELD splits were never read: x1 TRAIN is
`ord < 117`, distinct DEV is `ord % 50 == 0`, and every script calls `B.split(sset)[0]` or lists DEV/TRAIN ids
explicitly. All scripts and raw outputs are in `waves/W1/short-context-blocks/`, and every number below has a
witness command (s8). Prices come from the frozen `model/MODEL.md`. Every count is E0 (exact counts on
captures). The elimination counts come from an exact replay of Open's construction, validated against the cost
map (s2).

## 0. Verdicts

| key | body | x1 net (ms x1), central [lo, hi] | distinct net (x1-equivalent ms) | verdict |
|---|---|---:|---:|---|
| A | regime-adaptive retained set: dense blocks take LIMIT 24 | **+0.52 [-0.05, +0.82]** | +5.49 [-0.78, +8.83]; -1.67 if the unexplained distinct residual scales with retained rows | **sub-bar** (composition element) |
| A' | as A, plus sparse blocks at LIMIT 20 | +1.09 [-3.17, +3.24] | +5.72 [-0.95, +9.26] | sub-bar (wider downside on Wikidata) |
| B | convert thin structure to strips (LF-exact towers T1w8; perforated alternations PF1) | T1w8 -4.66 [-6.68, -1.22]; PF1 -20.41 [-27.73, -13.46] | T1w8 -4.64; PF1 -44.91 | **stop** |
| C | per-context-interval alternation template (a 2-byte shuffle piece instead of its runs) | ceiling +6.66 at free construction; -2.0 central with a rank realisation | ceiling +11.4 at free construction | **stop** |

Family-level result: **every retained set defined by run width is worth at most +2.22 ms x1 on Wikidata.** That
is the oracle per-block LIMIT with zero decision cost; it is +2.31 even with the dense cap relaxed to 256,000.
On distinct it is worth at most +9.51 (or +10.95 with that cap) x1-equivalent ms. For the destination, the
retained-set width knob is closed at under a quarter of the bar.

"x1-equivalent ms" for distinct means the DEV split's cost scaled to the x1 byte volume:
209,697,662 / 53,996,782 = 3.8835. The distinct regime is priced separately (MODEL s3 rule 6). It is not part of
the destination and is reported so that a body which wins only there is visible.

## 1. Inputs read, and the prior closures this angle touches (exact assumptions)

Read: campaign `README.md` (rules 1-9, evidence classes); `model/MODEL.md` (s0-s7 + Corrections);
`map/open-route.md` (s0 facts; the front s2.2; caps s10; admission; bits and `lanes::fits`);
`census/base.py`, `census/bands.py`; `model/inputs/` (pic-DECISION, pic-vocab_prices with its corrections,
lessons-R1, stops-a/b/c, twm-LEDGER). In the prior inversion-discovery campaign (ref `ph`): MANIFEST, plus the
STOP files listed below. Source read (no edits): `src/open.rs` 2324-2420 (`LIMIT`, `Cap`, `OpenCellsOf::cap`),
`src/cells_lazy.rs:18-28`, `src/runs.rs:100-216` (records), `src/runs/ranks.rs` assert sites,
`src/open/lanes.rs:52` (`fits`). The arena functions of
`research/explorations/bulk-operation-synthesis/dsl.py` (sha256 e411b3ac..., commit bb7417c9) are copied
verbatim into `elim_replay.py`.

Prior closures, with the exact assumptions under which they closed:

| prior STOP | what it priced | exact assumption that binds | relation to this angle |
|---|---|---|---|
| principal P4, "rule-only elimination moves the LIMIT knee" | LIMIT 4 and 2 vs 16, from the shipped byte-exact LIMIT sweep | prices from map/prices s3: visit 3.38 ns, step 11.00 (5.5 with join() removed), strip 11.69, band 11.68. Lowering LIMIT loses +5.7 and +31 ms. Scope: "Open-shaped retained sets defined by run width; any per-strip construction price >= 8 ns". It also notes that "a class-selective rule is untested" | Body A moves the knee **up**, per regime, at 0.5.38 prices (visit 2.17, step 8.0). P4 priced only lowering. |
| R3 adaptive-retained-set, M1 | a local rule drops thin runs from R before construction | **P8 forward-simulation prices** (+26-35 P8 steps and +2-2.8 bands per removed thin run); best local rule -1.45 ms; the oracle -3.42 at 8 ns/step | Body B is the same direction (thin to strip), priced with Open's own elimination instead of P8 |
| R3 C8 | raising LIMIT to 24/32 | **under P8 only**: visits +26.6% at 2.777 ns (19.6 ms) against at most ~5 ms of P8 gain | Body A uses Open's construction, not P8. C8 never priced it. |
| R3 M2 | post-seal band contraction K=8 | link price 7.4 ns binds (reopen needs <= 6.1) | not reopened |
| R1 literal-streaks | removing literal visits (skip-wiring, towers A) | per-row composition: 1.73 ns per removed row against a saving of 2.39-2.55; towers A -5.0..-8.7 through rewiring | Body B's towers use no rewiring. They become strips in Open's own arena. |
| R7 pair-quotient-induction | induction on a pair quotient | theorem T2: any exact interval form that keeps the exceptions refines Open's arena and takes >= Open's steps; the natural forms take 2.04-2.27x Open's steps | Body C's interval realisation is inside T2 |
| R5 qfree | consumer over pieces | pieces = band ∩ thin run = 0.5436 m | not reopened |
| R6 mtf-window | MTF-window-local decisions in Pass 1 | bounded-window impossibility for the arena decisions | Body A's decision is one per block, not per window |
| R1 periodicity-cyclic | periodic stretches emitted by self-copy | ceiling 0.98 ms (below the bar) | Body C's periodic sub-case is below that ceiling (s3, I3) |
| MODEL s6 rows | literal contraction 1.5-1.9; per-byte traversal (n hops x >= 1.3 ns); right-end elimination order (>= d2); wiring variants (ThinQ <= 128 KB) | as stated there | Body C's rank realisation is in the per-byte traversal row |

## 2. Method: an exact replay of Open's construction for any retained set

`elim_replay.py replay(runs, p, n, keep_fn=None, limit=16)` rebuilds Open's arena from the maximal runs and runs
right-end elimination exactly. It uses the DSL's `split_pieces`, `hist_from_pieces`,
`strips_and_dom_gaps_from_pieces`, `build_arena_from_strips_rank` and `_bucket_base`, copied verbatim, plus an
O(1)-per-step doubly-linked elimination. It then cuts the final nodes at queue-byte boundaries into bands. It
returns m, strips ns, initial nodes N0, final nodes Nf, steps (bot/top/equal), joins, tape bytes, bands
(short/long), and LONG visits. `limit` sets the width rule. `keep_fn(pos, c, w)` overrides the keep decision for
any thin piece except p's.

**Validation, on all 117 TRAIN blocks against `research/cost-map/results/block-costs.tsv` (the ord-th Open
block):**
- **Exact on 13 counters:** m, strips, init_nodes, final_nodes, steps, bot/top/equal, puts (= joins), put_bytes
  (= tape), bands, bands_short and bands_long. Mismatches: 0 on each, over 117 blocks.
- **LONG visits:** differ on 14 blocks by a total of +145 out of 835,544 (0.017%). The replay classes a word by
  its tape length (>= 16). The shipped spelling class is taken after `edited_length`'s RLE1 edits.
- **Run time:** about 0.1-0.3 s a block.
- **Witness:** `python3 replay_census.py x1 > out/replay-x1-train.jsonl; python3 validate_replay.py`, output in
  `out/validate-replay.txt`.

The replay is the deterministic construction itself, not a simulation of a different one. That makes it the
instrument this angle needed: R3 had used P8 and P4 had used older prices.

## 3. Invariants (new; TRAIN and DEV only)

**I1. Thin anatomy is regime-invariant per thin run; the distinct regime simply has more runs.**
(`census_sc.py`, `summarize_anatomy.py`, `out/anatomy-summary.txt`)

| quantity | x1 TRAIN (117) | distinct DEV (60) |
|---|---:|---:|
| n / r / m | 105,298,817 / 7,632,909 / 13,042,101 | 53,996,782 / 7,056,633 / 12,148,478 |
| n/m, r/n | 8.074, 0.0725 | 4.445, 0.1307 |
| rows per thin run | 1.797 | 1.773 |
| retained rows by width w1 / w2 / w3-4 / w5-8 / w9-16 | .425 / .119 / .113 / .123 / .219 | .411 / .151 / .138 / .144 / .155 |
| thin rows with head lcp <= 2 / <= 4 / <= 8; median of block medians | .214 / .721 / .791; 3 | .133 / .599 / .722; 4 |
| thin rows by MTF rank 1 / 2 / 3 / >= 4 | .183 / .085 / .068 / .665 | .224 / .091 / .068 / .616 |
| thin rows in >= 17-row L windows with <= 2 / <= 3 bytes | .225 / .346 | .189 / .288 |
| exactly periodic run patterns (q <= 4, >= 3 periods); spanning >= 17 rows | .0099; .0066 | .0041; .0007 |
| perforated convertible (c h c h ... c, single-row holes, >= 17 c-rows) | .0485 (5.39 rows/run) | .0571 (5.16 rows/run) |
| thin rows in recurring L windows k = 8 / 16 | .365 / .121 | .362 / .097 |

The distinct regime's run boundaries are not shallower: the median head lcp is 4 against 3. Its thin rows are
not more few-byte. They are high-alphabet, aperiodic left branchings, like Wikidata's, at 1.8x the density.

**I2. Context intervals do not alternate where a template could amortise (the angle's premise, refuted).**
(`ctx_intervals.py`, `out/ctx-intervals.txt`; lcp is used only as an oracle for counting.) For depth d, the
context interval of a row is the maximal row range with lcp >= d.

| depth d | x1: thin rows in intervals with <= 2 distinct L | x1: same, in intervals >= 17 rows | x1: in intervals <= 2 rows | distinct: <= 2 distinct L | distinct: >= 17 rows | distinct: <= 2 rows |
|---:|---:|---:|---:|---:|---:|---:|
| 2 | .024 | .009 | .003 | .022 | .010 | .004 |
| 3 | .203 | .040 | .036 | .114 | .029 | .032 |
| 4 | .677 | .047 | .347 | .552 | .048 | .304 |
| 6 | .810 | .042 | .473 | .717 | .045 | .439 |
| 8 | .830 | .038 | .496 | .765 | .035 | .491 |
| 12 | .858 | .032 | .524 | .811 | .021 | .547 |

- **Union over these depths:** thin rows that lie, at some depth, in an interval of >= 17 rows with <= 2
  distinct L bytes. That is **1,286,269 = 0.0986** of thin rows on x1 and **1,125,615 = 0.0927** on distinct.
- **Low alternation is mostly tiny intervals.** The high "<= 2 distinct" share at depth >= 4 comes from
  intervals of <= 2 rows, and those are trivially <= 2 bytes.
- **Wide intervals are high-alphabet.** The row-weighted mean distinct L per interval is 6.7 at depth 4 on
  distinct (4.8 on x1).

**I3. Exact periodicity is below 1% of thin rows in both regimes** (I1 table). A periodic-template sub-case
cannot exceed R1 periodicity-cyclic's 0.98 ms ceiling.

**I4. Why distinct blocks cost more per byte: run density, plus a residual the count model does not explain.**
(`penalty.py`, `residual.py`, `out/penalty.txt`, `out/residual.txt`.) MODEL s1 stage prices applied to exact
per-block counts:
- **Huffman symbols.** S is counted from the runs as one literal plus floor(log2 w) run digits a run, plus EOB.
  It matches the cost map: 106,150 against 106,149 a TRAIN block.
- **Modelled per byte:** x1 1.450 ns/B (x 209.7 MB = 304.0 ms x1, matching MODEL's ~300-306) and distinct 2.099
  ns/B, a ratio of **1.448**. With 0.5.35 prices (MTF + Pass 1 = 67 ms) the ratio is 1.475.
- **Where the modelled excess sits:** 55.4% in lane stages (chase .171, spelling .147, wiring .102,
  elimination .058, seal .047, tape .023, arena .005) and 44.7% in Huffman + front (.198 + .249).
- **Measured:** 1.78-1.82x user CPU per byte (0.5.35 held-out call, bundle 4cc6dcbb, E3; inputs/pic-vocab_prices
  "Held-out call"). That leaves **0.48-0.54 ns/B unexplained, 58-61% of the excess explained**: 432-488 µs a
  distinct block, **2.13-2.41 ns per retained row**, or 3.7-4.2 ns per run.
- **Implication.** The distinct penalty is per-run density plus a residency-shaped residual. Distinct blocks
  hold m ≈ 202K, so Links is about 800 KiB and the modelled per-block working set is 1.84 MiB, against 1.66 for
  the x1 dense blocks. No L-pattern effect is visible.

**I5. The strip exchange rate and the break-even width (the main new invariant).** (`exchange.py`,
`out/exchange.txt`.) Turning the strips of width a+1..b into thin runs removes, per strip:

| step | x1: steps | x1: bands | x1: long bands | x1: rows that become visits | x1: w* | distinct: steps | distinct: bands | distinct: long bands | distinct: rows that become visits | distinct: w* |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 16 -> 18 | 3.20 | 0.76 | 0.14 | 17.52 | 25.5 | 4.51 | 1.38 | 0.24 | 17.53 | 36.5 |
| 18 -> 20 | 3.25 | 0.77 | 0.14 | 19.50 | 25.8 | 4.48 | 1.42 | 0.23 | 19.51 | 36.5 |
| 20 -> 24 | 2.98 | 0.70 | 0.12 | 22.48 | 23.8 | 4.58 | 1.46 | 0.23 | 22.54 | 37.3 |
| 24 -> 32 | 3.39 | 0.94 | 0.15 | 27.83 | 27.8 | 4.62 | 1.55 | 0.23 | 28.19 | 38.2 |

- **Break-even width:** w* = (arena 11.54 + 8.0 x steps + 19.0 x bands + 18.5 x long bands) / 2.17. A strip
  narrower than w* costs more to construct than its rows cost to visit.
- **Per-strip value of removal:** +13.2 / +8.5 / +0.1 / +0.1 ns on x1 against +42.9 / +39.0 / +33.3 / +24.4 ns on
  distinct.
- **Meaning.** The marginal strip in a short-context block drags 1.4x the elimination steps and 1.8x the bands
  of a Wikidata strip. The shipped LIMIT 16 is below w* in both regimes (24-28 on x1, 36-38 on distinct). On
  Wikidata the region 20-32 is flat: about 0.1 ns a strip.
- **w* is a price ratio** and moves with any body that changes the visit price or the step and band prices
  (s7, Q3).

**I6. Strip value is not additive: it depends on the neighbours.** (`policy_test.py`, `out/policy-*.txt`; 12
TRAIN and 12 DEV blocks.) This is per strip converted to thin, runs of width 17-32, front-decidable predicates:

| predicate | x1: ns a strip | distinct: ns a strip |
|---|---:|---:|
| all | +4.8 | +32.5 |
| both neighbours thin | +1.8 | +33.8 |
| a neighbour is a strip | -28.4 | -0.7 |
| MTF rank 1 | -13.8 | +42.6 |
| rank >= 2 | -8.2 | +14.6 |
| width 17-24 | +4.4 | +38.0 |
| width 25-32 | -18.2 | +14.9 |

- On x1, RANK1 + RANK2P = -165.8 µs against ALL +82.2 µs, so subsets interact.
- No front-decidable predicate beats width. A retained-set chooser needs a joint model, not a per-run score,
  which is consistent with R3 M1.

**I7. A strip created from thin structure costs 1.9-6.4 elimination steps and 0.9-1.6 bands** (Body B
counts):
- T1w8 on x1: 1.92 steps and 0.92 bands a strip.
- PF1 on x1: 6.41 steps and 1.50 bands a strip; on distinct, 5.69 and 1.59.
- Its width is 10.6 rows (T1w8) or 5.4 (PF1), far below w*.

**I8. In the distinct regime the dense cap binds before w* is reached.** (`headroom.py`, `out/headroom.txt`.)
The cap is `m <= min(256,000, 0.27 n)`, which is 243,000 at n = 900,000:
- **At shipped LIMIT 16:** DEV's minimum headroom is 0.82%.
- **At LIMIT 24:** 9 of 60 DEV blocks overflow, and 26 at LIMIT 32.
- **Predictability:** m24/n ≈ 1.097 (r/max_len) + 0.106 on DEV, residual sd 0.0109 (in m/n units).
- **Cost of an overflow:** under any raised-LIMIT body it costs a front re-run. That is about 0.33 ms of a
  distinct block (0.18 ms x r/r_x1mean of 1.81), 1.3 x1-equivalent ms after scaling. Body A gains 37 µs per
  affected DEV block, so one overflow costs about 9 blocks' gain.

## 4. Prices used (frozen MODEL s2 + vocab corrections; `price.py` docstring)

| unit | central [lo, hi] ns | basis |
|---|---|---|
| retained row (visit) | 2.17 [1.93, 2.6] | MODEL s2 "removed visit, realistic 2.17 (2.6 optimistic)"; vocab correction: chase 1.10 + visit work 0.557 + wire_row 0.214 + record ~0.22; direct measurement 1.93 |
| extra per ADDED row (unfavourable end only) | 0 [0, 0.4] | queue u16 and tape share not inside 2.17 |
| LONG visit surcharge | 9.0 [8.6, 13.6] | LONG 9.6 - short 0.61; `word_copy_long_exit` 14.11 - 0.52 |
| strip (arena) | 11.54 [8.0, 12.4] | `elim_construct_strip`; lo for MODEL's "STALE before V6b"; hi + the front's strip record net of a thin-run push |
| elimination step (all in) | 8.0 [6.8, 9.2] | MODEL s2 |
| seal per band; per long band | 13.0 [9.3, 13.0]; +18.5 | MODEL s2; vocab `elim_seal_band` 9.3 |
| wiring per band | 6.0 [3.5, 9.22] | MODEL s2 (3.5-4.0 marginal .. 9.22 backend-stalled) |
| tape byte | 0.017 [0, 0.095] | `put_byte` 0.095 may already be inside "step all in" |
| wide thin run (17..L) in the front | 0.5 [0, 3.65] | second 32 B iota store; hi = one extra mispredict |
| working-set byte per block | 0.0178 [0.0089, 0.036] | MODEL s4: about 3 cycles a line for a write miss and again for the refetch; every Open block is above the 2 MiB share |
| cap refusal | one front pass, 0.18 ms x1-block x r / r_x1mean | front ~40-44 ms x1 / 233 |

'fav' and 'unf' take each unit price's end favourable or unfavourable to the body, given the sign of its count
change.

## 5. FROZEN forecast (MODEL s7 form)

FROZEN 2026-12-26, before any HELD split was read. Counts are on TRAIN (x1, scaled by n to 233 blocks, x 1.9915)
and DEV (distinct, scaled to x1 volume, x 3.8835). The rule threshold below was chosen on TRAIN/DEV
(in-sample). It was backed off from the in-sample optimum (0.145) to 0.14 for cap headroom.

### Body A: regime-adaptive retained set (dense blocks at LIMIT 24)

**1. Signature.**
- **Input:** the block's symbol bitmaps (`lit`, `one`) and the MTF front, as shipped.
- **Decision:** `L = 24 if literals*100 >= 10*max_len && literals*100 < 14*max_len else 16`.
  - `literals = popcount(lit)` is already computed before the front for `MAX_LITERALS` and `too_many_strips`.
  - `literals*10 >= max_len` is the front's own DENSE_STRIPS predicate. r = literals ± 1.
  - records and n are only known after the front, so they cannot be used.
- **Intermediate:** the shipped `Ranks` (u16 rank queues + strips), with thin = maximal runs of width <= L.
  - A run of width 17..L writes two 32 B iota stores: ranks low..low+31, of which w are used.
  - OutQ16 chunks carry 32 slots of slack: CHUNK 992 instead of 1,008 in STRIDE 1,024.
  - Every later stage is unchanged: Narrow arena, elimination, seal, wiring, edited_length, Program::capture,
    chase, emit.
- **Replaces:** nothing removed outright. It shifts work from arena, elimination, seal and wiring into visits on
  the 11/117 x1 and 38/60 distinct blocks that take L = 24.

**2. Constructor price first** (new work, then constructor work removed; exact deltas vs LIMIT 16 from
`breakdown.py`):

| term | x1 count (TRAIN) | x1 ms | distinct count (DEV) | x1-eq ms |
|---|---:|---:|---:|---:|
| **added:** second iota store, wide thin runs | +6,963 | +0.007 [0, +0.05] | +40,238 | +0.08 [0, +0.57] |
| added: chunk slack 1.6% (about 3 more chunk switches a block), the decision compare | ~0 | ~0 | ~0 | ~0 |
| **removed:** arena strips | -6,963 | -0.16 | -40,238 | -1.80 |
| removed: elimination steps | -33,193 | -0.53 | -181,615 | -5.64 |
| removed: seal bands | -10,317 | -0.27 | -56,355 | -2.85 |
| removed: long-band surcharge | -1,740 | -0.06 | -9,597 | -0.69 |
| removed: wiring per band | -10,317 | -0.12 | -56,355 | -1.31 |
| removed: tape bytes | -354,377 | -0.01 | -1,779,002 | -0.12 |
| **constructor net** | | **-1.15 (cheaper)** | | **-12.33** |

Initial nodes change by -17,363 (x1) and -102,439 (distinct); they are priced through steps and working set.

**3. Consumer price.**

| term | x1 count | x1 ms | distinct count | x1-eq ms |
|---|---:|---:|---:|---:|
| added visits (retained rows) | +139,003 | +0.60 | +812,142 | +6.84 |
| LONG visits | +470 | +0.01 | -6,466 | -0.23 |
| edited_length, CRC tiling, first touch, RLE1 | unchanged (byte-proportional; edited_length's binary search over the larger m, ~0) | 0 | | 0 |
| **consumer delta** | | **+0.61** | | **+6.61** |

**4. Net** = removed - constructor - consumer delta - traffic:

|  | x1 | distinct |
|---|---|---|
| central | 1.16 - 0.01 - 0.61 - 0.02 = **+0.52 ms x1**: 0.20 ms wall at 0.385; 0.4-0.5% of the 108.8-130.1 gap | 12.41 - 0.08 - 6.61 - 0.22 = **+5.49 x1-eq ms** |
| [lo, hi] (price ends) | [-0.05, +0.82] | [-0.78, +8.83] |
| if I4's residual scales with retained rows | | at +2.27 ns a row: 5.49 - 7.16 = **-1.67**; at +1.0 ns: +2.34 |
| cap refusals | none on TRAIN or DEV with this rule | none on TRAIN or DEV with this rule |

Distinct (residual, continued):
- If the residual instead scales with construction objects (steps, bands), Body A gains.
- The attribution is UNKNOWN (s7, Q1).

**5. Traffic and working set** (`ws_delta.py`):

| | x1 | distinct |
|---|---|---|
| per-block working set, affected blocks | **+48.0 KiB** (max +97.3) on a modelled 1,658 KiB | +82.6 KiB (max +226.8) on 1,840 KiB |
| traffic over the split | +0.0103 B/B (2 B per byte of growth, every block being above the 2 MiB share) | +0.119 B/B |

No structure is removed, so there is no cliff credit. The traffic cap is untouched (it only gets worse).

**6. Exactness and malformed input.**
- **Exactness.** Open's construction computes the first-return map of LF onto the retained set R, which holds
  every row of a thin run plus p. It is exact for any R whose complement is a union of whole maximal runs (with
  p's split). Each such run is an LF-contiguous interval, which is the strip invariant the arena and
  elimination rely on.
  - The strip set is an input to `build_arena_from_strips_rank`.
  - The records-route kernel already takes `limit` as a runtime parameter (`try_run_with(..., LIMIT, ...)`;
    the fast path is gated by `limit == LIMIT`, open.rs:714).
  - The ranks front is hard-wired by `assert!(LIMIT <= 16)` (ranks.rs:303) and
    `const { assert!(LIMIT == 16) }` (ranks.rs:129). Those asserts and the `no_epoch` guards (open.rs:936,
    2469, which multiply by LIMIT) are the change sites, and each must use the runtime L.
  - Replay evidence: the same DSL construction with `limit` as a parameter is exact at 16 on 117/117 blocks.
  - Output bytes are identical by construction.
- **Malformed input.** Every shipped refusal is either independent of LIMIT or monotone in it:
  - LIMIT-independent: literals <= 16% of max_len; `chunks == in_out`, whose capacity of 695 x 992 = 689K ranks
    is >= the dense cap m <= 256,000; `epoch == 14`; strip list full; `from + total > max_len`;
    `n > max_len || p >= n`; codes `D <= 16,383` at bits 18 and `lanes::fits` (`D - 1 <= 8,191` at bits 18).
    D <= bands <= 3,942 (x1) and 5,740 (distinct) on every Body A block at LIMIT 24, so this never binds.
  - Monotone: `too_many_strips` is computed with the LIMIT-16 count, an upper bound on L-24 strips, so it is
    refused exactly where shipped refuses.
  - records is LIMIT-invariant: a strip of width <= 127 contributes -1 + ceil(w/127) = 0.
  - **Post-front cap check.** If `m > cap.m || ns > cap.strips` at L = 24, re-run the front at L = 16 (the
    charged refusal) and apply the shipped admission unchanged. So a block refused by shipped is refused by
    Body A after at most one extra front pass, and it then takes the shipped records route.
  - **Epoch wrap.** A run of width <= 24 < 2^16 crosses at most one epoch boundary, as a width-16 run does. The
    cut logic is width-agnostic once `no_epoch` uses L.
  - **Memory safety.** The second store writes slots [cur+16, cur+32), within the 32-slot slack.
- **Bits.** Under Body A no block changes bits on either split: every L-24 block already has m > 131,072 (minimum
  m16 is 136,479 on x1 and 156,181 on distinct).
- **Fallback charge:** 0 on TRAIN/DEV. The HELD risk is priced in s6.

**7. Closure rows and escape.**
- P4 closed lowering LIMIT at stale prices. R3 C8 closed raising it under P8.
- Body A raises LIMIT inside Open's own construction, per regime, priced with the exact replay at 0.5.38
  prices. That is new evidence, not a re-run.
- It escapes neither the per-strip construction price nor the visit price. It exploits I5: in short-context
  blocks a strip costs 79-83 ns to construct against 36-58 ns of the visits it replaces.
- MODEL s6 "literal contraction / pairs" is untouched; Body A adds visits.

**8. Witness.** From `waves/W1/short-context-blocks/`:
`python3 replay_census.py x1 > out/replay-x1-train.jsonl; python3 replay_census.py distinct > out/replay-distinct-dev.jsonl; python3 rules_limit.py; python3 breakdown.py; python3 ws_delta.py; python3 headroom.py`
(about 1 minute at 3 processes).

**Verdict A: sub-bar** on Wikidata (+0.52, under 5.9) and on distinct (+5.49 x1-eq, under 5.9, with a residual
that may make it negative). Recorded as a composition element whose value scales with I5's w* (s7, Q3).

**Variant A'** puts the sparse blocks (literals < 0.10 max_len) at LIMIT 20.
- **Net:** x1 +1.09 [-3.17, +3.24]; distinct +5.72 [-0.95, +9.26].
- **Bits:** 3 TRAIN blocks cross 131,072 (bits 17 -> 18; D <= 5,429 <= 8,191, so `fits` holds).
- **Downside:** the Wikidata downside is 6x wider for +0.57 central. It is not the frozen forecast.

### Body B: thin structure converted to strips (towers, perforated alternations): STOP

**1. Signature.**
- **Input:** runs. **Intermediate:** a modified strip set.
  - **T1w8:** thin runs of width >= 8 that are the exact LF image of a thin run and are themselves LF-exact
    (`LF(U)` is exactly a maximal run; tower interiors).
  - **PF1:** the c-pieces of `c h c h ... c` stretches with single-row holes and >= 17 c-rows, which is the
    exact interval form of the angle's "alternating context".
- These become strips in Open's own arena. Nothing else changes.
- **Replaces:** visits, by construction.

**2. Constructor first** (exact replay, TRAIN -> x1 ms):

| | T1w8 | PF1 |
|---|---|---|
| strips | +104,288 (+2.40 arena) | +117,180 (+2.69) |
| steps | +200,125 (+3.19) | +750,602 (+11.96) |
| bands | +95,471 (+2.47 seal + 1.14 wire) | +175,210 (+4.54 + 2.09) |
| long bands | +1,377 (+0.05) | +65,627 (+2.42) |
| tape bytes | +0.01 ms | +23.9 MB (+0.81) |
| **constructor** | **+9.26** | **+24.51** |

**3. Consumer.**

| | T1w8 | PF1 |
|---|---|---|
| visits | -1,109,485 (-4.79) | -631,988 (-2.73) |
| LONG | +14,239 (+0.26) | -83,006 (-1.49) |
| working set | -0.07 | +0.12 |

**4. Net:**

| | x1 | distinct (x1-eq) |
|---|---|---|
| T1w8 | **-4.66 [-6.68, -1.22]** | -4.64 [-6.10, -2.12] |
| PF1 | **-20.41 [-27.73, -13.46]** | -44.91 [-55.54, -32.31] |

**5. Traffic and working set.**
- Per block: T1w8 -15.5 KiB (x1) and -1.5 KiB (distinct); PF1 +28.8 KiB and +78.3 KiB.
- T1w8's reduction is below any threshold of the s4 credit rule; it is priced in the ws term.

**6. Exactness and malformed input.** Exact by the same strip invariant: an LF-exact run, and every maximal run,
is an LF-contiguous interval. Refusals are as shipped, plus `ns <= 16,384` on dense blocks (PF1 adds 1.0-2.2K
strips a block). Moot.

**7. Closure rows.** R3 M1 (P8), R1 literal-streaks towers A (rewiring), literal contraction 1.5-1.9.
- The escape attempted was strips in Open's own arena, with no rewiring and no P8.
- It fails on I7: each created strip costs 1.9-6.4 steps and 0.9-1.6 bands against a width (10.6 or 5.4 rows)
  far below w* (24-38).

**8. Witness.** `python3 replay_census.py x1|distinct; python3 price.py; python3 breakdown.py`.

**Verdict B: STOP** for the family "convert thin structure to strips, in Open's arena". This is a new
invariant (I7) and holds in both regimes. Reopen only with a strip construction under about 2 ns plus 0.5 steps
a strip, which no known arena reaches.

### Body C: per-context-interval alternation template: STOP

**1. Signature.**
- **Input:** runs, plus context-interval boundaries. Boundaries must come from runs alone; lcp is an oracle.
- **Intermediate:** for each lcp interval of >= 17 rows with <= 2 distinct L bytes, one "shuffle piece": a
  bitmap template whose LF image is two order-preserving intervals.
- **Replaces:** the visits of its rows.

**2-4. Constructor, consumer, net, as a ceiling first.**
- **Free-construction ceiling:**
  - x1: the union of qualifying thin rows (I2) is 1,286,269 TRAIN rows = 2.56M x1 visits. At 2.6 ns (the
    optimistic visit) that is **+6.66 ms x1**, below the bar even free. The stop rule is met.
  - Distinct: 1,125,615 DEV rows = 4.37M x1-eq visits, so **+11.4 x1-eq** free.
- **Exact realisations:**
  - (a) **As an interval form:** pieces must have interval images, so a shuffle piece splits into its maximal
    runs. That is exactly PF1 / T1-type conversion, with the measured loss of Body B (PF1 -20.4 / -44.9). R7's
    T2 says any exact interval form that keeps the exceptions refines Open's arena and takes >= Open's steps.
  - (b) **As a per-row rank:** each covered row costs a rank on the template, `select on runs` realised at 2.96
    ns, in place of its 2.17 ns visit. That gives 2.56M x (2.17 - 2.96) = **-2.0 ms x1 central**
    [2.56M x (1.93 - 4.45) = -6.5, +6.66 free], before any boundary acquisition. Boundary acquisition from runs
    alone needs per-interval detection; the currency law puts it at >= 1 dependent access per level plus
    wire_band 8.65 per new band.

**5. Traffic and working set.** A bitmap of 1 bit a covered row, 1-3 KiB a block. Moot.

**6. Exactness and malformed input.** (a) is exact (the Body B argument). (b) is exact if the template is the
exact L bitmap of the interval. Malformed: boundaries would come from the oracle unless acquired. Moot.

**7. Closure rows.** R7 pair-quotient T2 for (a); MODEL s6 per-byte traversal (n hops x >= 1.3 ns) for (b);
R1 periodicity-cyclic (0.98 ceiling) for the periodic sub-case (I3).

**8. Witness.** `python3 ctx_intervals.py` (about 2 minutes), with the Body B witnesses.

**Verdict C: STOP.** The angle's premise fails (I2): wide context intervals are high-alphabet, and the
alternation lives in <= 2-row intervals that Open already handles as 1-2 thin rows. Every exact realisation is
priced negative.

## 6. Counterevidence and risks (to the frozen forecast)

- **HELD cap refusals (Body A):**
  - DEV's minimum L-24 headroom is 0.59%, on one block.
  - A HELD distinct block with r/max_len just below 0.14 and m24 over 243,000 costs about 1.3 x1-eq ms, about
    9 blocks of gain.
  - Two such blocks would halve the distinct central.
  - x1 TRAIN headroom is >= 3.4% (min).
- **Unexplained distinct residual (I4).** If it scales with retained rows, Body A turns negative on distinct
  (-1.67). An E1 attribution would decide it (s7, Q1).
- **In-sample rule.** The threshold 0.14 and the choice of 24 were fitted on TRAIN/DEV. The oracle per-block
  ceiling (+2.22 x1, +9.51 distinct) bounds any rule, so overfitting can only lower the result.
- **The price of a removed strip's steps.** The removed steps are those of narrow strips (17-24). If they are
  cheaper than the 8.0 average (for example, mostly equal steps), Body A shrinks. Steps are priced in
  [6.8, 9.2] and the lo end covers part of this.
- **The front variant is new code** (a third width class in the ranks front, a 32-slot chunk guard). Its
  realised cost could exceed 0.5 ns a wide run. The hi end, one mispredict, still leaves x1 at +0.48.
- **Non-additivity (I6).** Body A's L-24 set is "all runs of width 17-24", priced jointly by the exact replay.
  No marginal was summed, so the bookkeeping-margin rule (MODEL s3.2) does not apply.

## 7. Next questions

1. **(E1)** Attribute the distinct residual (I4: 0.48-0.54 ns/B, 2.1-2.4 ns a retained row). Run a Callgrind
   or Cachegrind comparison of one distinct DEV block against one x1 dense block of similar n. Is it
   chase-hop residency (Links ~800 KiB against ~450), wiring stalls, or the front? This decides Body A's
   distinct sign. It also decides whether any short-context body should target per-row bytes (the wiring
   variants row: a ThinQ under ~128 KB) rather than counts.
2. Is the 0.27 n part of the dense cap (meant to route m/n 0.42 text blocks to Segmented) the right test?
   A test such as m/n > 0.35 would keep that routing and let short-context blocks reach w*. The cap-relaxed
   oracle is +10.95 x1-eq on distinct, against +9.51 with the cap, and only +2.31 on Wikidata. This is an
   admission-policy question for a checker. It is not a destination lever.
3. **Composition through w* (I5).** Any W1 body that lowers the visit price raises the optimal LIMIT, because
   w* = construction per strip / visit price. A body that lowers step, seal or wire prices (front-fused
   construction) lowers it. The retained-set width should be re-optimised jointly with such a body, using
   `exchange.py` with its prices.
4. Is there a joint (non-local) retained-set rule cheaper than the oracle's per-block LIMIT, given I6's
   neighbour interactions? An exact pass over the strip sequence could choose maximal "thin zones" of
   consecutive narrow strips. On distinct, "both neighbours thin" converts 82% of the strips at +33.8 ns each.
5. Could a strip of width 17-32 cost fewer than 4.5 steps in the distinct regime? Which step class (bot, top,
   equal) does it add? A cheaper strip-boundary arena would raise Body A's distinct value toward the
   cap-relaxed ceiling.

## 8. Files and witness commands

All from `/home/user/mibz2/research/uc-intermediate/waves/W1/short-context-blocks/` (the scripts insert
`../../../tools` for `blocks.py`). Pool(3) where parallel.

| script | what | output |
|---|---|---|
| `explore1.py` .. `explore5.py`, `perf_count.py` | early exploration: width classes, MTF and lcp heads, windows, periodicity, recurrence, perforation (8-24 blocks) | stdout |
| `census_sc.py x1 train`, `census_sc.py distinct dev` | anatomy census (I1) | `out/anatomy-x1-train.tsv`, `out/anatomy-distinct-dev.tsv` |
| `summarize_anatomy.py` | I1 table | `out/anatomy-summary.txt` |
| `ctx_intervals.py` | I2 context intervals, union ceiling (Body C) | `out/ctx-intervals.txt` |
| `elim_replay.py x1 0 1` | the exact construction replay (library + spot check) | stdout |
| `replay_census.py x1`, `replay_census.py distinct` | exact counts for L16/18/20/24/32, T1w8 and PF1 per block, cap per block from the manifest's `records` | `out/replay-x1-train.jsonl`, `out/replay-distinct-dev.jsonl` |
| `validate_replay.py` | replay against the cost map (s2) | `out/validate-replay.txt` |
| `towers_replay.py x1 0 10 20 30`, `limit_sweep.py distinct 16,20,24,32,48 0 50 100 150` | early spot checks (4 blocks) | stdout |
| `price.py` | all variants priced, central and fav/unf, refusals charged | `out/price-retained-set.txt` |
| `oracle_limit.py` | per-block oracle LIMIT ceilings, with the cap and cap-relaxed | `out/oracle-limit.txt` |
| `rules_limit.py` | pre-front rules on r/max_len; the frozen Body A and A' | `out/rules-limit.txt` |
| `breakdown.py` | Body A/A'/B component split and exact deltas | `out/breakdown.txt` |
| `exchange.py` | I5 exchange rate and w* | `out/exchange.txt` |
| `policy_test.py x1 0 10 .. 110`, `policy_test.py distinct 0 150 .. 1650` | I6 non-additivity | `out/policy-x1.txt`, `out/policy-distinct.txt` |
| `penalty.py`, `residual.py` | I4 penalty decomposition and residual | `out/penalty.txt`, `out/residual.txt` |
| `headroom.py` | I8 cap headroom | `out/headroom.txt` |
| `ws_delta.py` | Body A working set and traffic | `out/ws-delta.txt` |
