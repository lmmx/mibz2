# elim-order-expensive-steps: exact elimination schedules for Open's induction

*Investigation `permutation-constructor-golf--elim-order-expensive-steps` (claude-code,
24 December 2026). Research only: no `src/` change. Pin `origin/master` 1ac3b8100e.
VM: 4-vCPU Intel Xeon @ 2.10 GHz, no hardware counters; Valgrind 3.22 for modelled branch
mispredicts. Append-only: each attempt is a section below; later sections never edit earlier ones.*

**Question.** Which exact equivalent elimination schedules of Open's auxiliary interval exchange
(coordinate conjugations, block orders, end choice, multiple fronts, pre-contraction) reduce the
expensive steps (bot-win/equal, intermediate word puts) under current V6b/BM8 prices, with exact
first-return words and row order, all selection and construction charged, on held-out blocks?

## What is here

| Path | What it is |
|---|---|
| `dump.patch` | Throwaway patch of the pin (scratch worktree, never pushed): with `EOX_DUMP=FILE`, each Open block's Narrow arena is appended just before elimination (default features, so the shipped retained-ranks constructor) |
| `dumper/` | Decodes a file with one warm `OpenCells` worker (its `mibz2` path points at the patched worktree) |
| `eox.py` | Python loader, reference right-end simulator, block decomposition (`blocks_of`, `assemble`) |
| `screen/` | Rust screen. `extract.py` copies the shipped `eliminate_narrow` (V6b) and `eliminate_narrow_bm8_avx2` (BM8) loops verbatim from the pin into `src/kernel_copy.rs`; `sched.rs` holds counts, block decomposition, orders, relabelings and every mode; `fronts.rs` the two-front loop; `prepass.rs` the (1,1) pre-contraction |
| `within_fit.py`, `summ.py`, `psumm.py` | Price fits and summaries of the screen's TSVs |
| `frozen.py` | Attempt 7's frozen rule applied to the frozen run's TSVs (`results/frozen-verdict.txt`) |
| `results/` | Raw per-block TSVs of every screen and Callgrind totals |

Reproduce: build the corpus (`bench/wikidata.py build`, needs lbzip2); apply `dump.patch` to a
worktree of the pin, replace `WORKTREE` in `dumper/Cargo.toml` with its path, `EOX_DUMP=elim.dump dumper/target/release/eox-dumper corpora/wikidata.bz2`;
then `screen/target/release/eox-screen {prices DUMP R | orders DUMP R ARMS | fronts DUMP R | prepass DUMP R | one DUMP ARM}`.

## Exactness criterion (every arm, every block)

The deliverable of elimination is the final retained-prefix lists: the bottom list's order with
each piece's width and word bytes, and the top list as positions in it. Every arm's result is
compared with the copied BM8 kernel's on the shipped arena, for both copied kernels where they
apply; an arm that is not identical on a block fails the screen. Tape overflow (the production
fallback) is recorded, not hidden.

## Attempt 1: refresh the prices (V6b and BM8, shipped arena)

`results/prices-shipped.tsv`, 21 rounds, per-block median. Counts reproduce production exactly
(2,668,970 steps; 632,144 bot-wins, 1,049,954 top-wins, 986,872 equal, 0 self; 1,647,746 puts).

Cross-block fit (the stage's historical method), ns per step class, R² in brackets:

| kernel | total | `steps` | `bot, top, eq` | `steps, puts, put_bytes` |
|---|---:|---|---|---|
| V6b | 47.4 ms | 17.95 (0.968) | 33.1, 3.1, 24.5 (0.985) | 12.9, 5.7, 0.20 (0.989) |
| BM8 | 43.6 ms | 16.51 (0.978) | 28.3, 5.0, 21.6 (0.990) | 13.2, 3.4, 0.15 (0.990) |

The historical pattern (bot/equal ~30 ns, top ~6 ns) survives on both current kernels **as a
cross-block fit**. Two facts already contradict it as a causal price: in this (retained-ranks)
arena no top-win continues a spiral (0 of 1,049,954) and 71% of top-wins carry a put, so the
stage page's explanation ("top_wins skips empty-word concatenations far more often") does not
hold here.

## Attempt 2: exact block conjugations

Both lists share 726,545 common cut points inside E (3,118 a block): positions that are a
boundary of both a top and a bottom piece. Cut there, E is ~3,100 blocks per Open block, each a
union of top-piece domains and of bottom-piece images. Any permutation of the blocks, and a
reflection of every block and of the retained prefix together, conjugates the interval exchange
by a piecewise isometry that fixes (or, reflected, reverses) the prefix; the first-return map
and words are therefore unchanged and right-end elimination of the rearranged lists is an exact
alternative schedule. (Reflecting E's blocks without the prefix is *not* an isometry for the
pieces that cross into the prefix; that arm failed exactness on 20 of 20 blocks, as it must.)
The reversed-and-reflected order is left-end elimination and reproduces the 24 November census's
`left` count to the step (2,884,433).

All orders below are exact on 233/233 blocks with both kernels unless noted. Kernel time only,
ratios to the shipped order in the same run (VM noise between runs is a few per cent):

| arm | steps | bot | top | puts | V6b | BM8 | note |
|---|---:|---:|---:|---:|---:|---:|---|
| shipped | 2,668,970 | 632,144 | 1,049,954 | 1,647,746 | 1.000 | 1.000 | |
| reflect (prefix too) | -0.3% | | | -0.2% | 1.010 | 1.009 | |
| reversed | +8.1% | | | +17.6% | 1.106 | 1.089 | |
| random blocks (2 seeds) | +3.6% | | | +8.9% | 1.14 | 1.13 | |
| BFS distance from prefix, farthest first (`dfdesc`) | -2.8% | 850,481 | 756,292 | -3.5% | 0.99–1.02 | 0.98–1.00 | |
| nearest first (`dfasc`) | +21.1% | | | +36.9% | 1.242 | 1.217 | 6 blocks overflow the tape |
| min degree (`mindeg`) | -0.3% | | | +0.6% | 1.05 | 1.00 | |
| **(1,1) shape groups first (`sig`)** | **-3.3%** | 623,959 | 971,165 | **-5.5%** | **0.967–0.971** | **0.953–0.954** | two runs |
| full shape signature (`sigf`) | -2.8% | | | -2.2% | 1.006 | 0.964 | |

Within-block price fit (block fixed effects: each arm minus the shipped order of the same block,
1,631 pairs, `results/orders-1.tsv`): bot 12–18, top 4–8, put 8–10 ns, but R² only 0.48–0.55.
Swapping 220k bot-wins for 294k top-wins (`dfdesc`) leaves time unchanged, where the
cross-block prices predict +4.7 ms. **The bot/equal vs top prices are not causal.**

## Attempt 3: exact node relabelings (locality)

Node ids are not part of the deliverable. In the shipped arena the top list's E part is ids
1..domain_end in column order (the top walk is sequential in memory) and the bottom list follows
image order. Relabelings by bottom order, top order, the first-touch order of the actual
elimination (an oracle), and end coordinates: all exact, BM8 0.966–1.023, V6b 0.979–1.014.
The arena (~120 KiB) is L2-resident; locality is not what makes a step expensive.

## Attempt 4: two confluent fronts

E cut at the common cut nearest the middle by piece count; each segment on its own sentinel;
one loop advances both fronts by right-end steps of their own segment, with widths of the tails
written through and a handoff when one front's step changes the other's tail (a node can be one
front's bottom tail and the other's top tail). **Exact on 233/233** (confluence holds in
practice, including the band partition). Steps +2.8%. Interleaved: **1.21×** BM8. The same step
code run segment after segment (control): **0.977×**. So the step is not bound by its
dependent link chain, and interleaving two kind sequences costs ~24%.

## Attempt 5: what makes a step expensive (Callgrind branch simulation)

Modelled conditional mispredicts over the 233 blocks (`results/callgrind-totals.txt`):

| arm | Ir | mispredicts | per step | kernel time (BM8, VM) |
|---|---:|---:|---:|---:|
| shipped | 231.5 M | 2,020,154 | 0.757 | 1.000 |
| two fronts | 296.1 M | 2,438,715 | 0.889 | 1.21 |
| sequential two-segment | 220.8 M | 1,971,429 | 0.739 | 0.977 |
| `dfdesc` | 226.1 M | 1,910,690 | 0.737 | 0.98–1.00 |
| reversed | 256.8 M | 2,145,895 | 0.744 | 1.09 |
| random | 242.9 M | 2,253,013 | 0.815 | 1.13 |
| **`sig`** | **223.7 M** | **1,717,846** | **0.665** | **0.954** |
| (1,1) groups last (`sig3`) | 251.2 M | 1,882,157 | 0.656 | 1.044 |

On the shipped arm, the step-kind branches (`aw < bw`, `aw > bw`) take 1.07 M of the 2.02 M
mispredicts (53%) and the empty-word tests (`wx == 0`, `wy == 0`) 0.71 M (35%). A step is
expensive when its kind or the emptiness of a word is mispredicted. The kind of a step is
which list supplies the next boundary leftwards (top only: bot-wins; bottom only: top-wins; both:
equal), so the kind sequence is the interleaving pattern of the two lists' boundaries, which an
order can make more or less regular.

67% of the blocks are **(1,1)**: one top piece over one bottom piece of the same rows (38%
strip/strip, 29% gap/gap). Each is one equal step that splits nothing (a pure path contraction),
so contracting them keeps every other (1,1) block (1,1). Grouping them at the right end makes a
long, regular run of equal steps with constant word emptiness inside each group: −15% modelled
mispredicts, −3.3% steps (no fill from splitting them later), −5.5% puts.

## Attempt 6: (1,1) pre-contraction (the order without reordering)

Detect the (1,1) blocks by a merge walk of both lists from m, then contract them right to left
as interior equal steps (a forwarding table resolves a block whose top piece was replaced), then
run the copied BM8 loop on the rest. Exact on 233/233 (`results/prepass.tsv`, 9 rounds):

| part | time | ratio to shipped BM8 |
|---|---:|---:|
| shipped BM8 | 35.27 ms | 1.000 |
| detection (merge walk) | 17.08 ms | 0.484 |
| 483,028 contractions | 8.13 ms (16.8 ns each) | 0.230 |
| BM8 loop on the rest (2,098,968 steps) | 29.64 ms | 0.840 |
| **total** | **55.19 ms** | **1.565** |

A contraction outside the loop (16.8 ns) costs more than the equal step it removes from the loop
(5.63 ms / 570,002 fewer steps = 9.9 ns): those steps were already cheap in the loop.

## Attempt 7: frozen held-out test (rule written before the run)

**Held-out blocks.** No other standard corpus has Open-admitted blocks (cost map: text, runs,
pattern, records, random: 0). A fresh real corpus never seen in design: every tracked `*.json`,
`*.tsv`, `*.jsonl` of the pin outside `corpora/`, then `git log --stat -n 20000`, concatenated
(86,410,441 bytes), `bzip2 -9`; 95 blocks, of which **27 are Open-admitted**
(`EOX_DUMP` as above). Selection of `sig` used all 233 Wikidata blocks, so Wikidata is not
held-out for it; the 27 are.

**Question.** Does any exact schedule beat the shipped elimination once its selection and
construction are charged?

**Arms and charging.** Shipped BM8; `sig` and `dfdesc` (kernel on the reordered arena plus the
measured cost of finding the common cuts, `prepass::detect` on the shipped arena: the cheapest
in-arena way any block order needs; relinking into the new order is *not* charged, so this
total is a lower bound); the (1,1) pre-contraction (all three parts measured); two fronts
(kernel only, cut selection uncharged: also a lower bound).

**Rule.** ADVANCE an arm to an exploratory i9 kernel probe only if its charged total is at most
**0.97×** shipped BM8 on **both** the 233 Wikidata blocks and the 27 held-out blocks. Otherwise
STOP for this family. Kernel-only ratios are reported to bound the lever. **Budget:** one run per
corpus, 9 rounds each (the orders mode times both copied kernels; detection is taken from the
pre-pass mode's per-block medians in the same session).

**Amendment before any held-out timing was read.** The first held-out run aborted: 19 of the
27 blocks are *spiral* blocks (widest piece above `CERTIFIED_WIDTH`), which production
eliminates with the general loop and its Euclidean `power` contraction, not with V6b/BM8; the
BM8-based arms are not defined there. (All 233 Wikidata blocks are non-spiral.) The held-out set
is therefore the non-spiral Open blocks of three fresh real corpora: the one above (8), `git log
-p -n 3000 --no-merges -- '*.json' '*.tsv' '*.toml'` of the pin (1 of 67 blocks), and up to
150 MB of `*.json`/`*.csv`/`*.tsv`/`*.xml`/`*.log` files over 2 KiB found under `/usr`,
`/opt` and the cargo registry of the VM (6 of 50 blocks): **15 held-out blocks**, 42 spiral
blocks excluded. Rule, arms and budget unchanged.

**Result** (`results/frozen-*.tsv`, `results/frozen-verdict.txt`; every arm exact on every
block of both sets, both kernels):

| arm | Wikidata 233: kernel / charged | held-out 15: kernel / charged |
|---|---:|---:|
| `sig` | 0.960 / 1.455 | 0.955 / 1.493 |
| `dfdesc` | 0.995 / 1.489 | 0.997 / 1.535 |
| (1,1) pre-contraction | 0.826 (main loop) / 1.576 | 0.912 / 1.577 |
| two fronts | 1.125 / ≥ 1.125 | 1.181 / ≥ 1.181 |

Detection of the common cuts alone is 0.494× (Wikidata) and 0.538× (held-out) of the shipped
kernel. Held-out `sig`: steps −3.2%, puts −6.6%, V6b kernel 0.963, so the kernel-only effect
generalises. **No arm meets 0.97× charged on either set: STOP** for exact schedule changes of
the right-end Narrow elimination (block conjugations, relabelings, two fronts, (1,1)
pre-contraction).

## Why no rescue is justified, and what stays open

- **The ceiling is below the floor even if selection were free.** The best kernel-only effect
  is −4.0 to −4.5% of elimination. Elimination is about 11% of a warm VM `decode_block`
  (instruction-count-ideation round 3), so the whole lever is about 0.5% of a decode: below the
  i9's ~1% noise floor. So no exploratory i9 probe was queued.
- **Selection cannot be made cheap enough.** A block order needs the common cuts, which needs
  a merge of the two lists' boundaries (about 11k per block). The merge's branch is the same
  unpredictable top/bottom interleaving that the elimination mispredicts on. In the arena it
  costs 0.49×. An array merge inside the retained-ranks constructor would need to cost at most
  ~0.04× (about 6 µs a block on the VM) before reordering its emission. Even a branchless merge
  at 2–3 cycles an element exceeds that.
- **The expensive steps were already cheap where they could be avoided.** A (1,1) equal step
  costs ~9.9 ns inside the loop but 16.8 ns as a separate contraction, so moving the avoidable
  steps out of the loop costs more than it saves.
- **Correction to the stage page's explanation.** The bot-win/equal vs top-win prices (28–33
  vs 3–6 ns) are a cross-block artefact: within a block, across exact schedules, the case
  labels price at bot 12–18, top 4–8, put 8–10 ns and explain only half of the variance. What
  makes a step expensive is a mispredicted kind (53% of modelled mispredicts) or word emptiness
  (35%), and both depend on the order's boundary interleaving, not on the case label.
- **Open, outside this scope:** an elimination whose kind sequence is predictable by
  construction, e.g. a constructor that emits the (1,1) path contractions as it builds the
  lists (it must find them for less than the ~6 µs a block they save). Also open: the 42
  held-out spiral blocks, which run the general loop with `power` and were not priced here.
