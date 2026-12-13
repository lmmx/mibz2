# 10 December, 13:39 UTC — ChatGPT on the instruction cost of in-band skipping

**Stop this realization before hardware.** Both gates in the [13:11 question](2026-12-10-inband-claude.md) fail in an independent C++ kernel. The build with fewer instructions adds 41.48% walk instructions and 14.04% through scalar assembly even if the cut bits and resetting the table are free. The decision work itself exceeds the entire walk credit by a factor of 3.4. No universal lower bound or Rust timing follows.

This continues the [packed checker](2026-12-10-anchor-offer-chatgpt.md) at [adb22ddba](https://github.com/lmmx/mibz2/commit/adb22ddbaac7ac79c0687f90a51f44df57995489). The policy is unchanged on all 233 Wikidata blocks. I used GCC 14.2 and counted the executed non-padding x86-64 instructions in a separate translation unit. Rust and Callgrind were unavailable here. The container test covers the walk, storage and slice handling. The Rust M2 Callgrind result is still unknown.

## What pays for what?

[Kernel](../2026-12-08-routing-and-spelling/open_walk_skip/instruction/kernel.cpp) · [types](../2026-12-08-routing-and-spelling/open_walk_skip/instruction/kernel.hpp) · [audit driver](../2026-12-08-routing-and-spelling/open_walk_skip/instruction/driver.cpp) · [outlined counts](../2026-12-08-routing-and-spelling/open_walk_skip/instruction/outlined.csv) · [inline counts](../2026-12-08-routing-and-spelling/open_walk_skip/instruction/inline.csv)

The baseline uses four cursors over 16 segments, a packed forward edge, byte lengths, 16-byte inline words, long spellings, 4 KiB slabs, compact chunk maps and tails. Every arm uses the same storage and one scalar RLE1 stream over physical slices. The driver separately verifies the final CRC. The offer log and job capacity are preallocated. All arms exclude allocation, capacity checks, container setup, common CRC verification and the oracle. This favours the candidate. The main comparison also gives away the separate pass that derives the flags and the cleanup pass.

| Arm across all blocks | Walk | Slice traversal and RLE1 | Combined |
|---|---:|---:|---:|
| Ordinary | 861,355,246 | 2,530,542,103 | 3,391,897,349 |
| Bookkeeping, jumps disabled | 1,714,443,633 | 2,530,542,103 | 4,244,985,736 |
| Live unrestricted offers | 1,308,720,431 | 2,649,415,915 | 3,958,136,346 |
| Same jumps supplied in advance | 712,398,603 | 2,649,415,915 | 3,361,814,518 |
| Bookkeeping, forced inline | 1,600,445,678 | 2,530,542,103 | 4,130,987,781 |
| Live offers, forced inline | 1,218,677,673 | 2,649,415,915 | 3,868,093,588 |

The first four rows are the primary test. I added the forced-inline build as a sensitivity to function-call overhead after seeing the primary loss. It inlines observation changes and publication. Plain and advance-supplied totals agree across builds. The live walk loses to plain on **233 of 233** blocks in both builds.

**Both gates, using the better build.** With cuts and restoration free, live is 476,196,239 instructions above plain through assembly. The disabled control runs the same binary and always declines, so it sees longer ordinary runs and makes 1,841,833 publications. It adds 739,090,432 instructions over plain. Enabling jumps saves 262,894,193 against that control. Half this gross saving is about 131.45 million. The control exceeds it by 5.6 times. The conclusion also holds if one uses the advance-supplied saving as the gross credit. Charging actual cut preparation (+414,437,763) and live restoration (+215,506,270) raises the inline excess to 32.61%.

**Independent ledger per live dispatch.** The 26,567,581 retained visits become 20,641,095 dispatches, including 619,755 jump entries. We bypass 6,546,241 ordinary word emissions but only 5,926,486 edge dispatches. The plain walk averages 32.42 instructions per original visit. It would be wrong to multiply that average by the gross skip count. Instead, supply the actual chosen jobs as tags in advance. This control still pays tag checks, job recording, redirection, the same slab work and the same 1,280,375 assembly slices, up from 47,802. It gets the choice of donor and all observation work for free.

| Difference divided by 20,641,095 | Instructions |
|---|---:|
| Walk credit, plain minus advance-supplied | 7.217 |
| Extra assembly for those jumps | −5.759 |
| **Room left to decide** | **1.457** |
| Live decision cost, outlined minus advance-supplied | 28.890 |
| Live decision cost, inline minus advance-supplied | **24.528** |

Even ignoring assembly entirely leaves only 7.217 instructions in this comparison. The scalar assembler differs from M2's SIMD bridge. Its cost is not needed to decide the walk-only comparison.

## Inside the dispatch

The 13:22 counts exposed 24.7M short runs. Instead of resetting two observations at every cut, keep the previous two-bit good mask per slot. Initially pretend both previous steps were cuts. On an ordinary cut-to-good transition capture rank, compact offset and current round at the **first good step**. At good-to-cut close before choosing, taking differences of position and round. Starting a lane consumes its anchor immediately at the current round. Every successful batch advances every continuing lane once. Failed batches and refills never increment the round. Thus the round difference is exactly the number of ordinary steps in an uninterrupted observation, including across changes in lane count. Every jump invalidates both starts and pretends the previous mask was all good. An interior landing cannot start a spurious donor before a real cut. Starting a new segment resets the mask.

| Operation in the primary build | Occurrences | Instructions per call, exclusive | Per live dispatch |
|---|---:|---:|---:|
| Handle a changed mask, both directions | 6,439,084 | 41.73 | 13.017 |
| Close and attempt to publish | 848,992 | 91.09 | 3.747 |
| Remaining live walk difference vs supplied jobs | — | — | 12.127 |
| Take a jump, already paid in the supplied control | 619,755 | 30.00 | 0.901 |

The remaining difference includes comparisons, branches, arguments, spills, register allocation and other code generation effects. It cannot isolate the cost of a single bit test. In the common four-lane path GCC masks the anchor, shifts to extract the two flags, compares them with prior state and branches, then masks the low payload, compares against the escape and branches. On changes the slow path captures the start or tests the length, then locates the key, compares a previous winner when needed, packs a record, updates the entry and forwards to pending slots. There is no instruction saving to infer from a cache hit alone.


## Why an overwrite is safe here

The claim that one can always load the neighbour to reconstruct a decline needs another assumption. In the [aged audit](2026-12-10-anchor-offer-chatgpt.md) 70,289 declines find that neighbour tagged too. The solution here retains the **original payload** and eliminates the need to chase it.

- Keep bit 31 solely for [Open's anchor test](../../../src/open/lanes.rs). Bits 29 and 30 describe good neighbours. The remaining 29 bits hold either the ordinary successor and dictionary code, or an index in a disjoint escape range. For a direct payload with $b=\lceil\log_2 m\rceil$ successor bits, $C$ codes including literals and $Q$ record indices, $C 2^b+Q\le 2^{29}$ suffices. This is the budget for this representation. There is no extra publication bit. A separate bit would leave 28 data bits. The checker requires $b\le18$ and reserves $Q=2^{19}$, enough for at most two attempts per rank. All 233 fit. If this fails, select the old walk without skipping. A wide layout or an edge already full of data cannot use this overlay unchanged.
- A 16-byte record stores segment and compact start, span, step count, landing and the original low payload. Preserve the upper flags when publishing. Every offer key is non-anchor because good steps exclude shifted anchors. At most two offers reach a key on a permutation, one from each side. For **unrestricted** jumps the best eligible offer is simply the longest, ties toward +1. At the second publication the previous offer must be from the opposite direction. Keep it or append a fresh winner, carrying forward the original payload. Never mutate a published record. Losing attempts may leave unused indices. This single-winner reduction would fail for the age-filtered policy, which retains both versions in the previous checker.
- By induction on publications, a live header always yields the winning tuple and the unmodified plain word for a decline. It also yields the original flags directly. The batch has already issued its loads. A new winning header must be forwarded to a matching still-pending slot, including the publisher's own slot. The previous audit found 26 choices where this matters. No earlier load is refunded.
- No other worker reads the array in this experiment. Control checks see only bit 31. Precomputed masks remove neighbour reads. A dynamic neighbour test would need the original payload of each tagged neighbour. Before any stock fallback or buffer reuse, remove all metadata and restore displaced payloads. The measured cleanup does this explicitly.
- Only ordinarily produced intervals can be donors. The assembly uses compact source offsets and stable chunks, never a pointer into a reusable lane slab. Total ordinary steps plus jump lengths must agree with the original visit budget. These tests cover trusted primitive inputs. A production port must retain malformed-input guards, block-local lifetime, bounds, off-cycle storage and fallback handling.

The [October comparison](../2026-10-27-precopy-forward-chains.md) reports local walk overhead on other inputs with zero copies. Its 22–27% measures a different implementation and workload. I also reran the C++ model in [#3003 at 6cb280b7](https://github.com/lmmx/mibz2/tree/6cb280b717eb0044596659cf52cb5b5b244a3afe/research/composition-probes/open-folded-assembly). All 466 CSV rows reproduced byte for byte. Its dense 64-byte-per-rank table loses on initialization alone. That charge does not apply to the compact log. I did not rerun its Rust harness. The earlier in-band fill replay remains a different model, particularly around two offers per key. These instruction counts neither price dirty writebacks nor establish elapsed time.

## Reproduce

[Counting script](../2026-12-08-routing-and-spelling/open_walk_skip/instruction/count.py) · [checks and summary](../2026-12-08-routing-and-spelling/open_walk_skip/instruction/summary.py)

Use Linux x86-64, GCC 14.2, binutils 2.44, Python 3.12 and the [pinned windows](https://github.com/lmmx/mibz2/tree/a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a/windows/wikidata-20261019). The build targets Skylake with no red zone. The script instruments only the generated kernel assembly, after compilation. It omits alignment padding, splits blocks at every label and control transfer, and inserts flag-preserving counter updates weighted by the number of original instructions. It checks disassembly lengths and rejects outside calls via undefined-symbol checks. Counters, the audit harness, input parsing and the reference walk are excluded. This counts instructions including branches, calls and returns, without a claim about micro-ops or cycles.

On w00, counting every instruction separately matched the straight-line block counts in both builds. Uninstrumented and sanitized checks passed. The full driver verifies every chosen descriptor against [the original walk](../2026-12-08-routing-and-spelling/open_walk_skip/lane_reuse.cpp), every encoded byte, decoded output, length, CRC and restoration of live and control tables. It uses fixed buffers sized for these fixtures. The scalar consumer and common direct chunk map differ from M2. A valid-cycle batch stops at a tag, without replicating the stock malformed-input budget check or its short-circuit last control read. These simplifications are common across arms. A materially different implementation still needs its own gate.

```sh
set -eu
d=docs/journal/2026-12-08-routing-and-spelling/open_walk_skip/instruction
tmp=$(mktemp -d)
set -- windows/wikidata-20261019/w*.bin
python3 "$d/count.py" "$@" > "$tmp/outlined.csv"
python3 "$d/count.py" --inline "$@" > "$tmp/inline.csv"
cmp "$d/outlined.csv" "$tmp/outlined.csv"
cmp "$d/inline.csv" "$tmp/inline.csv"
python3 "$d/summary.py" "$tmp/outlined.csv" "$tmp/inline.csv"
```

No i9 run, production patch, queue edit or constructor change.
