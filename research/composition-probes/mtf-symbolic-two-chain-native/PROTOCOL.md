# Protocol (frozen before data): native two-chain symbolic MTF/RLE2 in one thread

Investigation `decoder-composition--mtf-symbolic-two-chain-native`, draws on
`decoder-composition--mtf-symbolic-chunks` (the Python proof that a chunk decodes on
identity indices and maps through its incoming alphabet) and on the read-only Knuth
inventory `spin-arb/knuth-fascicles` at `ad101d6546339a97a14dd160574455c075c5b760`.

## Question

The MTF/RLE2 stage (A6a) is a dependency chain: each symbol's move reads the list the
previous symbol left. The symbolic-chunk result says a second chunk of the *same block*
can be decoded with no knowledge of the first chunk's final list, on slot ids
0..255, and renamed afterwards (renaming commutes with every rank move: the list is
acted on by position, so the S_256 action on labels is equivariant). Two such chains
are independent and can be interleaved in one thread, giving the core two dependency
chains to overlap. The renaming is a byte permutation applied to the second chunk's
output, Knuth's MOR byte permutation t_j = x_{j pi} (pf1a 7.1.3 p.50, inventory concept
`mor-mxor-instructions`), here a 256-entry table rather than 8 bytes.

Does that pay natively, on the primary corpus, once every added cost is charged:
the planning pass (chunk split and the first chunk's output length), the fix-up of the
second chunk's bytes, and the count permutation?

## Arms (one thread, the same binary, the same blocks)

- `ship`: shipped `mtf::mtf` (AVX2 two-level register list where detected), reference.
- `one`: one chain of the probe kernel: list head of 16 bytes in a `u128` register
  (branch-free move for index < 16), bytes 16..255 in memory (shifted for index >= 16),
  RLE2 runs as libbzip2.
- `two`: two chains of the *same* probe kernel interleaved symbol by symbol in one loop,
  the second on slot ids; then fix-up and count mapping. All planning included.

The probe kernel exists so that `one` and `two` differ only in the chain structure;
`ship` places them against production.

## Split rule

h0 = len/2 over the block's symbols (EOB included). The second chain starts at the first
h >= h0 with syms[h-1] >= 2 and syms[h-1] != eob (so no RUNA/RUNB run is open across
the split and the first chunk ends on a literal). If none, `two` runs as `one` (counted).
The first chunk's output length is computed by a planning pass over syms[0..h] (literals
count 1, runs by libbzip2's weights) and is charged to `two`.

## Exactness contract

For every block: `ll` bytes and `counts` of `one` and `two` equal `ship`'s, and the
returned length equals. Valid blocks only (the primary corpus decodes); error ordering
(RunTooLong / BlockTooLong) is out of scope for this probe and stated as such: a
production form would need the ordered error rule of the symbolic-chunks reference.

## Measurement and decision rule

Input: `corpora/wikidata.bz2` (SHA-256 `82f65ace...`, 431 blocks), symbols collected once
by the shipped scanner. Timing: each arm over all blocks in decode order, R = 15 rounds,
arm order rotated each round, the per-arm figure is the median over rounds of the summed
block times (`Instant`), plus min. Machine: this session's VM (Xeon @ 2.3 GHz, 4 vCPU),
default release build, and a JCC-32B aligned build as control (DECODER.md).

Decision (on medians, both builds must agree):
- **PROMISING** if `two / one <= 0.85` and `two / ship <= 0.95`.
- **SCOPED STOP** if `two / one > 0.95` (no ILP to harvest at this kernel shape).
- **INCONCLUSIVE** otherwise: name the cost that ate the gain.

Budget: one session, this VM only, no hardware queue, no production change.

## v1 verdict (frozen, 4 Dec 2026, before any v2 code)

`v1-default.json`, `v1-jcc.json`: exact on 431/431 blocks (bytes, counts, length), one fallback
block. `two/one` median **1.2739** (default) and **1.2368** (JCC-32B), both above 0.95:
**SCOPED STOP** for the v1 shape. Census: the second chunk holds 50.0% of the symbols but
66.8% of the output bytes, so the per-byte rename touches ~140 M bytes; `two - one`
(~55-62 ms) matches a byte-gather over them. `one/ship` is 2.31x / 2.42x: the u128 head's
variable shifts are far slower than the shipped register shuffles.

## v2 amendment (registered after v1 data, before v2 data): one rescue, named cost

- The second chain emits literals as slot ids in place and records each run as
  (output offset, length, slot) without filling it; the fix-up renames the literal bytes
  between runs and fills each run with the renamed byte. Rename work then scales with the
  second chunk's symbols (12.5 M), not its bytes (140 M). The first chain and `one` fill
  runs directly as before.
- Both probe arms use an 8-byte head (`u64`, branch-free move for index < 8, single-word
  shifts), the rest in memory. This changes `one` and `two` alike.
- An index census (share of literal indices < 8, < 16, < 32) is reported.
- Same exactness contract, rounds, builds and decision thresholds as v1. v1's verdict
  stands whatever v2 shows.
