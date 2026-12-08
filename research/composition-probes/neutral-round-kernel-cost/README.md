# The cost of a neutral round as a kernel (journal T15)

Claim: `decoder-composition--neutral-round-kernel-cost` (across grothendieckian-synthesis). Question,
contract, decision rule and budget were frozen before any timing: [FREEZE.md](FREEZE.md).

**Verdict: no.** The neutral-round route loses by a wide margin. On the 233 Wikidata blocks it costs
**41.3 times** the cycles of 1.279 r sequential Rauzy steps at 24 cycles a step (stretch policy, one
bipartition a round, the cheapest legitimate selection). Against the shipped 1.812 r it costs 29.2
times. To break even, a round would have to cost **4.4 cycles a live band**. This kernel spends 182.
Even an ideal ten-way split of every round inside one block leaves it 4.1 times slower. The T15
form, R × (cost of a round at d = r), is 291 times. This is STOP for pricing recompression rounds as
an acquisition kernel against the Cells induction. It is not a verdict on recompression as a way to
build grammars.

## What was built

`src/main.rs` performs one round of observable-attached recompression on **bands**, not rows. It
does O(d) work a round, plus an image-order sort (two-pass radix) and a binary search per piece in
the rare block rounds. The steps are:

1. **Image order.** Sort the bands by image start.
2. **Atom overlay.** Merge the top tiling with the bottom tiling. Each atom J_A ∩ I_B gets its
   (A, B) and its two corner flags.
3. **Block round,** used when any band meets its own image. The self-atoms are removed, and each
   band's strip I ∖ J leaves after ⌊w/|s|⌋ or ⌈w/|s|⌉ steps. That gives at most two pieces, each
   carrying a power of the band's word.
4. **Pair round.** The policy is evaluated on random bipartitions P, Q. `stretch` follows 18:12Z §1,
   `c1` is the 17:24Z band-neutral rule and `full` is the fallback. When every try removes nothing,
   the reference's `full` fallback applies.
5. **First return.** A two-pointer walk over each band's source atoms and image atoms splits it into
   pieces. A piece landing in a selected atom (A, B) becomes A·B. No search is needed for it,
   because J_B holds no selected atom, so the count of removed rows before any point of J_B is
   constant. Coordinates are then compressed, and abutting pieces merge when their images are
   consecutive and their itineraries are equal.

Itinerary words are compared by their polynomial hash mod 2⁶¹ − 1 together with base^length. This
is associative, so A·(B·C) and (A·B)·C agree without a hash map.

**Exactness.** `gen_cases.py` drives the committed Python reference
(`docs/journal/2026-12-08-routing-and-spelling/observable_recompression_check.py`, itinerary mode)
with a splitmix64 bipartition stream. `check` replays the same stream in Rust. On **330 cases**,
R, every round's d, the production count and the fallback count are identical. The cases are the
18:12Z table inputs, the c⁹b³⁶a³⁵ compounding column and 40 random columns, each under
`c1`/`stretch`/`full`, with 16 tries a round and with 1. All cases have n ≤ 5,000, so after every
round the band list was also compared with a row-level first return. Both release and debug builds
(with their internal assertions) pass. Hash collisions were never seen. On Wikidata they remain a
stated risk, and they could only merge bands.

## Results (corpora/wikidata.bz2, the 233 blocks of ≥ 65,536 rows; one thread; this cloud container)

The clock was measured in the same run with a dependent-add chain: 3.82–3.86 GHz effective. The
baseline B is 1.279 r × 24 cycles, MONODROMY 1's 7.68 ns step at 3.15 GHz. K is the measured
cycles of the whole recompression of each block. [findings.tsv](findings.tsv) holds the figures and
`summarize.py` regenerates them. The raw per-block, per-round d and ns are in `data/wiki_*.jsonl.gz`.

| | c1, 1 try | stretch, 1 try | stretch, 16 tries |
|---|---|---|---|
| rounds R, median (max) | 1,785 (4,025) | 46 (51) | 39 (42) |
| Σ_t d_t / r | 150.8 | 6.96 | 6.79 |
| max_t d_t / r | 1.00 | 1.00 | 1.00 |
| productions / r (floor r₂ − 1 = 1.220 r; Rauzy 1.279 r) | 1.852 | 2.064 | 2.012 |
| block rounds; fallback rounds (all blocks) | 52; 722 | 29; 251 | 29; 0 |
| cycles per live band per round | 125.7 | 182.3 | 839.8 |
| the same, in rounds with d ≥ r/2 | 193.2 | 193.8 | 854.5 |
| **K / B (decision)** | 617.8 | **41.3** | 185.7 |
| K / (1.812 r × 24), shipped step count | 436.1 | 29.2 | 131.1 |
| T15 form: Σ R × r × (cycles a band at d ≈ r) / B | 12,488 | 291 | 1,104 |
| ideal ten-way split of one block's rounds / B | 61.8 | 4.1 | 18.6 |
| break-even cycles per band-round, B / Σd | 0.2 | 4.4 | 4.5 |

Where the stretch round's 182 cycles a band go (1 try): image order 18, overlay 37, bipartition and
selection 44, removed-prefix 16, first return and merge 67. The two phases any round must pay, the
image order and the atom overlay, already cost 55 cycles a band. That is 12.6 times the break-even
before anything is selected or removed.

## Why it cannot be rescued by a faster kernel

The comparison is one of counts. Rauzy pays about 1.28 dependent steps a run, and recompression on
this data pays Σ_t d_t ≈ 7.0 band-visits a run, because d decays geometrically from d₀ = r over
about 2.3 log₂ n rounds. For the pooled work to break even, one band-visit, which reads two
32-byte band records and writes about two atoms and one piece, must cost 4.4 cycles. That is under
a fifth of one Cells step.

The ten-worker reading changes nothing. Wikidata x4 has 932 blocks for ten workers, so both routes
are per-block sequential and the pooled work decides. Rauzy's long dependent chains (3,861 steps
median inside long merges) are its depth problem, not its work problem. Recompression's short depth
(39–46 rounds) helps only if a block had ten workers to itself, and even then it is 4.1 times
slower.

## By-products for the neighbouring tasks (not part of the decision)

- **T14 (band-neutral recompression on Wikidata), with itinerary bands.** The c ≥ 1 rule is **not
  logarithmic** on real data: a median of 1,785 rounds and Σd/r = 151. The two-storey and tier
  obstructions of 18:12Z §2 are therefore the typical case on Wikidata, not an exotic one.
- **T22 (stretch recompression on Wikidata).** Rounds are 39–46, about 2–2.3 log₂ n, and d never
  exceeds d₀ (max d/r = 1.00 on every block, block rounds included). But productions are 2.01–2.06 r,
  against 1.279 r for Rauzy and the 1.220 r floor. The bipartitions here are random (best of 1 or
  16), not chosen by conditional expectation as T22 specifies, so T22 itself stays open.

## Reproduce

```text
cargo build --release                 # in this directory; corpora/wikidata.bz2 from bench/corpus.sh
python3 gen_cases.py data/cases.txt && python3 gen_cases.py data/cases_t1.txt c1,stretch,full 1
./target/release/neutral-round-kernel-cost check data/cases.txt      # and data/cases_t1.txt
./target/release/neutral-round-kernel-cost wiki ../../../corpora/wikidata.bz2 data/wiki_stretch_t1.jsonl stretch 1
python3 summarize.py
```

Code pin: master 04e37daf33 plus this directory. Corpus SHA-256 82f65ace…29915. The timings come
from a 4-vCPU cloud container (Intel Xeon, 2.3 GHz nominal) and are indicative, not a workstation
receipt. Overturning the verdict would take a kernel about 41 times faster, so it does not depend on them.
