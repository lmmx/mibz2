# W00 seed: seed-systems lens (SIMD/streaming, memory locality, bzip2 format invariants, stage fusion and representation, speculation and placement)

Status: IN PROGRESS (wave 0, build-free; interim checkpoint 1). Pin: decoder origin/master 10ffe9de12b6.
Role: seeding panel member; picks up to 8 roots from the 47 possible minimal signatures with positive direct budget.
No compile, no corpus rebuild; Python on captures + tools only.

## Inputs read
- synth/README.md, synth/types.md, synth/tools.py, synth/state.json (root list); captures/load.py, blocks.md
- vocab/prices.md (incl. the principal's 24 Dec correction: ~58 ms x1 byte-proportional spelling term, UNKNOWN)
- map/live.md sec 0, 1, 5; map/code.md sec 3-13; map/prices.md sec 0, a, e, f; map/stops-a/b/c spelling, settle,
  output-memory, scheduling, Huffman/MTF, live lessons and open lines
- research/explorations/synth-operation-holes (holes.py semantics, README part 2, links-copy-parse.txt)
- frontier/deltas/2026-12-23-alphabet-dag-literal-contraction.md, 2026-12-24-alphabet-dag-checked.md,
  frontier/atlas/products/2026-12-23-alphabet-dag-and-colex-monotonicity.md
- research/explorations/contended-first-touch/readback/extras.txt (fresh output 5.16 KiB DRAM per 4 KiB page)

## Working picks (being priced; see later checkpoints)
1. Bands+ThinQ->Output: band-level literal contraction fused into wiring (4 B links kept, minted codes),
   then the shipped chase and speller on m' ~ 0.55 m. (alphabet-DAG reopen line, systems constructor)
2. Arena->Induced / Strips->Bands: two-block interleaved branch-free elimination (L224 untested rescue) -
   ceiling check says likely below the bar (mispredict pool ~11.8 ms x1 across induction).
3. others under evaluation

## Pruned at seed (bound below the bar or STOP repeated), derivations to be written in full
- spelling LONG two-stream / branch-free dispatch: controllable control flow <= 6.3-7.1 ms x1 (L257) < 10.58
- fused seal+wire + AVX2 aa-collecting wire: <= 4.4 (wiring-internal, psi-closure-decay-2) + ~1-2.6 (D5) < 10.58
- propagation-blocked (L2-partitioned) chase: memory-held lane state 0.4-0.7 ns/hop (L275) vs ~1 ns/hop total
- Plan-side direct spelling into the destination: constraint (a) of code.md sec 10 (segment offsets unknown)
- CRC from per-word summaries: serial combine 14.7 ns (L124); whole CRC 10.1 < bar
- first-touch provisioning family; THP for scratch (dTLB walks 1-2% of cycles, page-layer delta)
- Huffman+MTF software-pipelined fusion: produces run records (live hold #3940 forbids a second producer)
  and the IPC bound gives 4.5-12.4 ms (center ~7) before spills (L182)
- x4 identical-stream dedup: REJECTED as a benchmark artefact (x4 = x1 four times), not a mechanism

## Evidence classes
PROVED: none yet. PRICED: see derivations (to be completed). UNKNOWN: the spelling decomposition (cost map
72.8 ms proper vs PMU LONG-visit 14.5-14.8 ms), the chase price (42.6 table vs ~29.2 derived).

## Resume
Recompute capture statistics with the snippets in the final checkpoint (python3 from /home/user/mibz2,
sys.path to synth/ and captures/).
