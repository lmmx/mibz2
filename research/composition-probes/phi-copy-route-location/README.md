# Copy-route location: the Φ-copy scheme cannot locate its own sources cheaply enough

Investigation `decoder-composition--phi-copy-route-location` (mechanism `phi-copy-self-location`,
across `permutation-product-discovery`). Registration frozen at `73986a3e` before any count
([`registration.md`](registration.md)); rescue B and two addenda appended before their own counts.
Draws on #2749 (`research/permutation-product-probes/phi-copy-spelling/`). Counts only; nothing
timed. Crate `#![forbid(unsafe_code)]`, fmt and clippy clean; hashes in `data/SHA256SUMS`.

## Pins

- Base `origin/master` `b00efa0a`. Corpus `wikidata.bz2` rebuilt from `origin/bench-data`
  (`bench/wikidata.py build`, 431 blocks, 0 windows failed), SHA-256 `82f65ace…9915`.
- Admission: `src/open_core.rs` byte-identical to #2749's (SHA-256 `92a27156…5382`); 233
  admitted, held-out = last 116, `n = 104,398,845`. Census 5.7 s per arm in a session container.

## Parity (void condition): reproduced

`Σ r_D = 741,399`, `C_word = 34,522,200`, and the literal positions on head readings
`= N_pred = 7,508,693`, all equal to #2749. Every copy step is asserted against the ground-truth
walk (`z_{p+1} = LF z_p` = source row + 1, and the source's location), every table read and write
against the ground-truth location, every head completes, and `F + C + S + O = C_word − r_D`
holds in every arm. Exhaustive run on all 18,025 columns (`{a,b}` `n ≤ 12`, `{a,b,c}` `n ≤ 8`):
no assertion fails (`data/exhaustive.txt`).

## The idea tested

After a literal at row `z` (an `L`-run start), the next row is `LF z` and its predecessor, the new
copy source, is `LF z − 1 = LF w`, where `w` is the end of the previous run of the same letter. At every literal
the predecessor `z − 1` is itself a run end, and the scheme knows its location because it is the
row being copied from. So literals can write run-end locations into an `r`-entry table and later
stretches can read them: no suffix-array samples, if writes precede reads.

## Result (held-out totals, `/ n`)

| arm | `F` literal LF | `T` lookups | `S` deadlock walks | `O` orphan walks | **`D`** | writes / `r` | blocks `D < 0.130 n` |
|---|---:|---:|---:|---:|---:|---:|---:|
| **A** (registered) | 0.0719 | 0.0119 | 0.0115 | 0.0636 | **0.1590: OVER** | 0.214 | 32 / 116 |
| B (rescue: walk source-blocked heads first) | 0.0719 | 0.0135 | 0.0320 | 0.0551 | **0.1726: OVER** | 0.228 | 3 / 116 |
| A2 (model correction, addendum 3) | 0.0719 | 0.0130 | 0.0110 | 0.0552 | **0.1511: OVER** | 0.230 | 57 / 116 |
| B2 (correction + rescue B) | 0.0719 | 0.0144 | 0.0278 | 0.0472 | **0.1612: OVER** | 0.242 | 12 / 116 |
| oracle2 (every run end located free; diagnostic) | 0.0719 | 0.0715 | 0.0163 | 0 | 0.1597 | — | 33 / 116 |

Per block, A2's `D/n` is 0.112–0.294 (median 0.130). Copied positions `C` (independent row reads
and letter compares, uncharged) are 0.165–0.235 `n`.

**Frozen verdict (arm A): OVER**, `D = 0.1590 n ≥ 0.130 n`, scoped to table self-location under the
registered greedy policy. Rescue B: OVER. The corrected arms do not change the verdict: the best,
A2, is 0.151 `n`.

## What this settles

- **The cycles are the cost, not the lookups.** `F` (0.0719 `n`, one `LF` per literal) is the
  scheme's floor; the room left for locating sources is 0.058 `n`. Lookups take only 0.012–0.014
  `n`; the write/read cycles take `S + O` = 0.066–0.087 `n`. Only 21–24 % of literals can write their
  run end, because a literal reached from another literal must itself look up its predecessor,
  and on Wikidata literals are 22 % of head positions, so they come in chains whose entries no one
  has written yet. A deadlock walk that loses the location then orphan-walks to the next literal
  and skips that literal's write too.
- **The deadlock policy is not the lever.** Preferring heads that keep their location (B) breaks
  more, smaller cycles and costs more in total; the orphan walks fall but deadlock walks
  triple.
- **Even a free certificate does not bring this scheme under 0.130 `n`** (oracle2, 0.160 `n`,
  diagnostic only): a lookup after every literal plus the copy sources' mutual waits (`S` =
  0.016 `n`) exceed the room. Its `T` charges a lookup after literals followed by literals,
  which a free certificate would not need; without those it would still carry
  `F + S` = 0.088 `n` plus a lookup per post-literal stretch.
- Against #2749's priced route (certificate 0.121 + walk 0.027 + `X` 0.072 = 0.220 `n`), table
  self-location removes about 0.07 `n` and needs no induction, but it stays above `OpenCells`'
  0.130 `n` pair updates. Head detection (cited `Σ(h+1)` = 0.105 `n`, here independent compares
  of copied rows) is uncharged in every arm, so every figure is optimistic.

## Not charged (optimistic)

Head detection; copied positions `C`; derived-letter ranking; the table's `r` entries of memory;
the successor row when a source passes into the next `I` row (≤ 30 cases per arm).

## Next distinct question (not taken)

A scheme whose literal is not one `LF` step: the floor here is `F = r`, and 0.130 − 0.072 leaves
too little for any location scheme with cycles. Either literals must be placed in text order
from the run records in batches (a sort or scatter rather than dependent steps), or chains of
consecutive literals must be spelled as one unit (a literal run `w` copied from a shared
dictionary of run sequences). Both change what a literal costs, not how a copy is located.
