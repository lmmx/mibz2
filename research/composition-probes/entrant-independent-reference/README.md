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

## Concurrent schedules: verdict PASS, 0 discrepancies

All 42 schedules (lanes 2, 4, 8, 16, 32, 64 × strides 1 … 4096) ran on all 431 blocks with every theorem check above passing, including the byte and CRC check of every block from the lanes' own output. Against `entrant.txt` at `9988f73a`:

* **Frozen columns:** cuts, efficiency (6 decimals), wait %, tail %, extra %: **42/42 cells exact**. [compare-table.txt](compare-table.txt), raw [table.tsv](table.tsv) (from the build before the median, wait-slot, tail-slot and called-set additions; the walk and checks are unchanged).
* **Columns the prose does not define**, matched in all 42 cells once interpreted: `probes` = wait episodes (a lane's first failed probe on an open body), `maxW` = longest single wait in rounds, `maxlane` = most bytes one lane emits in one block, `maxstack` = deepest frame stack. `foreign%` = share of reuses of words **longer than 8 bytes** whose body another lane published (not all reuses, not >4, >16 or >32).
* **Second table** (the cell chosen per lane count): rounds, worst and median large-block efficiency, large blocks reaching 90%, equal-reservation bytes (lanes × `maxlane`), cross-lane reuse bytes, wait slots and tail slots: **6/6 cells exact in all nine columns**. [compare-selected.txt](compare-selected.txt), raw [selected.tsv](selected.tsv).

So every number in convergence.md's table and prose (8 × 256: 90.99%, one wait of 4,194 rounds, 153/233 large blocks at 90%, worst 72.08%, 144,559,293 cross-lane bytes, 1,358,248-byte equal reservation; 8 × 64: 95.26%) follows from the stated rules alone, on independently decoded strips.

**Arbitrary exchanges.** My own generator (1–24 strips of width 1–6, random image order so systems have several cycles, words of 0–3 copies of a letter, rejection of any system with an orbit lacking a singleton, one random singleton cut per cycle plus each other singleton with probability 1/3, 1–5 lanes chosen at random per step) checks, besides the invariants above, that **each path's output equals the naive row-by-row walk from its cut to the next** and that paths cover every rank once, and that **the set of called bodies is identical** across three cut choices and interleavings of the same system. 1,000,000 accepted systems, 2,288,393 cycles, 3,000,000 interleavings, 1,139,333 with at least one wait: all pass ([random.txt](random.txt)); 37,037 systems also pass under AddressSanitizer and UBSan ([random-asan.txt](random-asan.txt)).

## Review of the argument

I checked each step of "Why the equal case really is free of contention" against the rules and found no gap given its stated premise (every orbit carries a chosen singleton): U(D) terminates because a full-width walk that always fits returns to D along an orbit seeing only strips of width > 1; a narrower lane inside D may follow all of U(D) since one translation acts on the whole subinterval; the width-w relation is acyclic for the same reason; the flow identity then forces each called body to be opened once and every strip to be issued once; and a wait always points to a strictly wider open frame, so no wait cycle exists. The experiments confirm each consequence separately (issue-once, flow = width at every called strip, closes invariant, called set invariant, no deadlock), on real and arbitrary systems.

Two clarifications for anyone implementing it:

1. **Which letter a row emits.** effect.md says "at every raw vertex y emit a=F[y]". The published counts hold only when a strip of rows emits the letter of the *preceding* text position (its L letter, the vertex's F letter one step back). Reading y as a row and emitting F gives 1,696 extra strips and correct bytes but different counts (attempt 1).
2. **A strip's word is a byte string.** Two adjacent count-zero rows with different quartet letters are one strip in the reference. Splitting them (attempt 4) leaves output exact and changes counts by one.

## What this does not establish

Slots are abstract; this reproduces a model, not a speed. No construction, entropy, memory, synchronisation, page ownership or physical cost is priced here, exactly as convergence.md's scope says. The next step it supports is a *physical* question (can a real issuer produce or bypass the weighted strips during acquisition and keep the 8-lane, stride-256 structure without paying for publication and copies?), which is a separate, priced investigation, not a consequence of this check.

## Reproduce

From the repository root, after building `corpora/wikidata.bz2` from the `bench-data` windows (`python3 bench/wikidata.py build bench/wikidata.json windows/wikidata-20261019 target/release/examples/windows corpora/wikidata.bz2`; this cloud container lacked `lbzip2`, so a shim calling `bzip2 -dc` stood in for that one cross-check; the corpus SHA-256 matched the pin):

    g++ -std=c++20 -O2 -Wall -Wextra -o target/eir research/composition-probes/entrant-independent-reference/ref.cpp
    target/eir corpora/wikidata.bz2 one                 # one-cut counts, ~20 s
    target/eir corpora/wikidata.bz2 table 8             # seven strides at 8 lanes, ~4 min
    target/eir random 1000000 1213                      # arbitrary exchanges
    cd research/composition-probes/entrant-independent-reference && python3 compare.py table.tsv
