# What a selector-run boundary costs

Investigation `explore--selector-boundary-price`, 24 December 2026. It follows
[#3723's screen](../../../docs/journal/2026-12-19-hot-loop-chain-huffman.md), whose per-block fit
charged each coalesced selector run 43–59 ns, 22–30% of Huffman time. No `src/` change.

**Result.** Measured directly, a boundary costs about 30 ns on the same class of VM: 14–19% of
Huffman time on Wikidata and 19–27% on text. Switching tables is a small part of it. Most of it is
the loop exit, whose branch cannot resolve until the chain of lookups delivers the symbol count.
A branch-free replacement for the run's tail is 5–8% slower. Overshooting the run and being given
the right bit position for free recovers only 1–6% of Huffman time on Wikidata, at most 0.8% of a
decode. Nothing here has a credible whole-decoder gain, so nothing was ported.

## Method

**Regrouping.** `regroup.rs` re-encodes each captured block with the same symbols under the same
tables, with its full 50-symbol groups sorted by table. Every symbol keeps its code, so symbols,
bits and tables are equal, and only the boundaries go. The shipped kernel then decodes:

- **O**, the original order;
- **S**, sorted, one run a table: 189,117 runs become 1,884;
- **C**, sorted, but cut into the original run lengths: run ends without table switches;
- **K**, sorted, cut at each block's mean run length.

O − S is the whole boundary and O − C the table switch. No fit is involved, so correlation between
a block's symbols and its runs cannot leak into the price.

**Arms.** `A` is the verbatim `Huff::decode_run`. `B` (`bridge.rs`) replaces the two tail loops by
saturating steps: each lookup takes the smaller of its symbols and those left, with its bits chosen
by mask, so the run's end is data and not a branch. The others (`oracle.rs`) are not decoders. They
run whole batches past the run's end and are given the true reader state there:

- **OR** is given it outright; **OD** must wait for the computed bit count, as a real recovery must;
- **OC** is OD with the run's batch count given too, so the exit resolves at once;
- **OL** is OD with the exit tested on the count from before the batch in flight.

**Conditions.** 4-vCPU Xeon VM at 2.1 GHz nominal, no counters, `rustc` 1.99.1, default and JCC-32B
builds. Wikidata x4 (431 blocks, 24,978,868 symbols, 132.1 a run) and text x4 (52 blocks,
18,443,704 symbols, 86.9 a run). Every cell matched A's symbols, `256` positions, result and end
bit position on every block. Passes cover the whole corpus with cells rotated, so no block is
decoded twice running. #3723's fit used nine back-to-back repeats of each block, which can teach
the branch predictor its trip counts; whether that explains the higher figure was not tested.
Rules were frozen in [CONTRACT.md](CONTRACT.md), with two addenda written between tables.

## Measurements

Ratios to A:O over 25 rounds: the median paired ratio (the contract's statistic), then the ratio of
summed per-block minima, which this VM's drift moves less.

| cell | Wikidata default | Wikidata JCC-32B | text default | text JCC-32B |
|---|--:|--:|--:|--:|
| A:S, no boundaries | 0.821 / 0.863 | 0.858 / 0.855 | 0.793 / 0.807 | 0.798 / 0.798 |
| A:C, no table switches | 0.965 / 0.992 | 0.993 / 0.992 | 0.986 / 0.982 | 0.979 / 0.986 |
| OR:O, end state free | 0.961 / 0.969 | 0.946 / 0.949 | 0.964 / 0.957 | 0.926 / 0.928 |
| OD:O, and dependent | 0.963 / 0.978 | 0.950 / 0.950 | 0.958 / 0.970 | 0.938 / 0.935 |
| OL:O, tested a batch early | 0.963 / 0.937 | 0.926 / 0.929 | 0.917 / 0.907 | 0.910 / 0.906 |
| OC:O, batch count given | 0.888 / 0.890 | 0.853 / 0.863 | 0.849 / 0.844 | 0.847 / 0.833 |
| B:O, the bridge | 1.055 / 1.060 | 1.053 / 1.054 | 1.069 / 1.077 | 1.068 / 1.065 |

By block minima a boundary is 27.5 and 29.0 ns on Wikidata and 27.2 and 28.8 ns on text; the table
switch is 1.6–2.5 ns of it. Medians for the whole boundary range from 30 to 56 ns between tables as
the VM's load changed, so the minima carry the price. On the sorted stream the oracles are within 5% of
A either way (`results/*-oracle.txt`), so their gains are not mainly a faster inner loop. All tables
are in `results/`; `default-rerun.txt` is a rebuild from the files committed here.

## Production counts

| per pass | Wikidata x4 | text x4 |
|---|--:|--:|
| groups | 499,822 | 368,902 |
| coalesced runs | 189,117 | 212,277 |
| runs of one group | 106,058 (56%) | 142,691 (67%) |

From #3723's Callgrind counts, 812,841 of Wikidata's 12,013,766 lookups are outside the four-lookup
batch, at most 4.3 a run.

## Reading

- **The switch is cheap here.** The six root tables take 24 KiB. This VM has 48 KiB of L1d and the
  i9 has 32 KiB, so the i9's switch may cost more; that is not measured.
- **Removing the tail loops is not enough.** OD deletes both, along with their exits, and leaves
  20–25 of the 30 ns.
- **The late exit is the cost.** OC differs from OD only in knowing the batch count beforehand, and
  recovers most of what is left. A real decoder has no such count: it comes out of the same chain.
- **Testing a batch early hides part of it.** OL trades surplus lookups for an earlier branch. Its
  frozen bar was 0.02 below OD on Wikidata in both builds by the paired median. It met that in
  JCC-32B (0.926 against 0.950) and not in default (0.963 against 0.963), so it is dropped. By block
  minima it is lower in both, by 0.041 and 0.021, and a later rebuild of the default arm put it well
  below (0.921 against 0.988, `default-rerun.txt`). The rule's miss therefore rests on one noisy
  cell. The verdict stands as frozen, but the effect looks real, and anyone building a paid rewind
  should try it there.
- **The bridge loses on its chain.** Choosing a step's bits needs the first symbols' lengths, two
  more dependent loads on every tail lookup, and that costs more than the exits it removes.

## Whole-decode ceilings

Ratio on this VM times Huffman's i9 share (11.2% at one thread, 13.9% at ten, #3718). Ranges cover
both statistics, both builds and the rerun. These are translations, not i9 measurements.

| what is made free, Wikidata | Huffman | decode |
|---|--:|--:|
| every boundary (A:S) | 14–19% | 1.5–2.6% |
| batch count and end state (OC) | 11–15% | 1.2–2.1% |
| end state, tested early (OL) | 4–8% | 0.4–1.1% |
| end state (OD) | 1–6% | 0.1–0.8% |

The contract would have closed run-boundary work as a whole if A:S's ceiling were under 2% and OR's
under 1%. OR's is; A:S's straddles 2%, so that closure is **not** made. What is bounded is narrower:
schemes that overshoot and then recover the boundary, before paying for the recovery. The
mechanism itself belongs to other investigations.

One has since finished. [huff-run-end-rewind](../../composition-probes/huff-run-end-rewind/README.md)
built the paid rewind and stopped at 0.996 and 1.006 of production, inside the OD ceiling here. Its
oracle, given every run's batch count but paying for its rewind, reached 0.973–0.974, where OC,
which is given both, reaches 0.85–0.89. The difference is consistent with the rewind's own latency
taking back most of the gain, but the two harnesses have not been run side by side.

## Verdicts

- `B`, saturating bridge steps: KILL (bar 0.970 on Wikidata, 1.000 on text, both builds).
- `OL`, exit tested one batch early: STOP under its frozen rule, with the caveat above; its ceiling is about 1.1% of a decode
  before any rewind is paid for.
- No production port, no i9 request.

## Reproduce

Capture the dumps as #3723's README describes, on branch `research/hot-loop-chain-huffman-harness`
(`2c2f5bb8cd`). Copy its `huff-screen` directory to `DIR`, then:

```sh
python3 wire.py DIR && cd DIR && cargo build --release
SBP=A:O,A:S,A:C,OR:O,OD:O,OL:O,OC:O,B:O ./target/release/hlc-huff-screen 25 wikidata.dump text.dump
```

Setting `RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries'` gives the second build.
