# Writer brief: why fewer link updates became more instructions

**Status: ready for editorial review; do not publish.** Prepared 10 December 2026 against master `cae52bc5cc3cff0d8d35d90b2b90c19ef5249499` and the evidence-only PR 2982 at `9c9259e4358d438842986d40ea7f66b99f84111a`. This is a standalone brief, not a blog draft, adoption proposal or new benchmark. Budget: one bounded source/coverage assessment, no measurements or implementation.

## The question and the reader finding

**Question:** If an algorithm provably avoids intermediate link writes, why can its compiled constructor execute more instructions and stores?

**Proposed title:** *Count the packed words, then count the machine code.*

**Opening answer:** Open's constructor edits two linked orders while building the words needed to reconstruct a bzip2 block. A direct replacement removes an unnecessary intermediate list state. That saves stores attributed to link setters, yet the actual constructor compiled with Rust 1.99.1 executes more total instructions and stores. The lesson is a concrete separation between logical edits, packed-word memory operations and whole-function generated work—not a claim that the simpler algorithm runs slower.

Reader: a systems programmer who understands linked lists and compiler optimization, but need not know interval-exchange induction. Explain a node as a surviving interval with a width and an output-word handle. “Tie” means equal widths; “Narrow” is the compact link representation, not a type of corpus.

This is strongest as an explanatory discovery: the full cost ledger reverses the local ranking, while exact output survives. A bare report that one optimization failed belongs in the notebook. If review cannot retain the positive explanation below, keep this as a notebook brief rather than promoting the STOP itself to blog news.

## A worked example the writer can use

At an adjacent proper tie, let the source order end in `u ↔ y ↔ x ↔ 0`, where `0` is the sentinel. The algorithm retains x and retires y. Its source-order result is `u ↔ x ↔ 0`.

```text
Initial source order             Final source order
u  <-->  y  <-->  x  <-->  0      u  <-->  x  <-->  0
         retired

Changed source fields: u.next := x; x.prev := u
Already final: x.next = 0; sentinel.prev = x
```

This is the source-side link part only. The real step also forms the same joined word before editing links, updates x's word handle, and removes y from the image order. Widths and scalar join order are unchanged. Do not caption the two arrows as the entire cost of a tie.

Now enlarge one node-side word. Narrow packs two 16-bit links in one 32-bit word. Updating one half conceptually preserves the other:

```text
word = [ next: 16 bits | prev: 16 bits ]
set_next(to): word = (word & 0xFFFF) | (to << 16)
```

Two logical field assignments can address one packed word; several helper calls can reload and rewrite it. Conversely, an explicit final assignment can coalesce fields. This establishes why “link setters” and “machine stores” are different quantities. It does **not** establish that every source setter compiles to one executed load/store, or that the compiler must preserve all intermediate states.

The final panel should show the observed ledger, not speculative assembly. Source-attributed link stores fall by 2,521,975. Total executed stores rise by 1,099,550. Therefore stores outside the link-setter attribution rise by 3,621,525 overall. The subtraction is an accounting identity, not a diagnosis of spills.

Suggested figure: three vertically stacked panels at phone width—list edit, packed word, full constructor ledger—with “logical state”, “representation”, and “executed code” as labels. Keep the geometric diagram conceptual; put the measured counts in a separate table. Never draw an arrow labelled “spills” as the established explanation.

## The evidence ledger

All pinned counts below cover one pass over twelve SHA-256-checked Wikidata windows: 431 blocks, of which 233 use the actual Open constructor. The remaining tiny blocks take the unchanged fallback. Callgrind toggles collection on the actual root `induced_with`, not a standalone miniature tie loop.

| Quantity, pinned Rust 1.99.1 | Baseline | Direct replacement | Finding |
|---|---:|---:|---|
| Executed instructions | 667,564,371 | 683,452,957 | +2.380% |
| Executed loads | 123,817,607 | 121,451,297 | −1.911% |
| Executed stores | 85,216,562 | 86,316,112 | +1.290% |
| Source-attributed link-setter stores | 25,050,583 | 22,528,608 | −2,521,975 |
| Source-attributed line-zero stores | 13,525,456 | 19,217,988 | Unattributed generated code increases |

The earlier exploratory Rust 1.97 run reported constructor instructions −5.54%, loads −12.25%, stores −5.39%. Keep that historical result and its pin visible, but do not subtract counts across those two studies as a clean isolated compiler experiment: their source/build/driver context differs. The pinned comparison independently demonstrates the reversal of the proposed saving; it does not identify every compiler transformation causing it.

Two independently built pinned executable pairs agree on the sign. Dictionary-specific helper self costs are identical. Shared helpers, library lines and line-zero code cannot be cleanly assigned to elimination or dictionary from the profiles. “Line zero” does not mean “stack spills”.

A separate twelve-pair shared-host elapsed diagnostic gives whole `induced_with` ratio 1.0549, 95% interval [0.9333, 1.1924]. Elimination plus arena growth gives 1.0511 [0.9312, 1.1864]. Every reported phase interval includes parity. These are boundary-instrumented, single-thread VM diagnostics; instrumentation itself can alter inlining/register allocation. No time gain or loss is resolved.

## What it establishes, and what it leaves open

- **Established:** for this pinned build/input/route, fewer link-setter stores coexist with more whole-constructor instructions and stores. The preservation argument has independent retained-arrow/word, byte/CRC, mutation/fuzz and Miri evidence. The frozen lower-work screen says STOP; production was restored to baseline and no conditional i9 run was queued.
- **Not established:** native slowdown, DRAM traffic reduction or growth, i9/parallel behavior, universal behavior of Rust 1.99.1, a compiler regression, or that direct replacement is intrinsically bad. Callgrind memory references and simulated cache misses are not physical PMU counters.
- **Open mechanism:** which generated operations account for the net cost, and whether explicit packed assignments or strict-phase range splicing improve it without increasing other work. These are separate experiments, not prerequisites satisfied by the failed tie rewrite. Do not present their mathematical bounds as measured speedups.

## Evidence to read in order

1. [Pinned validation, exact contract, counts, phase intervals and disposition](https://github.com/lmmx/mibz2/blob/9c9259e4358d438842986d40ea7f66b99f84111a/research/endpoint-direct-tie/README.md). Primary record for every numerical assertion above; PR 2982 was open at assessment.
2. [Raw full-debug baseline profile](https://github.com/lmmx/mibz2/blob/9c9259e4358d438842986d40ea7f66b99f84111a/research/endpoint-direct-tie/results/base-full.callgrind.gz), [candidate profile](https://github.com/lmmx/mibz2/blob/9c9259e4358d438842986d40ea7f66b99f84111a/research/endpoint-direct-tie/results/candidate-full.callgrind.gz), and [reproduction/summary script](https://github.com/lmmx/mibz2/blob/9c9259e4358d438842986d40ea7f66b99f84111a/research/endpoint-direct-tie/summarize.py).
3. [Original exploratory report, including the unpinned 1.97 scope](https://github.com/lmmx/mibz2/blob/cae52bc5cc3cff0d8d35d90b2b90c19ef5249499/docs/journal/2026-12-08-exchange/2026-12-10-endpoint-tie-claude.md) and [preserved patch](https://github.com/lmmx/mibz2/blob/cae52bc5cc3cff0d8d35d90b2b90c19ef5249499/docs/journal/2026-12-08-routing-and-spelling/endpoint_tie_replace/direct_tie_replacement.patch).
4. [Packed-word schedules and alias cases](https://github.com/lmmx/mibz2/blob/cae52bc5cc3cff0d8d35d90b2b90c19ef5249499/docs/journal/2026-12-08-exchange/2026-12-10-endpoint-packed-chatgpt.md), with its linked finite checker/results. Mathematical/reference material for a possible closing paragraph, not a production result.
5. [Round guide's independent pinned readback](https://github.com/lmmx/mibz2/blob/cae52bc5cc3cff0d8d35d90b2b90c19ef5249499/docs/journal/2026-12-08-exchange/round-map.md). Use to navigate; source numbers from item 1.

## Coverage and collision check

Assessed dated posts and technical companions, all 22 blog cards, filename-discovered drafts/outlines/briefs, the live open-PR list, and relevant research claims/holds on 10 December. Blog tree: `e9a587d0550dea87f66769411687df48e40dfb84`.

- [Stages built to fit together](https://lmmx.github.io/mibz2/blog/2026-11-27-stages-built-to-fit-together/), §4, already explains the earlier endpoint layout and bounds-check removal; §6 explains register spills for wider emission lanes. It does not tell the December direct-replacement result or the source-store/whole-constructor inversion. Link back, recap the constructor, then keep this narrower question separate. The earlier inline-15 experimental layout must not be relabelled the current shipped layout.
- [Stop zeroing the buffer](https://lmmx.github.io/mibz2/blog/2026-11-28-stop-zeroing-the-buffer-direct-decode/) discusses Rust 1.99.1 API dispatch and removed memory passes. Its finding is different; citing the compiler version is not coverage of this result.
- PR 2982 and its `endpoint-direct-tie` claim own validation and the exact STOP. They are primary sources, not competing editorial work; this brief changes none of their files or verdicts. The separate packed-tie investigation is implementation/research, not authority to claim a new successful optimization.
- No matching compiler-write-cost blog card or draft was found. This is a pinned semantic assessment, not a perpetual novelty certificate. Recheck the corpus, open drafts and PR 2982 before a writer starts.

## Suggested shape and review questions

Open with the contradiction and unresolved timing; explain one tie using the diagram; separate the three counting units; present the complete pinned ledger; then state the frozen STOP and the distinct next questions. This should be a short focused explainer, not a chronology of journal exchanges or a survey of all compiler failures.

Review should test: Can the reader explain why fewer source updates need not lower whole-function work? Does the article accidentally assert spills as the cause? Does it imply +2.38% runtime? Does it mix the historical 1.97 total with the pinned total? Are pending research and unchanged production unmistakable? Internal claim IDs, PR numbers, hashes and source provenance belong in evidence links/notes, not the eventual public narrative. Publication requires a later instruction; this brief remains for review.
