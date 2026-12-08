# Literal chains: Φ-copy literals come in long runs, so collapsing them clears 0.130 n, but only by moving the work

Investigation `decoder-composition--phi-literal-chain-units` (mechanism `phi-literal-chain-collapse`,
across `permutation-product-discovery`). Registration frozen at `6798d316` before any count
([`registration.md`](registration.md)). Draws on #2772 (`research/composition-probes/phi-copy-route-location/`
at `ee7c56da`), whose corrected arm A2 this reuses. Counts only; nothing timed. Crate
`#![forbid(unsafe_code)]`, fmt and clippy clean; hashes in `data/SHA256SUMS`.

## Pins

- Base `origin/master` `ee7c56da`. Corpus `wikidata.bz2` rebuilt from `origin/bench-data`
  (`bench/wikidata.py build`, 431 blocks, 0 windows failed), SHA-256 `82f65ace…9915`.
- Admission and simulation: `src/open_core.rs` byte-identical to #2772's (SHA-256 `92a27156…`);
  `src/main.rs` is #2772's with the arm changes the registration names. 233 admitted, held-out =
  last 116, `n = 104,398,845`. A few seconds per arm in a session container.

## Parity (void condition): reproduced

Arm A2 rerun here equals #2772's `census_summary_A2.txt` line for line (only the `F` label
differs): `Σ r_D = 741,399`, `C_word = 34,522,200`, literals `7,508,693`, `F = 7,508,569`,
`T = 1,357,002`, `S = 1,149,111`, `O = 5,763,961`, `W = 1,727,687`. Arm C's dynamics are A2's,
so its `T`, `S`, `O`, `W` are the same. In every block of every arm, `F_C` equals an independent
count of maximal literal runs taken from the ground-truth rows, and
`F + C + S + O = C_word − r_D`. The exhaustive run on all 18,025 columns (`{a,b}` `n ≤ 12`,
`{a,b,c}` `n ≤ 8`) passes every assertion in both arms (`data/exhaustive.txt`).

## Result (held-out totals, `/ n`)

| arm | `F` uncollapsed | `F_C` chain jumps | `T` | `S` | `O` | **`D_C`** | blocks `D_C < 0.130 n` |
|---|---:|---:|---:|---:|---:|---:|---:|
| A2 (#2772, parity) | 0.0719 | (`D` = 0.1511) | 0.0130 | 0.0110 | 0.0552 | — | — |
| **C (registered)** | 0.0719 | **0.0160** | 0.0130 | 0.0110 | 0.0552 | **0.0952: ROOM** | 100 / 116 |
| Cn (secondary) | 0.0719 | 0.0160 | 0.0039 | 0.0118 | 0.0710 | **0.1026: ROOM** | 101 / 116 |

Per block, arm C's `D_C / n` is 0.062–0.178 (median 0.084).

**Chains.** 7,508,569 literal steps fall into 1,666,395 maximal chains (mean 4.51, longest 96):

| length | 1 | 2 | 3 | 4 | 5–8 | 9+ |
|---|---:|---:|---:|---:|---:|---:|
| chains | 740,836 | 216,702 | 128,375 | 106,667 | 208,935 | 264,880 |

77.8 % of literal steps are chain-internal (`F − F_C = 0.0560 n`), against the registration's
prediction of about 22 % (`D_C ≈ 0.135 n`, OVER narrowly). **The prediction was wrong**: a literal
is far more likely to follow a literal than the base rate says. The 17 blocks with `r / n > 0.1`
carry 26 % of the chain-internal steps; the rest are spread across ordinary blocks. A chain is a
stretch of text in which every letter starts a BWT run, so the column carries no context to copy
from there.

**Frozen verdict (arm C): ROOM**, `D_C = 0.0952 n < 0.130 n`, a lower bound with the batch
construction `B`, head detection, copied positions, ranking and the chain table's memory
uncharged. Cn, which also drops the chain-internal lookups, gives ROOM at 0.1026 `n`: the lookups it
saves (0.009 `n`) come back as orphan walks (+0.016 `n`), because chain-internal literals then make
no table writes.

## What the verdict does not say: the work moves, it does not vanish

The registration counts the batch construction as uncharged independent work, and reports it
(arm C, held-out):

- registered construction (prefix scan, links, pointer doubling over `⌈log2 96⌉ = 7` rounds):
  `B = 0.577 n`;
- the cheapest construction this census can see (post hoc, decides nothing): the scan `r`, one
  link per literal, and one compact step per chain-internal literal, walked from the chain
  starts: `B_lin = 0.200 n`.

`D` here is an operation count, the same unit as `OpenCells`' 13.53M retained visits. In that
unit, a chain-internal step is not removed by collapsing: it becomes one step on the compact
`r`-entry successor array instead of one step on the `n`-entry `LF` array. `D_C + B_lin = 0.295 n`,
worse than A2's 0.151 `n`. So the ROOM verdict is an oracle result. It says that collapsing would
be enough **if** the construction were cheap per operation, not that the decoder gains.

The finding is a locality question with an exact break-even. With all construction charged at
`κ` times a walk step: `0.0952 + 0.1998 κ < 0.130` needs `κ < 0.174`. With only the chain walk
charged (the scan and links folded into the run-record pass that already exists): `κ < 0.62`. Per
block the successor array has `r` entries (about 210 KB at 4 bytes each, held-out median), against
the `n`-entry `LF` array's 3.4 MB. That is the difference between an L2-resident chase and an
L3-or-DRAM chase. Whether it is worth 0.17–0.62 of a step is a timing question this census does not
answer.

## Not charged (optimistic)

Construction `B` (above); head detection (cited `Σ(h+1) = 0.105 n` of independent compares);
copied positions `C`; derived-letter ranking; the chain table's and successor array's memory; the
chain letters' spelling (their stores are independent, at offsets from the chain's first position).

## Next distinct question (not taken)

Time a literal step on the compact run-start successor array against an `LF` step on the decoder's
`n`-entry array, inside the real walk, on held-out Wikidata blocks: is `κ` below 0.62 (chain walk
only) or below 0.174 (all construction)? If it is, the Φ-copy route earns a paid constructor
comparison against `OpenCells`; if not, this route is closed in operation units. A cheaper
construction than walking every chain once would also do. The census shows none: each
chain-internal literal must be touched at least once to learn its successor.

## Files

- `registration.md`: frozen question, arms, rule and prediction.
- `src/main.rs`, `src/open_core.rs`: census crate (`census WIKIDATA.bz2 OUT.tsv A2|C|Cn`,
  `exhaustive`).
- `data/census_heldout_{A2,C,Cn}.tsv`: per-block rows; `data/census_summary_{A2,C,Cn}.txt`;
  `data/exhaustive.txt`; `data/SHA256SUMS`.
