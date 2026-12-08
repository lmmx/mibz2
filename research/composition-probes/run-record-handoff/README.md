# run-record-handoff (decoder-composition lead 0, transfer II-T2)

**Verdict: STOP before any build.** Handing the run builder finished `(rank, width)` records in place of RUNA/RUNB symbols removes symbol-buffer bytes and per-digit run-builder steps, but its producer cannot be paid for. On real Wikidata blocks the root LUT already packs RUN digits together with literals, so any producer that sums a RUN streak as one unit splits those packed lookups and raises scanner dispatch steps by 1.9% to 22.1%. On the consumer side, lead 6a's i9 oracle gave the whole run shape for free and still found no resolved saving (1.88 ms, ratio 0.9765 [0.9441, 1.0101]; the width arithmetic alone 0.52 ms [-1.42, 2.45]). No i9 run is queued, because no prototype earned one.

## Question (as claimed)

On Wikidata, how many RUN-digit symbol-buffer bytes and per-digit run-builder steps would a scanner that hands the run builder finished `(rank, width)` records remove? What does producing those records cost the scanner? And does any paid producer stay inside the i9 oracle ceiling that lead 6a measured for a supplied run shape?

The transfer it tests is the brief's II-T2. Within one selector group, RUNA and RUNB form a two-word prefix code (decoding delay 0; spin-arb/word-algebra `library/laws/acow6-elementary-sets-and-decoding-delay.md`). A streak's bijective value composes as an affine map on the run accumulator, so the scanner could emit one record per run. II-T1, the broadword streak parse that would produce those records, is a separate investigation held elsewhere (`decoder-composition--run-streak-swar-parse`). This record gives that investigation's census numbers only because II-T2's first check asks for them. It builds no T1 parser.

## Method

`census/` is a standalone bzip2 reader with no mibz2 code. It parses every block of the pinned corpus (`wikidata.bz2`, SHA-256 `82f65ace…9915`, rebuilt from the `bench-data` windows by `bench/wikidata.py build`): selectors, tables, every symbol and its selector group. It counts RUN digits, streaks, code-length classes and selector-boundary crossings. It also emulates the shipped root-LUT dispatch (`src/huff.rs` `fill_lut`/`fill_triples`: up to three whole codes of at most 10 bits per lookup; pairs when `2*min_len <= 10`, triples when `3*min_len <= 10`; never symbol 256 or EOB in a packed entry; greedy within each span of one table). It then counts dispatch steps under three streak-collapsing producers:

- **B.** A streak that starts a step in an equal-length table is taken in one broadword step. Everything else keeps the LUT.
- **C.** As B, but packed entries also stop before every RUN digit in equal-length tables, so every such streak becomes one step.
- **D.** Every streak in every table is one step. This is the ceiling for the whole streak-collapsing family, at any per-step cost.

The emulation reproduces the earlier censuses: 24,979,299 symbols, 9,830,783 RUN digits and 4,291,219 runs (binding census, 5 November), and 2.09 symbols per lookup (rle2-bitmap-huff-scanner found 2.08). It is a count, not a timing. All 431 distinct blocks are counted: Wikidata ×4 repeats them four times, and no rule was fitted to them.

Run it with `cargo run --release --manifest-path census/Cargo.toml -- wikidata.bz2`, which takes about 1.3 s. The output is `census.txt`.

## Results (Wikidata ×1; ×4 is four times each count)

| quantity | value |
|---|---|
| RUN digits; streaks; digits per streak | 9,830,783 (39.4% of symbols); 4,291,219; 2.29 |
| streaks of one digit | 48.8% (two: 18.6%, three: 14.1%) |
| RUN digits in groups whose RUNA/RUNB codes have equal / off-by-one / other lengths | 34.7% / 45.0% / 20.3% (the (2,2) pair alone 33.9%) |
| streaks crossing a selector-group boundary | 2.59% (the table changes in 45,075 of them) |
| emulated root lookups; pure-RUN; mixed RUN+literal | 11,937,878; 1,434,416 (12.0%); 4,236,111 (35.5%) |
| lookups touching a streak | 1.32 a streak |
| dispatch steps, producer B / C / D vs the shipped LUT | +1.87% / +7.84% / +22.11% |
| RUN-digit `u16` symbol-buffer bytes per block, median / max | 69,020 / 143,740 (all symbols 86,619 / 199,770 entries) |

**What a record handoff would remove downstream.** ×4: 39.3M `u16` RUN entries (78.6 MB written and re-read, plus 39.3 MB of byte staging in the 1 KiB chunk), and 22.2M per-digit run-builder steps (digits past each streak's first). Per block that is at most 144 KB, which fits in the i9's 256 KB L2. The pool's excess DRAM over the stream decoder is about 0.93 MB per block (2.62 against 1.01 GB per decode, pooltrace). Even if every one of these bytes went to DRAM in both directions, it would explain under a tenth of that excess. The buffer is not the residency term that lead 0 is chasing.

**What producing records costs the scanner.** Nothing is removed there. The LUT already delivers a streak in 1.32 lookups, mostly inside lookups that also carry literals. Summing a streak as one unit has to end those packed entries at the streak boundary. Even with every streak free (D), dispatch steps rise by 22%. The weakest form (B) still rises by 1.9%, about +2.8 summed core-ms at the pool's measured 1.5 ns per symbol (149.7 core-ms for Huffman reading), and that is before the broadword step's own instructions and its RUN/non-RUN branch (8.58M transitions in symbol order on ×1; the tagged-entry V1 in rle2-bitmap-huff-scanner lost to about 55% mispredicts on a branch of this kind).

**The consumer-side ceiling.** Lead 6a (mtf-rle2-handoff-split, i9, 12 paired rounds, pin c82a03f2) supplied exactly this shape for free: per literal, `nn << 8 | width`, with the RUN tokens skipped (`SCa0s`). It saved 1.88 ms against the AVX2 front (ratio 0.9765 [0.9441, 1.0101], SHAPE-UNRESOLVED). The width arithmetic alone saved 0.52 ms [-1.42, 2.45], and the token read 1.36 ms [-1.01, 3.73]. A paid producer keeps less than that ceiling and adds the dispatch cost above. So T2 cannot close a measurable part of the 16 ms gap.

## Decision

The decision rule was stated after the census, so it is fitted, not predicted. A prototype earns a build only if (a) its producer removes scanner dispatch steps rather than adding them, and (b) the downstream saving it can at most realise, 6a's resolved ceiling, exceeds the producer's cost. Condition (a) fails for every streak-collapsing producer, including the free ceiling D. Condition (b) has no resolved ceiling to pay from. **STOP**, scoped to scanner-produced run records on the K≤3 root LUT at its current packing.

## What stays open (not run)

- A producer that keeps the LUT's packing and derives widths from the entries it already emits. That is the AVX2 front's existing bitmap-and-width step, which costs 0.52 ms unresolved on the i9. Nothing is left to remove there.
- II-T1's own question, belonging to its holder: equal-length tables hold only 34.7% of RUN digits, and 48.8% of streaks are a single digit. The census above is the input its first check asks for.
- Lead 0's DRAM term: the symbol buffer is too small to explain it. Look at what else a whole-block worker keeps resident (lead 0 b/c).
