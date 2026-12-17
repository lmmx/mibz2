# x4 dig, lens 4: the output program

Owner-directed dig (run 20261217T204856Z-ac351a), lens `output-program`: change what Open
construction *emits* (the program a block hands to the deferred-tour finish), not the writer.
Goal: ideas that cut total in-API core-ms on Wikidata x4 (838,800,784 B, full-buffer Rust
`decode_parallel` direct route) by 10% or more. Baseline v0.5.33 (`3271d52f`; its `src/` is
identical to the #3630 pin `c85b6d2c`, so the #3630 driver and arm-Q staging are reused).

Research only: staged copies under the session scratchpad, no `src/` edit, no i9 or queue spend.

## Pins and host

- Base: tag `v0.5.33` = `3271d52f660922c0d5d08856b407fa67e069f665`.
- Corpus: `corpora/wikidata.bz2` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, x4 = 838,800,784 B.
- Host: 4-vCPU Intel Xeon VM (same class as #3630/#3636), rustc 1.99.1.
- Builds: default `cargo build --release` and JCC-32B
  (`-Cllvm-args=-x86-align-branch-boundary=32 -Cllvm-args=-x86-align-branch=fused+jcc+jmp`).

## What the program is (read before the ideas)

Per Open block, construction emits: `edges[0..m]` (each retained row: `code << bits | next`),
a dictionary (`inline16` 16-byte slots, `lens`, `spelling` for LONG words), and bands. Capture
(`Program::record`) chases the links in 96 lanes into a u16 page tape (2 B per retained row).
The finish (`Program::emit`) spells the tape into the block's destination interval and folds the
tile CRC. In induction, every band gets its own dictionary code unless its word is empty
(literal) or a LONG word hits the 1024-entry hash (`out_scratch_flat.rs:556-680`).

Instruction attribution (callgrind, JCC-32B, x1, W=1, 2.95 G Ir;
[callgrind-q-x1-w1-jcc.txt](callgrind-q-x1-w1-jcc.txt)): construct 40.9% (induction/endpoint
22.9%, first pass 13.8%, wiring 3.6%), capture 9.5% (chase 7.8%), finish 18.7% (spell 15.0%,
CRC 3.5%), front (MTF/RLE2) 14.3%, Huffman 11.5%, candidates 2.7%. Page provisioning is kernel
time and absent from Ir (17% of VM core-ms in the #3636 ledger).

## Round 1: mechanisms (written before any timing)

Best case = core-ms removed if the mechanism's own cost were zero, as a share of in-API
core-ms (VM, W=4, about 1,800 core-ms; 10% = about 180). Shares from the #3636 ledger and
the Ir split above.

| # | mechanism (what construction emits instead) | cost removed | best case |
|---|---|---|---:|
| M1 | Capture emits a *pre-spelled* tape for everything except LONG words (literal bytes and short words written as bytes while chasing; LONG as a side list of (offset, code)); finish = span memcpy interleaved with LONG copies | spell's per-code unpack/mask/lookup loop over 99.4 M non-LONG codes; 2 B/code tape for literals | 8-10% (spell+CRC is ~21%; the memcpy floor stays) |
| M2 | M1 restricted to literals: byte tape for literal runs, u16 only for words | spell's literal groups and 87 MB of tape traffic | 5-7% |
| M3 | Capture packs two consecutive 7-bit literals into one u16 code in a reserved range | half the literal tape entries and spell iterations | 3-4% |
| M4 | Construction precomputes each dictionary word's CRC; the finish combines LONG word CRCs (x^(8 len) shift) instead of reading back 81% of output for CRC | CRC read-back of 682 MB | 0-1% (6.83 M combines cost about what they save) |
| M5 | Induction dedups *short* words (today every band gets a fresh inline16 slot), shrinking the dictionary the speller indexes | dictionary footprint / spell cache misses; inline16 pushes | 1-4% (depends on dictionary size: census needed) |
| M6 | Literal bands (empty node word) skip `bands.push` and are wired straight from the node | band records for literal bands | 1-2% |
| M7 | Renumber dictionary codes by frequency (hot codes dense) | spell lookup locality | <=2% |
| M8 | INLINE = 32 slots (LONG threshold 33 B) | 1.87 M memcpy calls (LONG 17..32 B) | ~2% |
| M9 | LONG occurrences carry (offset, len) in the tape (u32 entry) instead of a code | two dependent dictionary loads per LONG | ~1% |
| M10 | No capture: the program keeps the links and the finish chases and spells in one pass (fused 4-lane forward walk at finish) | tape write+read (212 MB x2), the page bookkeeping; capture is ~9% | 5-9% minus the walk's own spelling inefficiency |
| M11 | Literal-pair pointer jumping during wiring (digram codes) | half the literal chase steps | ~0 net: each fused pair costs one random read, the same as the chase step it removes; recorded STOP family (bwt-digram-return-map, Open^2) |
| M12 | Zero-length edited codes and RLE1 edits emitted differently | 0.015% of codes | ~0 |
| M13 | Fold the whole CRC into construction + capture (literal/short bytes CRC'd while pre-spelled in M1, LONG by M4 combination) so the finish never reads dst | CRC (~4%) | 2-4% on top of M1 |
| M14 | Merge programs per worker (one finish per worker run of blocks) | per-program setup (932 programs) | <0.5% |

Ranking by best case: M1 (+M13), M10, M2, M5, M3, M8, M7, M6, M9, M4, M11, M12, M14.

All spell-side emission ideas (M1, M2, M3, M5, M7, M8, M9, M13) share one ceiling: a finish
whose spelling is free. So the first oracle is **OD: spelling free** (the finish copies the
block's exact stashed bytes instead of spelling), with the CRC kept (OD1) or also stashed
(OD2). M10's ceiling is **OB: capture free** (the chase's page tape stashed and supplied).

## Round 1: oracle ceilings (measured)

One binary per build serves every oracle arm and the control (XDIG_ARM at run time; identical
code layout across arms). Every process, control included, first runs one untimed stashing
decode; the timed call follows. Byte-exact against `mibz2::decode` for every arm
(`xdig verify`, x4, W=4, 0 oracle misses) and malformed-input parity in production mode.
VM, W=4, fresh process per sample, arm order rotated per round. In-API core-ms = process
user+sys delta around the one call.

Oracles:
- **OD1 spelling free**: the finish copies the block's stashed exact bytes into its interval
  32 KiB at a time and folds the tile CRC while hot (as `emit` does). The copy reads the stash
  from DRAM, which real spelling (dictionary in L1/L2) does not, so OD1 slightly understates
  the ceiling.
- **OD2 spelling and CRC free**: one copy, stashed CRC.
- **OC CRC free**: normal spelling, stashed CRC.
- **OB capture free**: the chase is replaced by copying the stashed linear u16 tape into the
  scratch pages (the tape copy is still paid).

First pass (n=7, `raw/oracle-r1.jsonl`; OD1 there folded the CRC after the whole copy, cold, so
it was replaced): OD2 0.877 def / 0.880 JCC, OB 0.981 / 0.924.

Second pass (n=9, `raw/oracle-r1b.jsonl`, [table](raw/oracle-r1b.md)), CPU ratio vs Q
(geometric mean of per-round ratios, [min, max]), wins:

| oracle | default | JCC-32B |
|---|---|---|
| OD1 spelling free | 0.9104 [0.875, 0.967] 9/9 | 0.9366 [0.904, 1.017] 8/9 |
| OD2 spelling + CRC free | 0.8991 [0.819, 0.976] 9/9 | 0.8839 [0.712, 1.058] 8/9 |
| OC CRC free | 0.9814 [0.904, 1.137] 6/9 | 0.9954 [0.846, 1.153] 5/9 |
| OB capture free | 0.9536 [0.847, 1.102] 7/9 | 0.9375 [0.757, 1.020] 7/9 |

Control medians: def 1618 core-ms / 411.7 ms API; JCC 1861 core-ms / 470.4 ms API (host drift
between the two passes is large; only paired ratios are read).

Reading so far (**superseded** by the correction below: these OD/OJ passes carried a `rep movsb` kernel-time artifact): every spelling-format idea (M1, M2, M3, M5, M7, M8, M9) is bounded by OD1,
6-9%; the CRC alone is worth 0-2%, so M4/M13 die on the ceiling as well as on arithmetic
(6.83 M dependent x^(8 len) combines cost about the 56 ms of LONG CRC they would replace).
The capture (M10's whole prize) is worth 5-6%, and the direct-spelling-at-capture variant
already exists as #3604's `qearly` (qearly/qbase CPU 1.0042 on the i9: no gain). Line-level
Ir puts induction's band/dictionary emission (`out_scratch_flat.rs` 544-690 plus
`scan_long_word_flags`) at about 3% of all Ir; elimination dominates induction.
A larger third pass (n=11, joint oracle OJ: no chase, no tape, no spelling, stashed CRC) is
running to bound the whole program path.

### Correction: the oracle copy itself inflated kernel time (glibc `rep movsb`)

Every OD/OJ pass showed user time falling and **sys rising by about 90-120 core-ms**, at W=4
and also at W=1 ([raw/oracle-w1.md](raw/oracle-w1.md): Q sys 267, OD1 351, OJ 368), so it is
not fault concurrency. The oracle copies with `copy_from_slice` -> glibc memcpy -> `rep movsb`
(ERMS) for these sizes, writing freshly demand-zero pages. Rerunning with
`GLIBC_TUNABLES=glibc.cpu.x86_rep_movsb_threshold=4294967295:glibc.cpu.x86_non_temporal_threshold=4294967295`
(applied to every arm, control included; production Q unchanged: its copies are small)
removes the rise (W=1: Q sys 270, OD1 249; OD1 0.8665 [0.812, 0.906] 4/4,
[raw/oracle-w1-norep.jsonl](raw/oracle-w1-norep.jsonl)).

Corrected ceilings, W=4, n=9 each build, no `rep movsb`
([raw/oracle-r1d-norep.md](raw/oracle-r1d-norep.md)):

| oracle | default | JCC-32B |
|---|---|---|
| OD1 spelling free (tile CRC kept) | **0.8563** [0.772, 1.013] 8/9 | **0.8407** [0.774, 0.882] 9/9 |
| OD2 spelling + CRC free | 0.8540 [0.769, 1.019] 7/9 | 0.8200 [0.744, 0.914] 9/9 |
| OB capture (chase) free | 0.9166 [0.824, 1.075] 7/9 | 0.8930 [0.727, 0.997] 9/9 |
| OJ whole program path free (no chase, no tape, no spelling, stashed CRC; one copy) | **0.7334** [0.659, 0.860] 9/9 | **0.7225** [0.597, 0.884] 9/9 |

Controls: def 1716 core-ms / 431.9 ms API, JCC 1633 / 420.7. So the spelling-side prize is
14-16% (not 6-9%), the capture 8-11%, the CRC 0-4% (noisy), and the whole program path
27-28%: about 450 core-ms of the 1,630-1,720. The superadditivity (OJ > OB + OD2 by 2-5%) is
the u16 tape's own traffic (212 MB written by capture, read back cold by the finish).

Side observation for the provisioning lens: a destination written by `rep movsb` costs about
+0.4 us per demand-zero fault in kernel time on this guest. Production writes destinations
with 16-byte vector stores and does not pay it.

Census note: 35-47% of the 1,724 x4 finishes run on a different worker from the one that
planned the block; mean plan-to-finish delay 0.43-0.65 ms (about one block's plan time),
so the tape is not L2-hot at the finish whichever worker takes it (`affinity-census` patch).

## Round 2: M1, the best survivor (pre-spelled non-LONG spans), paid

Ceiling first. **OL** (M1's finish with its capture side free: stashed pre-spelled non-LONG
spans, real LONG copies from the program's dictionary, tile CRC hot; no `rep movsb`; n=9,
[raw/oracle-r2-ol.md](raw/oracle-r2-ol.md)): default **0.8750** [0.772, 0.958] 9/9, JCC-32B
**0.9120** [0.857, 1.035] 8/9 (same-run OD1: 0.8502, 0.8779). So M1 had 9-12.5% to spend on its
capture side.

Prototype `m1post` (stage.py patch; production path, safe Rust, `#![forbid(unsafe_code)]`
kept): right after the chase, while the u16 tape is hot in the planner, `Program::prespell`
spells every non-LONG code into `pre_bytes` with the speller's own 16-byte stores and records
`(non-LONG bytes before it, code)` for each LONG word; the finish (`emit_spans`) copies each
span, then the LONG word, folding the tile CRC every 32 KiB. All set-up charged (buffer growth
to `len + 64` once per recycled Program; the list). Fallback: any bound failure leaves
`pre_ok = false` and the untouched tape takes the stock `emit`. Exact: `xdig verify` x4 at W=4
and W=1, both builds, malformed-input parity; `cargo test --release --lib open::out_tail_tour
placed::` 30/30; 932/932 programs took the span finish.

Paid result, W=4, n=9, no tunables ([raw/m1post-w4.md](raw/m1post-w4.md)):

| build | Q core-ms | M1 core-ms | CPU ratio | wins | API ratio |
|---|---:|---:|---|---:|---|
| default | 1670.9 | 1709.7 | **1.0595** [0.935, 1.199] | 1/9 | 1.0695 |
| JCC-32B | 1646.7 | 1742.9 | **1.0424** [0.969, 1.168] | 3/9 | 1.0409 |

**Killed by**: the per-code spelling work is invariant to where it writes. Thread-wall timers
(`diag` patch, JCC, W=1, 3 runs): Q's finish 557-607 ms; M1's prespell 220-224 ms plus span
finish 354-370 ms = 574-594 ms. The finish lost exactly what the planner gained (220 ms,
about 2.2 ns per non-LONG code, 13% of W=1 CPU), and the extra 157 MB pre-spelled copy and
the LONG list cost the rest. Writing to an L2-hot buffer instead of the fresh destination does
not make the 16-code mask loop cheaper: its cost is instructions and mispredictions
(variable non-literal count per group; LONG versus short is 35/65 and unpredictable), not
destination stores.

So the spelling prize (OD1 14-16%) is per-code work, and only fewer codes can take it. That
is the round-3 question: can construction emit fewer codes per output byte, cheaply?

## Round 3: from the conservation surprise to the one variant that could hide the work

Round 2's surprise is that the work is *conserved*: 220 ms of non-LONG spelling moved from the
finish to the planner unchanged (and #3604's `qearly`, spelling from the walk straight into
the destination, tied qbase). The whole program path (OJ: chase, u16 tape, spelling, CRC) is
about 450 core-ms over 106.27 M codes, about **4.2 ns per code** here (chase about 1.5 ns;
spelling about 2.2 ns per non-LONG code at W=1).

Two levers could still take that prize: fewer codes, or doing the spelling where it is free.

**Fewer codes, settled by measured bounds (no prototype):**
1. Coarsening that keeps the bytes in new dictionary words: its extreme is one word per span
   between LONGs (13.7 M codes instead of 106 M), which is OL's finish. But those span words
   are unique text, so building them is spelling the output: the 220 ms reappears in
   construction (round 2 measured exactly that).
2. Merging literals into short codes makes spelling dearer: literal groups are the speller's
   bulk path (29% of groups are all-literal); the per-code cost sits on the 19.6 M non-literal
   iterations (unpredictable LONG/short branch, dependent `widths[w]` load). Digram/Open^2
   coarsening is a recorded STOP family on dictionary growth.
3. Fewer retained rows is the LIMIT/residual-elimination family: LIMIT 1 -> 0 cost about 33 ns
   of elimination per removed code (dead-ends row 139), eight times what a code costs
   downstream. To reach 10% (about 165 core-ms) about 39 M codes (37%) would have to vanish at
   no construction cost.

**Spelling where it might be free: M1 inside the chase (`m1chase`, paid).** The OL ceiling was
re-measured at n=11 because the n=9 JCC pass looked low: **0.8456** [0.766, 0.913] 11/11 default,
**0.8534** [0.700, 0.903] 11/11 JCC ([raw/oracle-r3-ol.md](raw/oracle-r3-ol.md); same-run OB
0.9252 / 0.9493). So M1's finish side is worth about 15% if its capture side were free. The
only place it could be nearly free is inside the chase, if the spelling's ALU work overlapped
the eight lanes' link-load latency. `m1chase` (see [m1chase.py](m1chase.py)) copies the
8-lane chase (same unchecked link loads, same B5 precondition; flush and finish in safe Rust)
and, at each lane's 32-code flush, pre-spells the quantum into its segment's 4 KiB record pages
(`[u16 nbytes][u8 nlong][bytes][nlong x (u16 offset, u16 code)]`); no u16 tape is written. The
finish walks segments in cycle order and copies spans and LONG words with the tile CRC.
Overflow refuses the program (capture `None`, the existing rebuild-from-runs path). Exact:
`xdig verify` x4 at W=4 and W=1, both builds; malformed-input parity;
`cargo test --release --lib open::out_tail_tour placed::` 30/30; 932/932 programs took it.

Paid result, W=4, n=11 ([raw/m1chase-w4.md](raw/m1chase-w4.md)):

| build | Q core-ms | MC core-ms | CPU ratio | wins | API ratio |
|---|---:|---:|---|---:|---|
| default | 1705.4 | 1901.0 | **1.0953** [0.995, 1.228] | 1/11 | 1.0979 |
| JCC-32B | 1706.9 | 1755.0 | **1.0206** [0.850, 1.200] | 4/11 | 1.0245 |

**Killed by** ([raw/diag-w1-jcc.txt](raw/diag-w1-jcc.txt), thread-wall timers, JCC, W=1, 3
runs, host noisy): Q capture 126-159 ms + finish 600-722 ms; MC capture 332-396 ms (+206-237 ms:
the whole 220 ms of spelling, no overlap with the link loads) + finish 468-526 ms; M1-post
capture 119-124 + prespell 223-225 + finish 367-385 ms. The chase hides none of the spelling,
and the per-quantum records (3.3 M records, each with its own small copies and parsing) make
MC's finish 100-140 ms dearer than M1-post's flat spans.

So every placement of the spelling measured (finish: Q; planner pass: M1-post; chase flush:
MC; walk into the destination: #3604 qearly) costs the same per code within noise or more.
No mechanism in this lens is left with a ceiling at or above 10% that the measurements have not
already priced.

## Summary for ranking

Corpus Wikidata x4 (838,800,784 B), baseline v0.5.33 `3271d52f`, 4-vCPU VM, W=4, paired
fresh-process rounds, CPU = in-API user+sys. Ratios are geometric means of per-round ratios
against Q in the same run (< 1 is a saving).

| idea | measured ceiling (default / JCC-32B) | paid result (default / JCC-32B) | killed by | what could still be wrong | i9 test it would deserve |
|---|---|---|---|---|---|
| Whole program path free (chase + tape + spelling + CRC), oracle OJ | **26.7% / 27.8%** (0.7334 / 0.7225, 9/9 each) | a bound, not a mechanism | — | the stash copy reads L3 (504 MB L3 on this guest), slightly understating | none |
| Spelling free, oracle OD1 (bounds M1, M2, M3, M5, M7, M8, M9) | **14.4% / 15.9%** (0.8563 / 0.8407) | — | — | first two passes were depressed by a `rep movsb` kernel-time artifact (corrected, see above) | — |
| **M1-post**: planner pre-spells non-LONG codes from the hot tape; finish = span + LONG copies | OL (finish side, capture side free): **15.4% / 14.7%** (n=11, 11/11 each) | **+6.0% / +4.2% CPU** (1.0595, 1/9; 1.0424, 3/9); API +7.0% / +4.1% | per-code spelling is conserved: prespell 220-225 ms = the finish's saving (W=1 timers), plus re-copying 157 MB and the LONG list | nothing found; W=1 is a wash, W=4 adds traffic | none |
| **M1-chase**: pre-spelling at the chase's 32-code flush, record pages, no u16 tape | same OL bound | **+9.5% / +2.1% CPU** (1.0953, 1/11; 1.0206, 4/11); API +9.8% / +2.5% | the chase hides none of the spelling (+206-237 ms at W=1); records cost +100-140 ms at the finish over flat spans | a fused SIMD flush (compress-store literals, no per-record parsing) could trim the finish penalty, never the 220 ms | none |
| M10, no capture (chase and spell at finish); #3604 `qearly` | OB capture free: **7.5-8.3% / 5.1-10.7%** (two passes) | not prototyped; i9 qearly/qbase CPU 1.0042 | the chase is the transcription; dropping the tape leaves the walk | — | none |
| M4/M13 CRC by per-word CRC combination | OC: 0.7% / 4.5% (n=11, noisy); OD2 − OD1 0-4% | not prototyped | 6.83 M dependent x^(8 len) combines cost about the 56 ms of LONG CRC they replace | — | none |
| Tape traffic (finish on the planning worker while the tape is hot) | OJ − (OB + OD2) about 2-5% | not prototyped | below 10% | affinity census only (35-47% cross-worker finishes) | none |

Untested ideas, ranked by best case (all below 10% on measured ceilings or bounds):
1. Fused SIMD in-chase flush (byte compress-store of literals, words appended, no records):
   bounded by MC's lost 220 ms, so at most the OL-to-MC gap minus 220 ms: about 0-3%.
2. Finish on the planning worker while the tape is L2-hot: <= 2-5% (OJ superadditivity).
3. LONG codes in their own code range (classification from the code bits, no `widths` load
   on the branch): <= 2%.
4. INLINE = 32 slots (1.87 M fewer LONG memcpy calls): <= 2%.
5. No zero-fill of the tape scratch in `Program::record` (`scratch.resize`, about 244 KB per
   program; 1.7% of Ir at x1, mostly `rep stosb`): <= 1%.
6. Short-word dedup in induction, frequency-ordered codes, per-worker program merging,
   RLE1 edit encoding: <= 1-2% each.

**Lens verdict: no output-program mechanism reaches 10%.** The program path is worth about
27% of in-API core-ms, but it is a per-code transcription cost (about 4.2 ns a code over
106 M codes) that every representation and placement measured conserves (finish, planner
pass, chase flush, and #3604's direct walk). Only fewer codes would cut it, and every measured
route to fewer codes costs more per code in construction than a code costs downstream.

**Side finding for the provisioning lens:** writing a fresh demand-zero destination with glibc
`rep movsb` costs about +0.4 us per fault in kernel time on this guest (+90-120 core-ms at x4,
at W=1 and W=4 alike); production's 16-byte vector stores do not pay it. Any copy-based arm
(lent buffers, caller-owned outputs, oracles) should control for it
(`GLIBC_TUNABLES=glibc.cpu.x86_rep_movsb_threshold=4294967295`).

Reproduce: `python3 stage.py 3271d52f DEST [m1post] [m1chase] [diag] [affinity-census]`;
build `--example xdig` default and JCC-32B; `XDIG_ARM=Q|OD1|OD2|OB|OC|OJ|OL|M1|MC xdig
verify|bench corpora/wikidata.bz2 4 4`; `run.py` (rotated interleaved fresh-process rounds);
`analyse.py`. Oracle runs used the `GLIBC_TUNABLES` above on every arm; prototype runs used
none.
