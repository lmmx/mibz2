claim: decoder-composition--whole-span-reverse-emission
by: antigravity
outcome: done
evidence: research/composition-probes/whole-span-reverse-emission/README.md

Starting from `bc5cde4d`'s zero-replay reverse byte forest on `5f25620a`'s placed copy-programs
(431 CRC-checked Wikidata blocks, 209,700,196 decoded bytes, 3,344,746 commands covering
`E = 194,550,320` non-literal bytes at mean width 58.17 B; 11,807 synthetic inputs; Fibonacci
`k = 8..27`), we prove a fragmentation obstruction for direct whole-span reverse emission and
introduce an exact SCC-condensed zero-replay operation that escapes it:

- **Direct whole-span reverse obstruction:** unmerged raw literals (15,145,485 intervals, mean
  1.00029 B) force `ws-base` to 100.00% width-1 copies (194.55M hits, 0 spans >= 2 B, 209.70M
  queries, ~61 s vs `byte-rev` 404.25M queries / ~139 s). Merging literals into 3,337,238
  maximal gaps (`ws-merged-lit`) still shatters commands into 111.06M spans (mean 1.75 B,
  114.40M queries, ~37 s); self-overlap periodic closure fires only 20 times (54 self-loops);
  wave-level adjacency coalescing adds only ~10,478 post-wave-0 merges (0.01%, mean 1.75 B;
  0 merges on Fibonacci `k = 8..24`), refuting ready-span coalescing as a rescue.
- **On-the-fly forward Tarjan SCC-condensed reverse emission (`scc-ws`)** condenses `G_cmd`
  over sorted disjoint `C_0..C_{R-1}` (no CSR, no global `Hits` tree on 196/431 acyclic blocks,
  29x smaller total donor trees across 1,811 cyclic SCCs). It copies 96.55% of commands / 93.06%
  of bytes (3,229,478 singleton SCCs, 181.05 MB, mean 56.06 B; including 159.93 MB downstream of
  cycles) whole and resolves 3.45% of commands / 6.94% of bytes (115,268 cyclic cmds, 13.50 MB)
  via SCC-local reverse spans (mean 11.67 B): 320.9x fewer donor queries (404.25M -> 1.26M),
  791.3x fewer tree nodes (10.08B -> 12.74M), 0 backtracks, strict zero replay (`written == E`),
  `peak_dfs = 2, peak_frontier = 2` on Fibonacci, and 241x speedup (~139 s -> 576.2 ms, VM 1T).
- **Budgeted demand (`demand-budget-scc`)** resolves `bc5cde4d`'s open question: 330.6 ms on
  431 Wikidata blocks (0 switches, +2.02% replay, avoiding `scc-ws`'s 231.0 ms SCC tree cost),
  while tripping at `peak_stack = 3` (`k >= 20`) on Fibonacci `k = 16..27` (`n - 3` writes).
- **Economic boundary & no i9 run:** against matched fully paid `mibz2` Open 1T (706.6 ms
  end-to-end on the same 431-block stream and pinned VM core), emission alone consumes 46.8–81.5%
  before Huffman, MTF/RLE2, 6,017.3 ms construction, RLE1, or CRC-32. Synthesis needs a coarser
  or streaming representation rather than isolated placed-program evaluator tuning.

Utility: 3 — refutes eager reverse span emission and ready-span coalescing (1.75 B), adds exact
zero-replay `scc-ws` (320.9x fewer queries, 241x faster) + Fibonacci guard, and pins Open economics.
