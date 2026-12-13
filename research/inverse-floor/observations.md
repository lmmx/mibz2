# Every local spelling, still no order

CP h · [Actual-bit interventions](separation.md) · [Why entire gap spellings can survive rewiring](extents.md) · [Checked counts](viewproof.txt)

On **175 of 233 large blocks**, even the following facts together cannot determine the output. All are allowed to be freely available.

* Every invariant in the [probe study](separation.md), including all checksums, exact headers, primary, entropy symbol locations and widths, every run boundary and width in L, and every nonsingleton run's label.
* At each original start rank of a literal gap or named region in the island representation, its exact length, classification, raw string and expansion actions. Even its internal sequence of thick flags in this 175-block conclusion. All start ranks, all pool, command and count cursor lengths.
* At **every rotation rank** the next **257** steps, including raw letters, thick status, count status, expanded length and, if nonempty, emitted value. Steps may wrap. The annotations are those of the real finite parse, read cyclically. No mark is included in this local view.

This is a lower certificate on the actual pin with a very generous grant. For each of these blocks there is a **legal** alternative compressed body with the very same facts. Across these examples the median number of different output byte positions in one block is **782,531**. All block lengths agree. We need not turn the views into a separate object in a decoder. The point of granting all of them is to locate the ambiguity which survives even a very large amount of local acquisition.

## Local views under joint changes

Let f be the old successor on ranks, g the successor after the activated switches and A the one-step annotation. The step at the predecessor of an altered link keeps its raw value by stable sort and its thick bit because both incoming targets are singleton runs. The seam conditions in [the construction](separation.md) preserve the actual finite expansion at each step. The verifier also checks A rank by rank. For each x, either g(x) = f(x), or those two possible next ranks begin identical k-step A-strings under f. For **all** x the first k+1 annotations under f and g thus agree. Induct on the length, using the inductive hypothesis at g(x) to replace its shorter new future with its old one, then the pair equality to move to f(x). This works across any number of changed links. Checking equality only on an isolated unchanged stretch would miss that issue.

Additionally require the same complete remaining literal spelling up to the next named region or end at both entrances, as in [the right-tail argument](extents.md). Thus the **whole** atom spelling survives at every original start, even beyond the common view. This does not assert that every old interior rank is visited from the same old start.

## Strength and limits

Use the [same independent 32-byte request and probe definitions](separation.md) across the whole file. Each row is its **own** separated family. Within a row no two changes can touch one contiguous 32-byte file probe. Each change is tested alone. The means include all small blocks, with no charged alternatives there. The wire is the canonical island program. Its first-use dictionary, instruction order and addresses matter.

| Annotated steps | Tried | Valid | Large blocks | Mean probes for output | Mean probes for wire |
|---:|---:|---:|---:|---:|---:|
| 17 | 1,938 | 1,885 | 233 | 7.358458 | 7.646998 |
| 17 plus all internal flags | same | 1,883 | 233 | 7.350367 | 7.639265 |
| 129 plus all internal flags | 515 | 501 | 209 | 1.871011 | 1.867049 |
| 257 plus all internal flags | 354 | 341 | 175 | 1.242830 | 1.200261 |

These are certified lower bounds rounded to six decimals. **Do not sum the rows.** Failing to find a witness with this search does not certify uniqueness. In particular the low means for the long grants carry little evidence for an expensive lookup *after* receiving all those facts. They do certify a missing choice. One procedure per block with shared answers needs very few probes for this restricted family.

An extra stringent replay initially failed. In block 93 group 9 the 20-step literal starting at rank 21,502 has a flag change at offset 17. There are two changes there in total and four in block 103 group 10, all at offsets at least 17 within literal gaps. This flag tests membership of one step's incoming target in a long L run. Short thick stretches inside a literal gap can move without ever making a named region. Both atoms at each affected start are explicitly checked to be literal. No raw letters, count decisions, lengths, emitted values or required local views differed. The second row removes even these cases.

## Replay

From this directory, with the original pin and the committed [probe histogram](probefreq.tsv.gz) for denominators.

    ./viewgrid.sh 3
    ./viewproof.sh
    python3 -B viewproof.py

The first, optional, regenerates the [16](viewgrid16.tsv.gz), [128](viewgrid128.tsv.gz) and [256](viewgrid256.tsv.gz) search tables including misses. The second needs C++20 and libbz2 and replays the actual coded alternatives, every marked lap, CRC and output. It also checks the relation between the two successor maps on **every** rank, both k-step futures at every activated pair, all starts and every complete spelling. See [verification](viewproof.cpp), [per-alternative counts](viewproof.tsv.gz) and [exception log](viewproof.log). Only the third line is required for reductions from committed results. There is no timing conclusion.
