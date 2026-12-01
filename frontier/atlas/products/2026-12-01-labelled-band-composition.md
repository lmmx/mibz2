# Exact labelled interval composition, and why powers need not stay small

**Operation ID:** `labelled-band-compose`. **Disposition:** proved structural
proposal with a finite falsifier and a tight power-fragmentation example. This is
neither a measured prebuilt consumer witness nor an online constructor record.

## Contract and relationship to the atlas

Let `p` and `q` be permutations of the original integer coordinates `[0,n)`.
Each input partitions that entire domain into nonempty intervals. On an interval,
the displacement and emitted finite byte word are constant. The operation returns

`r(x) = q(p(x))`, with emitted word `U(x) || V(p(x))`.

Input words live in a shared exact concatenation DAG; word identifiers from a
different arena are not interchangeable. Empty words, fixed points and multiple
cycles are permitted. The output is a permutation in the same coordinates, but
composition can change its cycles. For a labelled power, the query returns
`p^k(x)` and exactly the `k` source symbols encountered starting at `x`; power zero
is identity with the empty word.

This addresses the programme's proposed certified interval composition operation.
It could support upstream band manipulation for F1a/F1b/F4a, but does not construct
their anchor sets or preserve their first-return contract by itself. A sparse
anchor map requires an explicit coordinate adapter or a separate partial-domain
algorithm, with its bytes and cost charged. No such adapter is implemented here.

Primary sources are the [original labelled-band contract](2026-11-30-labelled-return-bands.md)
and [research programme](../../../docs/journal/2026-11-30-permutation-research-programme.md)
at baseline `10a0022c9179be1fb8b0400874b05d2e4ce780ea`. The historical consumer
witness remains `943abeb5f6fbe854eb5cb69aa34fe45c826cfd2c`. This receipt makes no
novelty claim for interval-exchange composition itself.

## Band-only construction and bound

For each source band of `p`, translate its interval into image coordinates. Since
`p` is bijective, these image intervals partition `[0,n)`. Sort them by image
start, then sweep them together with the source intervals of `q`. Each nonempty
intersection `[s,t)` becomes the source interval `[s-d_p,t-d_p)` with displacement
`d_p+d_q` and a DAG concatenation of the two input words. Bucket pieces by their
original `p` band to restore source order. Translation preserves order within a
band, so no row enumeration or sort of individual coordinates is needed.

If the inputs have `B_p` and `B_q` bands, their image/source partitions have
`B_p-1` and `B_q-1` internal endpoints. Their common refinement therefore has

`B_raw = B_p + B_q - 1 - c <= min(n, B_p + B_q - 1)`,

where `c` is the number of shared internal endpoints. Every output piece has
positive integer width, giving the second bound by `n`. The translation of the
common refinement back through `p` establishes coverage, exact destinations and
bijectivity. Its two constant input words establish the emitted-word equation.
This is the count before any coalescing; it does not assume that DAG identifiers
are a semantic equality test for differently parenthesised strings.

For valid inputs with image order already available, the sweep and output cost
`O(B_p+B_q)` plus word interning. The reference Python implementation also checks
source covers, image covers and word identifiers, and sorts image intervals:
the comparison-work bound is `O(B_p log B_p + B_q log B_q)`, with linear record
scratch. Dictionary interning has expected constant-time operations; no worst-case
hash-table bound is claimed. Materialising emitted bytes is separate work.

## Tight obstruction for labelled powers

Repeated composition, or any parenthesisation of `k` copies, gives

`B_k <= min(n, 1 + k(B_1-1))`.

This is not a logarithmic-size certificate for repeated squaring. Take the simple
rotation `p(x) = (x+1) mod n`, label row `n-1` with `1` and all other rows with
`0`. The one-step map has exactly two bands. For `0 <= k < n`, starts
`0..n-k-1` emit the same all-zero word and share one displacement. The remaining
`k` starts each put the single `1` at a different word position, so each must be
a separate band. For `k >= n`, the first `n` symbols already distinguish every
start. Thus even a *minimal semantic* labelled representation has exactly

`B_k = min(n, k+1)`.

With every source label instead `0`, every length-`k` word is equal. The minimal
unlabelled/control representation has one band when `k` is a multiple of `n` and
two otherwise. At `n=64, k=32`, the counts are `33` versus `2`; at `k=64`, `64`
versus `1`. Labels alone force the growth. The raw implementation also retains
unnecessary historical cuts in the control (`33` and `64` respectively); the
recorded canonical counts come from the dense oracle, not an implemented cheap
coalescer. This distinguishes unavoidable labelled fragmentation from an
implementation's failure to merge redundant pieces.

Powering is also not cycle-preserving contraction: a cycle of length `l` becomes
`gcd(l,k)` cycles, each of length `l/gcd(l,k)`. For example a six-cycle squared
has two three-cycles. Starting at one coordinate and following the powered map
does not necessarily visit every original row. A decoder using such shortcuts
must establish its own visit/output coverage and stopping rule.

## Representation and consumer costs are still owed

The executable is a Python proof probe, not a packed implementation or timing
study. A possible explicitly bounded packed layout, for `n < 2^32`, fewer than
`2^32` DAG nodes/payload offsets and word lengths below `2^64`, would charge:

- `20 B` per band: two 32-bit endpoints, signed 64-bit displacement, 32-bit word ID;
- `17 B` per DAG node in packed arrays: one tag, 64-bit length and two 32-bit
  child IDs or a leaf payload reference; every retained node is counted;
- all literal leaf bytes, including any one-use word bytes;
- any retained image-order directory (`4 B` per band), hash/index capacity and
  allocator overhead, plus separate construction scratch and emission stack.

These are field counts under the stated widths, not measured Python or Rust
allocation sizes. The reference retains intermediate DAG nodes, even when no
final band points to them; they cannot disappear from an actual cost ledger
without charging reclamation. DAG concatenation avoids copying word contents at
each composition, but emission still expands the DAG and writes every requested
byte. It is not free output or a consumer-speed result. Binary search on sorted
source endpoints provides a query in `O(log B)` before expansion; no uncharged
original-row lookup table is assumed.

## Frozen evidence and next discriminating question

The [registration](../../../research/permutation-product-probes/labelled-band-composition/registration.md)
was committed before implementation/data at `8b4b1a8ba5cc5498133d7835c059da424f53bdc4`.
The [checker](../../../research/permutation-product-probes/labelled-band-composition/check.py)
and [raw result](../../../research/permutation-product-probes/labelled-band-composition/data/finite.json)
are pinned at `ed534f89751f8ed7465f7d681dfaf311fa8f1c2e`.
Result SHA-256: `a272dc26e81bc7b95f1ab67fa54f9b99c45b6f4e3e23780d7a575dce61dd17ef`.

- All `149,828` permutation-pair/binary-labelling cases through `n=4` reproduce
  every destination and ordered emitted word and obey the additive band bound.
- All `4,282` permutation/labelling inputs through `n=5`, totalling `46,078`
  powers including zero, reproduce destinations, words and the cycle split.
- Rotation/control families at `n=2..64`, `k=0..2n`: all `8,442` map queries
  reproduce the exact raw/canonical counts and the claimed obstruction.
- `1,000` seeded cases through `n=64` pass composition and higher-power checks;
  all nine invalid cover/image/word-ID fixtures are rejected. Zero failures.

Reproduce with `python3 research/permutation-product-probes/labelled-band-composition/check.py`.
The registered 600-second/512-MiB execution bound was respected. No real corpus,
offline construction timing, hardware run, prebuilt consumer timing, decoder
price or catalogue import is claimed. Existing scoped STOPs remain unchanged.

The next distinct question is whether *selective*, return-aware composition on
the existing balanced real-block bands keeps enough intervals and reusable words
to beat a row-based operation after charging word-DAG construction and lookup.
The rotation family should be a guard against inferring compact labelled powers
from a compact unlabelled map. The present receipt is available to constructor
and incubation work; it creates no production or workstation obligation.
