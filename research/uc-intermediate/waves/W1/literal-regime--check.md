# W1 checker, angle "literal-regime": adversarial check of B2 and B1

Wave W1 of `uc-intermediate`, checker role. Body file: `waves/W1/literal-regime.md`. My scripts and outputs are in
`waves/W1/literal-regime--check/`. I rebuilt the link-map model and every count from the captures and
`model/MODEL.md` (frozen), and did not run the inventor's scripts to get them. Their outputs were compared only
after my own counts existed. Units are x1 ms. Evidence classes are kept apart: E0 exact counts, E1 Cachegrind,
and E2 VM timings, which are used only on the reject side.

Order of work, per the task: (a) TRAIN recount, (b) uncharged costs and re-price, (c) closure atlas and prior
STOPs, (d) exactness and malformed input. Only then (e) were x1 HELD (ord >= 117, 116 blocks) and distinct HELD
(ord % 50 == 25, 59 blocks) read.

## Verdicts

| key | inventor | my central net (x1 ms) [lo, hi] | held-out central | verdict |
|---|---|---|---|---|
| B2 chain-free descending literal skip sweep | sub-bar, +2.95 [-11.32, +11.41] | **-8.40** [-22.17, +9.94] (with the inventor's own unit prices and only the rule corrections: -1.59) | x1 HELD **-8.41** (rule-only -1.73); distinct HELD -8.28 (-2.23) | **refuted** |
| B1 walk-parity in-place sweep | stop, -5.34 | **-30.69** [-55.10, +7.10] (rule-only -12.86) | x1 HELD -30.52; distinct HELD -29.23 | **stop** (confirmed) |

**B2 in one paragraph.**
- Every count reproduces exactly, and exactness holds on every link map I built.
- The body is not a positive composition element. Its +2.95 rests on three things:
  - a removed-visit credit that includes wiring work B2 does not remove;
  - a bookkeeping margin applied to only a fifth of the added work;
  - a per-candidate sweep price (0.80 ns + 0.25 ns per passed row) below the issue-rate floor of every scalar
    kernel compiled for it, the inventor's own included.
- With those charged, B2 nets -8.4 ms x1. Even at the inventor's own unit prices it nets -1.6. It turns positive
  only with an unbuilt vectorised kernel at <= 0.78 ns per candidate all-in. The 9.80 bar needs <= 0.020 ns.
- It also duplicates a closed STOP. It is the alphabet-DAG literal-chain contraction (atlas product 2026-12-23,
  audited 24 December) with the identity byte order and a depth of one, which is a post-wiring pull pass whose
  constructor already failed against the same saving.
- At its own prices it nets less than stops-c L249, the closed body it claims to escape.

## (a) Counts reproduced on TRAIN (E0)

My model (`ck_counts.py`):
- Retained rows are `open_retained(16)`. D is the retained rank in row order. psi_R is the next retained row in
  tour order.
- A literal is a row whose word length is 1, with code F[x]. ret_start comes from F.
- The 96 anchors are `(root + i*m/96) % m` and read as sentinels.
- B2 composes x over y = psi_R(x) iff x is a non-anchor literal, D(y) >= ret_start[F x + 1], and y is a non-anchor
  literal not yet composed. Bytes are processed 255..0.
- The touched rows are the descending suffix scan down to the first non-candidate plain literal.
- B1 runs in increasing D over all literal rows.
- Dead rows are taken from an explicit walk of the composed map.

| quantity (TRAIN, 117 blocks, m 13,042,101) | inventor | checker |
|---|---:|---:|
| literal visits | 10,692,603 (81.99%) | 10,692,603 (81.9853%) |
| B2 candidates (gathers) | 4,873,858 (37.37%) | 4,873,858 (37.3702%) |
| B2 composites J = dead | 3,512,747 (26.93%) | 3,512,747 / 3,512,747 (26.9339%); wasted 0 |
| B2 J/dead | 1.0000 on 117/117 | 1.0000 on 117/117 |
| B2 dead/m per block | 24.30-29.87%, median 26.90 | 24.30-29.87%, median 26.90 |
| B2 touched rows | 6,872,879 (1.410 per candidate) | 6,872,879 (1.4102) |
| B2 literal/non-literal transitions, bytes with sources | 453 and 83.1 a block | 453.0 and 83.1 |
| B2 pair codes = runs, max a block | 76,595 = runs on 117/117, max 1,079 | 76,595 = 76,595, 117/117, max 1,079 |
| B2 dead rows of width 1 / width >= 2 | 1,681,387 / 1,831,360 | 1,681,387 / 1,831,360 |
| B1 gathers, J, dead, J/dead | 10,683,444; 6,312,110; 4,330,468 (33.20%); 1.4576 | identical |
| B1 pairs, max | 137,619, 1,897 | 137,619, 1,897 |
| DEV distinct (60 blocks): B2 dead, candidates, max codes | 24.14%, 35.04%, 1,109 | 24.1364%, 35.0356%, 1,109 |
| literal streaks, mean; the 32-63 class; >= 32 share; its width-1 share; ending in a long word | 1,172,314, 9.12; 53.73%; 53.89%; 67.30%; 65.6% | identical (`ck_streaks.py`) |

The pricing script fed with my counts reproduces the inventor's own line items: B2 +2.94 [-11.34, +11.40], B1
-5.32 [-28.60, +8.92]. The arithmetic of the file is therefore faithful. The disagreements below are about which
costs are charged and at what price.

## (b) Uncharged costs and re-price

### b1. The removed-visit credit includes wiring that B2 keeps (-1.53 ms)

MODEL s2 freezes 2.17 ns per removed visit. Its source, `inputs/pic-vocab_prices.md` lines 97-98, itemises it as
chase 1.10 + visit work 0.557 + **wire_row 0.214** + record ~0.22. The optimistic 2.6 is the same sum with the stale
chase price of 1.605.

B2 runs after wiring and `edited_length` and leaves every one of the m links wired. The rows it removes are still
written by `wire_fwd_edges_aa`, so the visits it removes save the chase hop, the tape code and the emit iteration,
but not wire_row. The credit is therefore **1.956** (central) and 2.386 (hi). The lo end of 1.52 contains no wire_row
term and is unchanged.

Removed value: 7,155,687 x 1.956 = 14.00 ms, not 15.53.

### b2. The 1.3x bookkeeping margin applies to all the added work (-3.6 ms)

MODEL s3 rule 2 sets the margin for "checked bookkeeping of copy/skip bodies", and the check bar is read "with the
1.3x margin". B2 is a skip body whose entire added work is bookkeeping: the sweep, pair codes, transitions, the
covered count and the dictionary effect on emit.

The inventor applied 1.3x to pair codes, transitions and the covered count only. The candidate
compose (7.94), the passed rows (1.02) and the consumer delta (0.6) went unmargined; the margined items total 3.02 of
the 12.58 ms added. I apply 1.3x to the base of
every added item at central and hi.

### b3. The per-candidate sweep price is below the throughput floor of every compiled kernel (E1, decisive)

The inventor prices the candidate compose at [0.50, 0.80, 1.40] ns plus [0.10, 0.25, 0.37] ns per passed row. The
lo end assumes an AVX2 gather kernel that does not exist. The only kernel the inventor built retires **37.4 Ir per
candidate** (their `cg_b030.out`: 2,533,576 Ir / 67,715 candidates).

I wrote two more scalar kernels in `e1k/`. Both use raw pointers, have no statistics in the hot loop, and use a
select with an unconditional store. Cachegrind instruction counts on blocks 0, 30 and 90:

| kernel | Ir per candidate, all-in (passed rows and byte setup included) |
|---|---|
| `sweep_lean` (branch-free select, fixed pair buffer) | 34.3 / 34.1 / 34.5 |
| `sweep_tight` | 40.6 / 40.4 / 40.7 |
| the inventor's `sweep` | 37.4 (block 30) |

The disassembly of `sweep_lean`'s hot path has **28 fused uops per candidate** after macro-fusion, plus 8 per
passed row: about 31 uops per candidate all-in. The i9 (Skylake-derived) issues and retires at most 4 fused uops
per cycle. That gives >= 7.8 cycles, i.e. **>= 1.6 ns per candidate at 4.9 GHz**, even at the peak rate.

I price the sweep at **1.43 ns per candidate all-in** at central. That is below even this floor, so the choice
is generous to the body.
- A hand-scheduled ~18-uop scalar loop would still be about 0.92 ns at peak issue.
- The break-even allowance under the rule corrections is 0.779 ns all-in.
- So **no scalar B2 nets above zero**.
- The inventor's whole range [0.54, 0.90, 1.55] per candidate (compose plus 0.41 passed rows) lies at or below the
  floor of the kernel they built.

Their next-question 1 (<= 4 instructions and <= 0.25 random LL misses per candidate) concedes that only
vectorisation can reach the range. That is also the reopen condition of the prior STOP (c, below).

**The VM reading is reversed (E2, reject-only).**
- The inventor called the VM "throughput-starved" on the strength of the loaded runs (`vm_out2/3`, where even the
  chase was 2-3x slower).
- Their own unloaded run does not support that. `scan_only` retires 22.05 Ir per candidate in 1.98-2.16 ns at
  2.8 GHz, i.e. IPC ~3.9.
- My `sweep_lean` (`e2_vm.txt`) runs at 3.05-3.18 ns per candidate. That is about 8.8 cycles, IPC ~3.8, for
  34.3 Ir.
- Transferred in cycles, that is ~1.8 ns per candidate on the i9. This is above the whole value per candidate of
  0.7207 x 1.956 = 1.41 ns before any fixed term.
- I use it only to set the hi price (2.0 ns), not the central.

### b4. Dictionary growth past the reserved inline16 capacity (+0.1)

`begin_inline_reset` reserves 2,048 entries (map s2.4d). The mean dictionary is about 1.8k codes, plus 655 B2
codes a block (max 1,125 on distinct HELD), so most Program dictionaries grow once per vector. That costs a 32 KiB
copy and new pages, giving [0, 0.1, 0.3]. Reserving 4,096 entries would make this negligible.

### b5. Checked and found adequately charged

| item | finding |
|---|---|
| covered count | E1: the composed chase with an AVX2 range count retires +0.74 to +0.87 Ir per remaining hop over the plain chase, against 0.52 ms charged; adequate, given the chase is memory-bound |
| `edited_length` / RLE1 | edited rows carry codes >= 256 and are never composed or absorbed |
| CRC tiling, first touch | the byte stream is unchanged |
| code space | max 1,079 (TRAIN), 1,021 (x1 HELD) and 1,125 (distinct HELD) added codes, against the 16,383 stop |
| traffic | the page tape's allocation and zero-on-growth are sized by m, not by codes, so the "-61 KiB tape" is touched bytes only; the inventor took no credit for it, so the net is unaffected |

### b6. A consideration in B2's favour (sensitivity, not adopted)

E1 on blocks 0, 30 and 90 shows that the removed hops carry more than their share of the chase's misses:

| | removed hops | D1 misses removed | L2 misses removed |
|---|---:|---:|---:|
| share of the chase | 27.2-28.2% | 29.7-31.8% | 34.7-38.8% |

With latency weights of 5, 14 and 45 cycles (L1, L2, beyond), the composites remove 31.4-35.0% of the chase's
modelled memory time, or 1.15-1.24 average hops per removed hop. This agrees with L249's 1.39 ns per removed hop.

At 1.30 ns per removed hop, B2 gains +1.4 ms. The rule-only reading becomes about -0.2 and mine about -7.0, so the
verdict does not change. The VM shows the opposite, 0.60-0.73 hops per removed hop (`e2_vm.txt`), on its >= 1 MiB
L2 where the chase is barely memory-bound; it is not used.

### b7. Re-priced nets (TRAIN counts x 2.03706 to x1; `ck_price.py`)

| B2 reading | added [lo, c, hi] | removed [lo, c, hi] | net central [lo, hi] |
|---|---|---|---|
| inventor's items, reproduced | [7.20, 12.59, 22.21] | [10.88, 15.53, 18.60] | +2.94 [-11.34, +11.40] |
| rule corrections only (b1, b2, b4), inventor unit prices | [7.13, 15.59, 27.27] | [10.88, 14.00, 17.07] | **-1.59** [-16.39, +9.94] |
| plus the E1 sweep price (b3): 1.43 central, 2.0 hi | [7.13, 22.39, 33.05] | [10.88, 14.00, 17.07] | **-8.40** [-22.17, +9.94] |

Allowances under the rule corrections:
- the all-in sweep price for net >= 0 is **0.779 ns per candidate**;
- the price for the 9.80 bar is **0.020 ns**.

The hi corner reaches 9.94 only with all three favourable assumptions at once: the unbuilt AVX2 kernel, the
optimistic 2.386 credit and no margin.

B1 re-priced: rule-only -12.86, with the E1 price -30.69. B1 gathers on 81.9% of m, and its allowance for net >= 0
is 0.345 ns per gather.

## (c) Closure atlas and prior STOPs: B2 is inside a closed family

**Alphabet-DAG literal-chain contraction.** STOP; atlas product
`frontier/atlas/products/2026-12-23-alphabet-dag-and-colex-monotonicity.md`, audit
`research/permutation-product-probes/alphabet-dag-literal-contraction/AUDIT.md`. The inventor did not cite it.
- **The mechanism.**
  - `dagOrderElim` deletes a non-mark forward-literal v whenever rho(a(v)) < rho(b(v)), where a(v) is L at v, the
    last byte its predecessor emits, and b(v) is v's first byte.
  - It runs a single descending-rho pull pass. The strict rule takes literal predecessors (joins L) and
    nonliteral ones (joins N), both under the alphabet rise; the packed rule adds any ready suffix after a
    nonliteral (X).
  - It has a depth cap d(v) < K.
- **B2 is that rule** with:
  - rho = identity: a(y) = F[x], b(y) = F[y], so the test F[y] > F[x] is B2's candidate test;
  - depth < 1: y must still be plain, so one absorbed literal per code;
  - the strict rule's literal-predecessor joins (L) only.
- **Yield.** The prior census already measured K=1 at 32.02% with a learned order and both L and N joins, against
  B2's 26.93% with the identity and L joins only.
- **The chain-free law is not new.** It is the potential argument of the audit. A descending pull pass finalises
  the absorbed row's decision first, and "no two predecessors can take v". J/dead = 1 follows from the
  construction: absorption requires a plain link, and a composed row's link is not plain.
- **Binding cost of the STOP:** post-wiring constructors exceed or nearly exhaust the saving ceiling.

  | form | cost (i9-anchored) | against the ceiling |
  |---|---|---|
  | W4 (conditional gather) | | 1.30x |
  | W5 (unconditional gather) | | 1.91x |
  | M2 (zero `edges[v]` reads, zero bitset) | | 1.87-2.06x |
  | fresh revaluation, W4/W0 | 1.486 ns per row | allowance <= 1.167 |

- **Reopen condition (2)** is an AVX2 gather "well under 0.35 ns/m" for a 45% cut.
- **Why B2 does not escape.**
  - At its own prices B2's constructor is 0.451 ns/m for a 27% cut, against a pro-rata allowance of about
    0.21 ns/m. At the E1 price it is about 0.62 ns/m (0.81 with the margin).
  - B2's only operational novelty, the suffix scan that replaces a rho table lookup, removes a table read. It does
    not remove the gather and compose per candidate that bind.

**stops-c L249.** A pull-form bipartite literal pair, 19.79% cut, STOP CONSTR + SHARE.
- Its paid net is about 3.6-4.6 ms x1 (1.5/1.9 ms wall).
- B2's +2.95 at the inventor's own prices is lower. The 36% larger cut is bought with a separate pass that costs
  more per removed visit: 1.67 ns against L249's measured fused increment of 0.242 / 0.1979 = 1.22 ns.

**R1 literal-streaks.** STOP (cost bound).
- R1's structural constraint already placed per-row composition of width-1 rows "in the alphabet-DAG / bipartite
  post-wire STOP (realisation 1.87-2.32x its ceiling)".
- B2's constructor per removed row at its own prices is 1.67 ns (1.76 with the consumer delta). R1's best was
  1.73 ns against <= 1.21 allowed and was stopped.
- The escape "W0 = 1 is included, since the per-row sweep has no run events" re-enters exactly that class.

**MODEL s6 atlas row.** "literal contraction / pairs / streaks: 1.5-1.9 ms net, reopen: -". It has no reopen
clause, and B2 lands inside it.

**Escape argument: fails.**
- No new operation escapes the binding cost, which is one gather and compose per candidate post-wiring, against
  about 1.9 ns of value per removed row.
- The inventor's text itself concedes that SHARE is not escaped.

## (d) Exactness and malformed input

**The argument holds (my derivation).**
- A composite is written only when x's link is a plain literal (code a < 256) and y = target(x) carries a plain
  literal link (code b < 256, not a sentinel).
- The composite word is [a, b], read from the links themselves, not from F. Its target is target(y).
- Every E' step therefore covers exactly the rows of the E walk, and anchors are never absorbed.
- Hence covered = hops + composite hops equals Open's taken, segment by segment, with the same follower map. The
  spelled bytes are equal on any link map: non-injective, cyclic or with corrupted codes.
- `taken > m` and `covered > m` refuse on the same maps, because both counts are monotone and their finite totals
  are equal. No new refusal is introduced.
- The page cap is never reached before `taken > m`, in either form.

**Replays** (`ck_exact.py`, my own chase with Open's acceptance and quanta-free segment walks; `ck_exact_summary.txt`):

| replay | blocks | composed output == T | J | max codes | probes per block | probe outcomes |
|---|---|---|---:|---:|---|---|
| B2 desc, TRAIN | 117 | 117/117 | 3,512,747 | 1,079 | 13, of 7 kinds: swap, merge, two-cycle, literal-code rewrite, self-loop, in-bucket redirect | 1,521 runs, accept/refuse identical (with the same reason class); all 352 doubly-accepted runs byte-equal |
| B1 parity, TRAIN | 117 | 117/117 | 6,312,110 | 1,897 | the same | identical |
| B2, x1 HELD (6) and distinct HELD (4) samples | 10 | all exact | | | | probes agree |

**Small cyclic strings** (`ck_small.py`).
- Cases: exhaustive binary strings of length <= 10 and ternary of length <= 7, plus 1,500 random skewed strings of
  length <= 80, at LIMIT 1/2/3/16 with 1-4 anchors, for both bodies.
- **192,676 cases** all accept and spell s, with 445,246 composites.
- **364,818 malformed probes** all agree. Zero failures.

**One behaviour to record.** On a non-monotone malformed map the suffix scan may stop early, at a literal whose y
falls below the bucket. That only lowers the yield (seen in the self-loop probe) and stays exact.

**Memory safety.**
- Gathered and written targets are existing target halves (< m), so the chase's index invariant is preserved.
- The chase's SAFETY comment (`src/open/out_tail_tour.rs:987-992`) says that after wiring only code halves change
  ("never `e & mask`"). B2 changes target halves, so that comment and its proof obligation must be amended. The
  unsafe gathers need B5.
- Malformed plan: **acceptable**.

## (e) Held-out (read only after a-d)

| split | B2 dead/m | J/dead | candidates/m | touched per candidate | max codes | B2 net: inventor items / rule-only / checker | B1 dead/m, J/dead, checker net |
|---|---:|---|---:|---:|---:|---|---|
| x1 HELD (116) | 26.54% | 1.0000 on 116/116 | 36.90% | 1.425 | 1,021 | +2.75 / -1.73 / **-8.41** | 32.82%, 1.452, -30.52 |
| distinct HELD (59), x1-scaled rates | 24.28% | 1.0000 on 59/59 | 35.18% | 1.526 | 1,125 | +2.08 / -2.23 / **-8.28** | 30.31%, 1.448, -29.23 |

The structure transfers: the yield falls by 0.4 points on x1 HELD and the law holds everywhere. The verdict is
unchanged.

## Invariant spot-checks (the inventor's claims)

| claim | status |
|---|---|
| chain-free K=2 law, 26.93% / 37.37%, J/dead = 1 | **reproduced exactly**, also DEV and both HELD. True by construction; already stated in the alphabet-DAG audit, so not a new invariant |
| walk-parity waste (33.20%, J/dead 1.4576, 81.92% gathers) | **reproduced exactly** |
| pair codes are contiguous runs (pairs == runs) | **reproduced**, 117/117, 116/116, 59/59 |
| gather locality vs chase (E1) | **consistent**: my lean kernel 0.465/0.573/0.543 D1 and 0.107/0.277/0.304 LL misses per candidate, against theirs 0.472/0.576/0.544 and 0.133/0.288/0.313; chase 0.855/0.902/0.895 and 0.214/0.501/0.565 per hop, against 0.843/0.881/0.881 and 0.197/0.467/0.539 |
| "the loop is bounded by instruction throughput" | **true**, and it is the refutation (b3); "0.41-0.53 ns memory part" is beside the point |
| output equivalence on any link map | **confirmed** (d) |
| literal-streak census | **reproduced exactly** |
| B2 scan footprint 1.410 rows per candidate, 453 transitions, 83.1 bytes | **reproduced exactly** |
| "VM instrument throughput-starved" | **not supported**: unloaded IPC 3.8-3.9 on both scan and sweep (b3) |

## Files and witness commands

All files are under `waves/W1/literal-regime--check/`. Each command runs in under 5 minutes on 2-3 cores.

| file | content | command |
|---|---|---|
| `ck_counts.py`, `ck_agg.py`, `ck_{train,dev,held,dheld}.jsonl` | E0 counts, B2 and B1 | `cat train_ids.txt \| tr ' ' '\n' \| xargs -P 3 -n 10 python3 ck_counts.py x1 > ck_train.jsonl; python3 ck_agg.py ck_train.jsonl` (`distinct` with `dev_ids.txt`/`dheld_ids.txt`; `held_ids.txt`). Parallel output can interleave: parse with `raw_decode` as in the summary step |
| `ck_price.py`, `ck_summary.txt` | three readings, allowances | `python3 ck_price.py ck_train.jsonl TRAIN` |
| `ck_exact.py`, `ck_exact_agg.py`, `ck_exact_*.jsonl`, `ck_exact_summary.txt` | replay + 13 probes a block | `cat train_ids.txt \| tr ' ' '\n' \| xargs -P 2 -n 15 python3 ck_exact.py x1 desc > ck_exact_desc_train.jsonl` (`parity` likewise) |
| `ck_small.py`, `ck_small.txt` | small cyclic strings | `python3 ck_small.py` |
| `ck_streaks.py`, `ck_streaks_train.jsonl` | streak census | `cat train_ids.txt \| tr ' ' '\n' \| xargs -P 2 -n 30 python3 ck_streaks.py` |
| `dump_links.py`, `e1k/` (`src/main.rs`), `e1_summary.py`, `e1_summary.txt`, `e2_vm.txt` | E1 kernels and counts; E2 timing (reject-only) | `python3 dump_links.py 0 30 90; cd e1k; CARGO_TARGET_DIR=$PWD/target RUSTFLAGS="-C target-cpu=x86-64-v3" cargo build --release; for b in 0000 0030 0090; do valgrind --tool=cachegrind --cache-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64 --cachegrind-out-file=cg_$b.out ./target/release/e1k $b all; for k in lean tight chase; do valgrind ... --cachegrind-out-file=cg_${b}_$k.out ./target/release/e1k $b $k; done; ./target/release/e1k $b time; done; cd ..; python3 e1_summary.py` (the dumps, target and `cg_*.out` were deleted after use) |
