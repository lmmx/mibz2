# Decoding each selector group in a fixed number of lookups

`decoder-composition--fixed-trip-group-lookups`, 24 December 2026. **Verdict: STOP.** The kernels
are exact and slower: 1.03-1.06 of production's time on held-out Wikidata with the best selection
rule, 1.59-1.62 when every table uses the fixed schedule.

**Question.** A 50-symbol group takes production a data-dependent number of lookups, because each
returns one to three symbols, so every run ends in data-dependent loops. Suppose instead that each
lookup returned exactly two. A group would be 25 lookups at constant store offsets, with no symbol
count, no tail and no run-end branch, and the only loop count left is known from the selectors
before the run starts. The rule, frozen before any count, is in [CONTRACT.md](CONTRACT.md).

**What is deleted and what is charged.** Production's table built without its triple pass already
is the exact-pair table, so the schedule adds no table and no cache line, and saves construction
(3.6 to 2.2 ms over Wikidata's 1,606 tables, included below). What it adds is lookups: a pair of
codes longer than the root's 10 bits, an *overflow*, needs a branch and a second one.

## Exact counts

| a group | Wikidata | text |
|---|--:|--:|
| production's lookups | 23.96 | 23.28 |
| of them in run tails (a run) | 4.26 | 3.84 |
| exact pairs, 10-bit root: lookups | 27.88 | 28.72 |
| overflows, 10-bit root | 2.98 | 3.72 |
| overflows, 11-bit root (8 KiB a table) | 1.74 | 2.55 |
| overflows, 12-bit root (16 KiB a table) | 1.03 | 1.67 |

Wikidata has 189,117 runs over 501,448 groups. Exactly one symbol a lookup doubles the chain;
exactly three overflows 6 to 10 times a group. Pairs were the only stride the counts allowed.

## Timing

Paired medians against production, 15 rounds, table construction and selection charged to both.
F takes an overflow in an out-of-line call, G inline. The number is the selection threshold: a
table is fixed when its code lengths alone predict an overflow in fewer than that many of 1,024
pairs. `2000` fixes every table; 60, the best on the even blocks that chose any table, takes 18% of
groups. (30 takes none, so it is production.)

| arm | Wikidata, 215 held-out blocks: default | JCC-32B | text: default | JCC-32B |
|---|--:|--:|--:|--:|
| F60 | 1.0331 | 1.0367 | 1.0131 | 1.0089 |
| G60 | 1.0432 | 1.0595 | 1.0044 | 1.0158 |
| G2000 | 1.5857 | 1.6163 | | |

The bar was 0.970 on Wikidata and 1.000 on text in both builds. Single rounds spread by up to 35%
in the default build, so differences of a few percent are not resolved; the direction and the size of
G2000's loss are.

Symbols, `256` positions, result and bit position equal production's on all 564 blocks of five
corpora with every table fixed, and on 1,500 truncated or corrupted cases each of Wikidata, text,
runs and random (`results/malformed-*.txt`; symbols compared where the block completes).

## Why it does not pay

- **An overflow costs about 23 ns, some 65 cycles, not the 22 the contract charged.** That comes
  from fitting per-block times to groups and overflows (`results/fixed-group-fits.txt`). No
  counters were available to split it.
- **The fixed group has almost no margin to spend.** The same fits give it 82-85 ns on Wikidata with
  no overflow at all, against about 88 ns for production's average group. That pays for about 0.2 of
  an overflow. The 18% of groups on the best tables average 0.95, and even a 12-bit root averages
  1.03. On text the fixed group is no faster than production even with overflows free.
- **Production's lookups are already as few.** Three-symbol entries bring it to 23.96 lookups a
  group, below the 25 of the ideal fixed schedule. Regularity has to be bought with chain steps.

## The 43-59 ns run price is not a stable number

The same regression as the 19 December screen (time on symbols and runs) gives 43 ns a run here
over all 431 blocks. But 198 of those hold 200 groups or fewer. On the 233 larger blocks it
gives 20-24 ns, and 12-21 ns once exact lookups replace symbols. Weighted by relative error over
all blocks it is negative. (`run_price.py`, `results/run-price-fits.txt`.)

So on this VM the per-run term is nearer 12-24 ns, or 5-11% of Wikidata Huffman time, than 22-30%.
At Huffman's 12.7% share of the cost map's 0.5.35 stage time, deleting *all* of it for free would be
about 0.7-1.3% of a decode. This is a regression, not a causal price; the investigation
`explore--selector-boundary-price` measures that directly.

## Scope and reproduction

One Xeon VM (family 6 model 207, 48 KiB L1d a core, about 2.8 GHz by a multiply chain), no
hardware counters, no i9 run. Production `src/` is untouched. Wider roots were counted, not built.
Not excluded: a schedule whose lookups never overflow without a larger table.

`capture.patch` (unchanged from #3971) applies to `a3dff72abe`; make the dumps as
[the 19 December README](https://github.com/lmmx/mibz2/tree/research/hot-loop-chain-huffman-harness/research/explorations/hot-loop-chain-huffman)
says. Then in `screen/`:

```sh
cargo build --release   # and again with RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries'
B=target/release/hlc-huff-screen
FT_CENSUS=1 $B 0 A wikidata.dump text.dump > census.tsv
python3 ../price.py census.tsv 2.82 wikidata=43.0 text=35.6
HRE_PARITY=1 $B 15 P0,G60,F60,G2000 wikidata.dump
HRE_FUZZ=1500 $B 0 F2000,G2000,G60 wikidata.dump
for a in P0 G2000; do HLC_PERBLOCK=$a $B 1 A wikidata.dump > $a.tsv; done
python3 ../fit.py census.tsv G2000.tsv P0.tsv   # a census of one corpus
python3 ../run_price.py census.tsv P0.tsv
```
