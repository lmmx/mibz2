# Results: selective pair doubling of Open's retained map (`decoder-composition--packed-pair-walk-l3`)

**Verdict, both attempts, under the frozen rule: BUILD-DOMINATES.** Raising output bytes per
dependent load by doubling Open's retained map has a real but modest ceiling (0.81-0.84x of the
shipped walk at best), and the separate pass that builds it costs 2-6x more than the visits it
removes. The break-even for the whole build is 0.75-0.8 ns per row, which is the cost of a bare
independent gather on this machine. A doubled map can only pay if the decoder's construction already
produces it.

- Registration: [`registration.md`](registration.md), frozen at `915482e2` before any data, with
  amendments 1-3 (all before the held-out run). Base `origin/master` `ba1c8b6`.
- Binary SHA-256: [`data/binary.sha256`](data/binary.sha256), built from the sources at `69241cf9`; a later `cargo fmt` changed whitespace only (the rebuilt binary differs by panic line locations). Machine: 4-vCPU Intel Xeon at 2.30 GHz
  (48 KiB L1d, 2 MiB L2 per core, shared L3), rustc 1.99.1, one thread pinned (`taskset -c 1`), wall
  clock, nine rounds with the arms rotated. Not the i9; nothing here prices a decoder.
- Corpus: canonical `wikidata.bz2` (`82f65ace…`), 233 Open blocks; train `[0..117)` for development,
  held-out `[117..233)` run once (the L3 cell retried once after a VOID, as frozen).

## Exactness (gate 0): PASS

233/233 blocks: every packed, fused and pair-code arm, at every round, emits the same bytes as
`ctrl4`, whose output matches the recorded `OpenCells` SHA-256 (2,330 checks). Every spliced unit
(8 train, 3 held-out) emits the concatenation of its blocks for every arm. Unit tests cover all
single cycles with m <= 7 at every head (three rounds), random cycles up to 40,000 rows with long
and indirect words, and splicing ([`data/exact.txt`](data/exact.txt), [`data/tests.txt`](data/tests.txt)).

## What the operation does

Open's walk emits, per dependent load, the word of one retained row. One selective round replaces a
row's link by `J(J(j))` with the two words joined, when both are short, the joined word still fits,
and the successor is not an anchor (anchors stay walk boundaries, so every round is exact for any
labelled bijection).

- **Attempt 1, broadword packing.** 8-byte self-contained records: 20-bit link, 3-bit length, anchor
  tag, up to 5 word bytes; joining is `p_j | p_s << 8 len_j`, branch-free. `P0` = packed, no doubling;
  `D1`/`D2` = one or two rounds; `F1`/`F2` = the first round fused with packing.
- **Attempt 2, pair codes.** Shipped 4-byte narrow edges; a joined pair gets a new dictionary code
  (interned by the two codes) and the unchanged shipped walk consumes it. `Q1`/`Q2` = one or two
  rounds; `S1`/`S2` (diagnostic) = a branch-free table capped at 8 successor pairs per code.

## Census (train): bytes per dependent load rises sharply

One packed round lifts train Wikidata from 8.07 to 13.9 B per visit, two to 20.8, three to 21.2
(the 5-byte cap binds) ([`data/census_train.tsv`](data/census_train.tsv)). Each block has about
1,014 words and on average 3,273 distinct joinable (word, successor word) pairs, at most 6,025
([`data/pairs_train.tsv`](data/pairs_train.tsv)), so a block's pair dictionary fits the 14 code bits
beside 17-bit links. Held-out: 7.72 B per visit for Open, 13.3 (`D1`), 19.7 (`D2`), 14.1 (`Q1`).

## Held-out timing

L3 proxy: consecutive single-cycle blocks spliced into one cycle below 2^20 rows (exact), so the
shipped edges exceed this VM's L2; 3 units, 1.77M rows. L2: per-block maps, 116 blocks, 13.53M rows.
Medians in ms; oracle = walk alone, paid = pack + rounds + walk. Every timed walk follows an untimed
read of its map (amendment 3).

| arm | L3 B/visit | L3 oracle/ctrl | L3 paid/ctrl | L2 B/visit | L2 oracle/ctrl | L2 paid/ctrl | L2 walk ns/visit | round ns/row (L2) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `ctrl4` | 6.61 | 1 (8.98 ms) | 1 | 7.72 | 1 (53.43 ms) | 1 | 3.95 | - |
| `P0` | 6.61 | 2.00 | 2.32 | 7.72 | 1.40 | 1.93 | 5.52 | - |
| `D1` | 11.65 | 1.24 | **2.09** | 13.26 | 1.24 | 2.62 | 8.45 | 3.38 |
| `D2` | 18.07 | **0.84** | 2.21 | 19.65 | 1.13 | 3.14 | 11.34 | 2.90 |
| `F1` | 11.65 | 1.08 | 2.29 | 13.26 | 1.28 | 3.11 | 8.70 | - |
| `F2` | 18.07 | 0.87 | 2.64 | 19.65 | 1.09 | 3.91 | 10.97 | 3.88 |
| `Q1` | 6.69 | 0.97 | **1.76** | 14.09 | **0.81** | 2.36 | 5.84 | 6.09 |
| `Q2` | 6.69 | **0.95** | 2.38 | 16.57 | 0.91 | 4.57 | 7.75 | 7.21 |
| `S1` | 6.68 | 0.94 | 2.12 | 9.03 | 0.90 | 2.55 | 4.16 | 6.53 |
| `S2` | 6.68 | 0.96 | 3.28 | 10.81 | 0.84 | 4.00 | 4.67 | 6.24 |

`ctrl4` spread: L3 1.175 (VALID, retry; first attempt VOID at 1.93, kept as
[`data/held_l3_attempt1_void.txt`](data/held_l3_attempt1_void.txt)); L2 1.049 (VALID). Raw rows:
[`data/held_l3.txt`](data/held_l3.txt), [`data/held_l2.txt`](data/held_l2.txt).

### Verdicts under the frozen rule (held-out L3)

- **Attempt 1: BUILD-DOMINATES.** `O` = `D2` 0.843 <= 0.95; `P` = `D1` 2.09 > 0.95.
- **Attempt 2: BUILD-DOMINATES, formally.** `O2` = `Q2` 0.946 <= 0.95; `P2` = `Q1` 1.76. The
  oracle side is not evidence of a ceiling here: as stated before the run, the spliced units leave
  only 2,047 codes, the units' own words use nearly all of them, and `Q` doubles 1.2% of rows (6.69
  against 6.61 B per visit). `Q1` and `Q2` make identical visits and differ by noise. The per-block
  L2 cell, with real code space, is the informative one for pair codes: 0.81x.

## What this establishes

1. **Bytes per dependent load is not the quantity a walk sells.** With the map warm, as production
   leaves it, the shipped walk spends 3.95 ns per visit at 7.7 B per visit (L2). Doubling to 19.7 B
   per visit in 8-byte records (`D2`) costs 11.3 ns per visit: emission and record width grow with
   the bytes, so the walk gets slower (1.13x) despite 2.5x fewer dependent loads. The 8-byte format
   alone (`P0`) costs 1.40x (L2) and 2.00x (L3 proxy) on identical visits.
2. **The best format keeps 4-byte edges.** Pair codes inside shipped edges (`Q1`) give the only
   material ceiling in real code space: 0.81x of the walk at 14.1 B per visit, per-visit cost
   5.84 ns against 3.95.
3. **The build cannot pay as a separate pass.** `Q1`'s ceiling is 10.15 ms over 13.53M rows, 0.75
   ns per row; `D2`'s in the L3 proxy is 1.41 ms over 1.77M rows, 0.80 ns per row. On this machine a
   bare independent gather over the same edges costs 0.76-1.2 ns per row, the round's arithmetic
   without interning 2.8-3.0, packed rounds 2.8-3.4, pair interning 4.8-6.1
   ([`data/floor_train.txt`](data/floor_train.txt)). The ceiling sits at the gather floor itself, so
   any separate pass that reads every row's successor, however cheap, at best breaks even. This
   restates O2's result (break-even about 0.6 ns per row) for compact formats and for the L3 proxy:
   a lane-limited chase did not make an extra gather pass affordable.
4. **Where bytes per load can still come from.** Only a producer that already holds `J(J(j))` and
   both words can supply a doubled map without the pass: the construction (`src/open/endpoint.rs`),
   which spells each retained row's word by walking to the next retained row, and the first pass,
   which already knows LF on thin runs. The question this hands on is whether construction can emit
   pair codes for the thin-run residual (two-byte visits) at no more than about 0.75 ns per row of
   extra work, with the code space a block actually has.

## Limits

- One VM with 2 MiB L2: per-block Open maps are L2-resident here and L3-resident on the i9. The L3
  proxy splices blocks, which changes code space (attempt 2 starved) and the dictionary's size. The
  i9's ratio of gather cost to visit cost is unmeasured; a faster clock shortens the compute-bound
  rounds more than the walk's memory latency, which would favour the build somewhat. A 2-6x paid
  deficit is unlikely to close that way, but this is an inference, not a measurement.
- The walk kernel is the research crate's copy of the shipped four-lane walk
  (`iterated-open-contraction/src/open1.rs`), not `src/open/lanes.rs` itself; no RLE1, CRC or
  delivery is charged, equally for all arms.
- Wall clock on a shared VM; L3 held-out has three units only.
