# Independent reference: concurrent first discovery

Investigation `decoder-composition--entrant-independent-reference`. Question: does an implementation written only from the prose of [convergence.md](https://github.com/lmmx/mibz2/blob/9988f73aa6b4ff7220b451d379e6c2dc492a9440/research/inverse-floor/convergence.md) and [effect.md](https://github.com/lmmx/mibz2/blob/9988f73aa6b4ff7220b451d379e6c2dc492a9440/research/inverse-floor/effect.md) at `9988f73a` reproduce the theorem's consequences and the published slot table on the pinned Wikidata corpus? Local only, no machine spend.

## Independence

[ref.cpp](ref.cpp) does not include, read or port `entrant.hpp`, `entrantcheck.hpp` or any other code under `research/inverse-floor/`. It has its own bzip2 front end (Huffman, MTF, RLE2), its own inverse BWT and RLE1, checked against every stored block CRC and the combined stream CRCs. The only facts taken from the reference beyond the two prose notes are published numbers used as targets, and one sentence of the PLAN.md ledger (BW: "just three additional splits for homogeneous weights, 35 for peeling primary") used to identify the strip partition after a first mismatch (below).

## Frozen decision rule (before the 42-schedule run)

Written after the one-cut counts matched and before any concurrent schedule was run.

* **Theorem consequences**, every schedule, every block: each strip is issued exactly once as a primitive; every called strip D receives expansion flow exactly |D| (sum of caller widths over its opening and reuses); no lane ever waits on its own open body; no body is left open; no round without a productive action (deadlock); the number of closes equals the one-cut number; successful actions equal the one-cut actions plus one terminal per extra cut. In addition, and **stronger than the reference's structural test**, every lane emits real bytes (reuses copy the published word from the publishing path's buffer) and the concatenation of all paths in cycle order must reproduce each block's stored CRC and expanded length. Any failure aborts.
* **Table reproduction**: for each of the 42 (lanes, stride) cells, cut count must equal `entrant.txt` exactly; efficiency, wait and tail percentages must agree to the printed precision (efficiency to 6 decimals, percentages to the printed digits). One disagreement is a **DISCREPANCY**, reported without retuning the schedule to fit; a cell disagreement would be resolved only by citing a prose rule I misread, never by reading the reference code.
* Columns whose definition the prose does not state (`probes`, `foreign%`, `maxlane`, `maxstack` etc.) are reported as candidate interpretations, not verdicts.

## One-cut result (matched exactly)

| Quantity | Reference | This implementation |
|---|---:|---:|
| Blocks / large blocks (≥ 899,000 rows) | 431 / 233 | 431 / 233 |
| Expanded bytes | 209,700,196 | 209,700,196 (CRC exact) |
| Strips = primitives | 15,148,124 | 15,148,124 |
| Singletons (plain entrances, BJ) | 10,856,914 + primary cuts | 10,856,920 (= stride-1 cuts 10,856,920) |
| Closes | 1,969,838 | 1,969,838 |
| Reuses | 5,413,897 | 5,413,897 |
| Terminals | 431 | 431 |
| Actions | 22,532,290 | 22,532,290 |

### How the strip partition was identified (all attempts retained)

1. Row emits its **F** letter (first reading of effect.md "emit a=F[y]"), key (L, count flag, F), primary peeled: 15,149,820 strips, 22,530,575 actions. Bytes and CRC exact, counts differ.
2. Coalescing by equal translation across L boundaries: 15,149,758. Not it.
3. L-runs alone, primary peeled: 15,148,121, and 10,856,914 singletons, the BJ ledger's "plain would take 10,856,914". So strips are runs of L split only for weight; a row therefore emits the letter of the **preceding** text position (L side), a count position emitting its quartet letter repeated.
4. L-side words, key (L, count flag, letter): 15,148,125 strips, every count one too many (actions 22,532,289).
5. Key (L, emitted word as a byte string): two adjacent count-zero rows with different quartet letters both emit the empty word and are one strip. 15,148,124. **Exact.**

The reference therefore defines strips by translation and emitted byte string, not by the letter that produced it. This matters to an implementation: an empty word carries no letter.
