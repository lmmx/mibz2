# F3. What could survive its own costs?

The objective is ten-thread elapsed time inside a fresh decode_parallel
call on Wikidata x4. **Current physical effect unknown.** These are paper
prices for choosing implementations. At 6.67 GB/s the reference is
125.757 ms. Closing the gap to 83.880 ms needs 41.877 ms. No paper below
approaches that.

## Reading the ledger

Use `python3 "$p/paper.py"` at the [pinned inputs](README.md). The
[ranked table](results/ranking.tsv) contains both layouts' unrounded
inputs and totals. [All charged operations](results/ledger.json) give
the assumptions separately, including setup and guard work. The
[control](CONTROL.md), [geometry](GEOMETRY.md) and [capacity](CAPACITY.md)
describe the underlying events. Counts come only from Open 1–117,
scaled by the ratio of total Program bytes to training bytes
(209,691,304 / 105,295,270). No improvements assigned to the other
198 blocks, fresh page faults, output release, or the front. The
same output scaling is used for costs and credits.

* Free is the x4 D wall-ms ceiling of a specific opportunity before
  replacement costs and overlap. Each D debit and credit is core-ms
  per **one** stream. Different rows often spend the same opportunity.
* D and J savings are x4 **wall-ms saved** on the same reference.
  Negative numbers mean slower. Use CostPlanner(release="0.5.35")
  with the call-only direct boundary. Multiply net x1 CPU improvement
  by 4 / 10 × 1.040663, and each positive result by 1 − 0.1641.
  The compiler layouts have different antecedents. J uses the archived
  J PMU and CRC observations with the same efficiency and clock as D.
  Neither profile has current ten-thread validation.
* At 4.881 GHz the priors are 0.611 ns per short, 9.431/9.641 ns per
  additional LONG, 0.06081/0.06046 ns per CRC byte. Dispatch, ticket
  and rounding **differences** come from [matched earlier
  primitives](../carried-facts/results/units.json). These include
  cross-machine transfer uncertainty. One hot-array byte costs 0.006 ns.
  Unmeasured control, issue and scalar assumptions are listed in the
  [freeze](LOG.md) and source. A 10% cut to realized removal together
  with a 25% increase to expense gives the stress column in the TSV.
* Require ≥1 free ms and positive paid savings on **both** layouts for
  investment. Rank on the weaker result. Prefer distinct mechanisms.
  Rounding here follows ranking. No threshold in this paper replaces
  the repository's performance policy.

## 37 designs and variants

| ID | Mechanism | Free | D removed | D added | D saved | J saved | Limiting factor |
|---|---|---:|---:|---:|---:|---:|---|
| J129 | Four moves then a four-lane jump | 4.311 | 8.485 | 6.437 | 0.713 | 0.707 | features |
| A129 | Compose consecutive jumps in advance | 4.366 | 8.551 | 6.553 | 0.695 | 0.689 | features |
| W65 | Position-weighted gaps with 65+ omissions | 4.944 | 8.990 | 7.456 | 0.534 | 0.592 | power table |
| W129 | Position-weighted gaps with 129+ omissions | 4.311 | 7.986 | 6.475 | 0.526 | 0.518 | power table |
| P129 | Apply word residue after advancing | 4.311 | 8.485 | 7.021 | 0.509 | 0.503 | features |
| J257 | Defer the jump to the third 128 bytes | 3.091 | 5.555 | 4.392 | 0.405 | 0.401 | features |
| O129 | Ordinal short dictionary with jump escapes | 4.999 | 9.879 | 8.770 | 0.386 | 0.374 | features |
| J65 | Two moves then a four-lane jump | 4.944 | 9.645 | 8.786 | 0.299 | 0.361 | features |
| I129 | Consume jumps directly inside spelling | 4.311 | 8.485 | 8.055 | 0.150 | 0.140 | features |
| C03 | Preserve a tail across ordinary CRC calls | 0.100 | 0.198 | 0.028 | 0.059 | 0.059 | tiny |
| R03 | Test for quartets while sealing the copy | 0.253 | 0.607 | 0.456 | 0.053 | 0.053 | small |
| S02 | Ordinal within a width bucket | 1.364 | 2.033 | 1.889 | 0.050 | 0.043 | footprint |
| R01 | Propagate quartet summaries at every concatenation | 0.262 | 0.628 | 0.615 | 0.005 | 0.005 | producer |
| S08 | Rounded two-vector prefix | 1.997 | 0.211 | 0.227 | -0.007 | 0.131 | layout |
| S07 | Peel exact multiples of 64 | 0.010 | 0.024 | 0.045 | -0.009 | -0.009 | tiny |
| R04 | Record exact internal count positions | 0.007 | 0.017 | 0.038 | -0.009 | -0.009 | rare |
| S14 | Terminal-page exact copy specialization | 0.045 | 0.036 | 0.067 | -0.012 | -0.012 | tiny |
| R05 | Original-word CRC plus edits | 0.035 | 0.084 | 0.142 | -0.024 | -0.024 | rare |
| C05 | All suffix residues for unmasked jumps | 2.847 | 6.839 | 7.098 | -0.108 | -0.115 | phase |
| S09 | One fixed 128-byte LONG prefix | 1.256 | 1.147 | 1.440 | -0.122 | -0.120 | splits |
| C08 | Two-lane variable-length streaming register | 2.847 | 6.839 | 7.233 | -0.164 | -0.165 | chain |
| S03 | Dense slot offset with four width bits | 0.543 | 1.305 | 1.865 | -0.233 | -0.237 | capacity |
| R02 | Negative certificate from thick self transitions | 0.253 | 0.486 | 1.133 | -0.269 | -0.335 | induction |
| S11 | Catalogue of immediate LONG successors | 0.922 | 1.550 | 2.396 | -0.352 | -0.325 | branch |
| S12 | Carry a literal after the LONG | 0.133 | 0.320 | 1.324 | -0.418 | -0.418 | coverage |
| S04 | Fold 16-byte short payload plus width | 0.691 | 0.830 | 2.108 | -0.532 | -0.536 | dependency |
| S05 | Group classifier on four u16 codes | 2.908 | 3.493 | 5.767 | -0.947 | -0.885 | branch |
| C02 | Byte-table jump at a 257-byte cutoff | 1.725 | 4.143 | 6.584 | -1.016 | -1.026 | fragmentation |
| S01 | Class bits on sealed bands | 0.709 | 0.000 | 3.215 | -1.338 | 0.330 | layout |
| S10 | Lane queue of deferred LONG bodies | 2.908 | 4.890 | 8.330 | -1.432 | -1.328 | producer |
| C09 | One jump per adjacent LONG run | 4.343 | 10.434 | 13.944 | -1.461 | -1.462 | chain |
| C04 | Whole 64-byte groups in a phase cache | 2.200 | 2.215 | 8.021 | -2.416 | -2.403 | phase |
| S13 | Contract just the LONG edges | 2.070 | 3.233 | 9.243 | -2.502 | -2.472 | permutation |
| C07 | Issue a CRC vector beside each payload store | 5.308 | 1.258 | 7.573 | -2.629 | -2.629 | dependency |
| S06 | Exact prefix bound for a page | 0.283 | 0.680 | 6.367 | -2.368 | -3.323 | producer |
| C06 | Word-by-word suffix powers | 5.308 | 12.751 | 22.166 | -3.919 | -3.947 | volume |
| C01 | Close the register at every large word | 2.847 | 6.839 | 16.925 | -4.199 | -4.214 | fragmentation |

S01–S14 isolate spelling decisions. S08 reproduces the earlier
layout risk of rounded moves. An immediate width on every token (S03)
recovers its own load but spends an issue slot masking the offset.
S02's 0.043 ms weaker result has neither scan saving nor robustness.
R01–R05 price dictionary scans and RLE1. Even free SWAR removal
reaches just 0.253 ms. C01–C09 price CRC alone, including the seam costs
that make the 257-byte table proposal lose. The remaining nine rows
use a copy decision to find whole-word CRC actions.

**Predictions and accounting errors.** The four-lane 129 action priced
inside the forecast 0.5–1.8 ms. J65 priced lower. Re-reading the tape,
ordinary independent CRC calls, and flat per-code suffix products all
lost. If the prediction about flat work includes the bucket assignment
in S02, its marginal positive sign is a miss. No paid figure reaches
one tenth of the target gap. In the first calculation O129 accidentally
omitted its ordinal flag and duplicated J129. The discarded ranking
digest was `942ac0c16b6b9aabdaa046c80f125413f49832a9d139890c92379dc4218b10b0`.
Enabled only the existing ordinal terms. Checked both ledgers for exact
equality outside O129 and added assertions against duplicate prices.
O129 now saves 0.386/0.374 ms.

## Shortlist before any decoder change

Build **J129** and **W65**. A129 adds an adjacency optimization to
J129 with lower predicted value. In particular 17,025 adjacent 129+
links cannot buy all the pair checks. W65 is the highest-ranked distinct
second algorithm. W129 is near it but would test the same algebra again.
Both selected designs are vulnerable. Their stressed D savings are
−0.171 and −0.512 ms. A control that pays an extra cycle on every
short can erase either margin. The check must count the new instructions
and look for bounds, target features and register spills. No training
data justify a physical claim.

**Shared movement.** The descriptor of a final LONG has eight unused
bytes. Precompute the zero-seeded polynomial adjusted to precede that
word. For small LONGs issue one fixed prefix from a guarded tape. For
ones with a continuation use the same decision to copy the rest and
record the action. Pay the width cost on edited words too. The action
is a position and a code. No further visit scan, page widening,
dictionary phase cache, endpoint instruction or modified chase. Large
or unsupported blocks may keep the complete original finish.

**J129.** The normal 64-byte step uses four folded 128-bit lanes.
Suppose W is an omitted word of length L and g = 64q + r bytes follow
before the next action or tile end. Add the preconditioned W to the
last lane and shift all four lanes by **L + r**. XOR a group ending at
W.end + r with its first 64 − r bytes masked off. These masked bytes
are within W and already written. The q remaining groups are regular.
Collapse once at the tile end. The opportunity is 946,706 removed
regular steps against 203,531 jumps plus tile starts on training.
The price debits 1.602 core-ms x1 for jump steps, 0.814 for irregular
loops, 0.992 for short bounds and 1.185 for the dictionary CRC, among
other charges.

**W65.** Work with independent weighted terms. Remove a word with
the same preconditioned polynomial, multiply by its start weight, and
use one position weight per ordinary 16-byte vector. Within bounded
epochs an arbitrary starting phase needs no word-specific table.
Fold only on reaching an epoch boundary and at tile end. Fewer
dependencies come at the cost of power reads and masking. The old
per-piece weighting result is relevant, but no per-literal work is
proposed. The opportunity combines 327,364 omitted words with
2,238,387 full and 246,620 partial ordinary vectors on training.

In both cases a benefit requires *fewer actual full folds* after setup,
not just a larger number of nominally skipped bytes. Count the initial
group, gaps, newly compiled short path and all failure routes.
