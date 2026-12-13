claim: decoder-composition--thick-span-disclosure-complete-decode
by: antigravity
outcome: done
evidence: research/composition-probes/thick-span-disclosure-complete-decode/README.md

Fully paid `#![forbid(unsafe_code)]` integration of thick-span disclosure (`7f0f274b` /
`aa2eacc9`) into the complete bzip2 BWT decode against shipped `origin/master` `Open`
across 431 pinned Wikidata blocks (233 large Open blocks = 209,697,662 BWT rows) yields
two scoped obstructions under frozen `PROTOCOL.md` (`2a7752174`): **`NO-A6B-WIN`** at
`LIMIT = 16` and **`EXTERIOR-OBSTRUCTION`** across `LIMIT ∈ {4, 1, 0}`.

Exactness and guards: 431/431 byte-exact BWT + CRC32 across all 12 arms; 431/431
band-for-band identity against matched `Open` at `LIMIT ∈ {16, 4, 1}`; exact `aa2eacc9`
count replication (`LIMIT=16`: 755,021 strips, 816,102 bands, 865,946 joins, 1,052,153
products, 4 feedback strips, 3,241,934/8,299,426 ref calls/probes; `LIMIT=0`: 15,141,385
strips, 15,886,785 joins, 19,387,720 products, 79 feedback strips); exhaustive `n<=8`
binary guards (69 valid BWTs, 293 cycle refusals), `n=5`/shift-100 feedback witnesses,
and 4-letter `ladder` (`m=20->100`: `191->4,462` joins). Periodic all-`'A'` (`n=500`)
blocks trigger `InternalCycle` (`f==l`) and require self-loop handling or fallback.

2-vCPU Xeon VM medians (233 large blocks, 5 interleaved repeats, shared `S0` 128.25 ms;
`Open-16` `A6b` 128.03 ms, `C+E` 417.50 ms, `C+E+R` 451.49 ms, spread 1.051, 1.07 MiB):
`TS-Ref-16` `A6b` 556.85 ms (4.35x) / `C+E` 870.93 ms (2.09x, 16.1 MiB); `TS-Linked-16`
(linked F/L, `2R` queries, sparse reset, bucket sort) 279.75 ms (2.19x); rescue
`TS-Fast-16` (16B vertices, trim-reused join 1, radix `table()` sort, memoized spelling)
250.27 ms (1.95x) / `C+E` 550.41 ms (1.32x, spread 1.043, 16.5 MiB); compact `TS-BTree-16`
(2.70 MiB) 751.26 ms (5.87x). `TS-Fast-16` `Elim/Loop` alone (153.55 ms, 177.3 ns/join)
is 2.51x slower than `Open-16` `Elim/Loop` (61.23 ms, 22.9 ns/step). At `LIMIT ∈ {4,1,0}`,
`TS-Linked` loses to `Open-16` (2.22x, 3.94x, 6.47x–9.95x `C+E`) and matched `Open-L`;
`LIMIT=0` eliminates `outq`/`A6c`/`edges`/`lanes` but moves work into 30.28M queries
(1,785 ms `A6b`) and defers into 19.39M-rule SLP expansion (780.5 ms memo / 2,110 ms DFS).

Unexpanded interface: Pass 1 (`A6a`, 72.7 ms) remains mandatory for `f = first[c]+offset`.
At `LIMIT=16`, the 100%-live SLP (1.05M rules, 17.5% shared) spells 11.24 MB distinct
(48 KiB/blk) for 183.13 MB output (16.29x band reuse, 174.1 B/rule), leaving 78% of full
decode untouched. No i9 run is warranted; batched disclosure needs `Sort+Elim < 80 ms` at
~1 MiB scratch plus exterior-walk cuts.
Utility: 2 — prices thick-span disclosure across four thresholds and bounds batched work.
Sensed: 7f0f274b reported join counts without coordinates, directory, sorting or exterior.
Incidents: none.
