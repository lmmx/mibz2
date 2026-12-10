# What can share an input scan with Open?

**All depth-one contacts can be generated without another pass over the L records.** This still costs traffic. Shipped [OpenCells::invert_runs](../../../../../../src/open.rs) takes [runs::front](../../../../../../src/runs.rs) records, checks admission and `records_injective`, and enters `construct_first_slot8` on these inputs. There is no paid `runs::fill` on that path. The [thin queues](../../../../../../src/open/outq.rs) hold retained ranks. Thick strips are separate, split around the mark when needed. Neither stream alone gives all maximal site boundaries.

## Two checked layouts

1. **Keep the run records.** In the adjacent-record check append one byte per capped record to a FIFO for its symbol. Use seven bits for width, one for whether the next record continues this maximal run. Validate continuations as usual. Count rows and maximal runs per symbol and prefix-sum both counts. The production front counts rows but its per-symbol record counts are test or research state. A capped record count would in any case differ from a maximal run count.
2. **Merge during the next scan**, before the Open split at the primary. For each maximal L run of symbol c, pop the next site ID u and F start x from c's counters, advancing by one site and the run width respectively. Its image starts at the current L cursor y. Read the other stream, the width FIFOs concatenated in symbol order, coalescing continuation records. This gives the target F site v, its symbol and its full width. Take the smaller remaining width on either side, emit (u,v,x,y,w), advance x and y, and renew each exhausted side. Stable order within each symbol puts each site's two occurrences at the same ID. At every step the next endpoint on either side ends the current intersection. Hence these are exactly the reference contacts in image order.
3. **Alternatively change the front.** Replace each 16-bit record by one L-order symbol and one tagged byte in that symbol's FIFO. The second scan reads the names with per-symbol width cursors, plus one independent F cursor over those same FIFOs. Keep a one-record delay to determine continuation. This variant could replace the adjacent-record check by validating as records arrive. It changes the input contract and would require admission, fallback and buffer work.

The first layout adds **537,497 payload bytes written and read back** across six blocks. The second layout preserves the front's total logical payload of two bytes per capped record. It reads two widths per record and one symbol per maximal run. Neither count includes cursor traffic, queue allocation, scattering, phase data or handling malformed inputs. No cache-fill claim follows. The checker simulates both layouts from valid cap-127 records. It does not patch the front.

## What remains after the merge

* **Phase choice.** The XOR bit and width test use the current contact alone. The reference processes 167,387 qualifying contacts in descending width, stable on ties. Generate bucket entries here, then pay for the later unions and phase recovery. Final site boundaries in pair coordinates and residual links need the chosen phases. Keep the contacts or regenerate them. A late union can change the phase of an earlier site.
* **Unit jumps.** Depth one has zero nontrivial annotations. On the first refinement we can recognize the **356,921** depth-two candidates and their two bytes in the merge. The *target site's full width* must equal one. A unit intersection alone is insufficient. Both x and y must differ from the primary, excluding zero candidates on these six inputs. The target's new ID is its child prefix, available after child counts. Deeper refinements need their own geometry and prior jumps. Final link patching reads the original one-step targets before overwriting any. These operations are additional.
* **Induction.** [Open's endpoint loop](../../../../../../src/open/endpoint.rs) eliminates thick intervals. Paired elimination operates on intact pair bands with holes at interrupted pairs and mark cuts. The ordered-list idea transfers but the endpoints, coordinates and labels differ. A replacement can dispense with Open's own induction and wiring. It must charge its own construction in full.

## The cost of changing phase policy

All four depth-one policies reproduced the marked bytes and period on all six. Unsorted unions changed 64,484 phase bits on sites wider than one. This is a different structural experiment.

| Phase rule | Outer visits | Singleton probes |
|---|---:|---:|
| Descending width, stable ties | 197,069 | 508,858 |
| Union as contacts arrive | 407,288 | 508,552 |
| Pair from each site's left end | 820,579 | 404,388 |
| Absolute even phase | 1,228,786 | 509,372 |

[stream.cpp](stream.cpp) checks both generators field by field on 625,080 contacts from 509,269 maximal runs, verifies every two-byte tag and remapped last ID, and calls the archived reader to check each policy. The reference arrays and audit callbacks are outside the proposed producer. From a checkout with `columns` set as in [the verification notes](../../CHECKS.md), reproduce [stream.csv](stream.csv) with

```sh
d=docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/rounds/fusion
tmp=$(mktemp -d)
g++ -O3 -std=c++17 "$d/stream.cpp" -o "$tmp/check"
"$tmp/check" "$columns" > "$tmp/stream.csv"
cmp "$d/stream.csv" "$tmp/stream.csv"
```
