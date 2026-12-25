# 0.5.37 §5c sweep on the retuned candidate, registered before data

Claim `release-0-5-37`. `bench-recalibrate-0535-retuned` at `fbc95900` adopted lazy 7/28 over the shipped 8/32 in the unpinned family at 12 threads (`frontier/deltas/2026-12-25-release-0537-sweep-adopts.md`). The retune ships in the same change as this registration, and its merge commit is the new 0.5.37 candidate.

Both the release chain and Deploy Release's verifier require a sweep whose measured commit has the candidate's worker-cost inputs, and the retune changes `src/parallel.rs`. This sweep measures the retuned candidate.

## Run

`bench-recalibrate-0537-retuned` (`.just/bench.just`): `bench-recalibrate-0535-retuned`'s recipe with the shipped trim as the reference, which is what that design means. Only these change:

- **Unpinned at 12 threads:** the reference is lazy 7/28 (`--ref-at mibz2-occ-7-28=12`), and lazy 8/32 is a candidate there, in place of 7/28's candidacy. The 12-thread unpinned run lists 7/28 first, as the shipped trim. The family keeps its 25 cells.
- **Unchanged:** every other cell, arm, corpus, round count, placement, settle, guard, the Holm family at alpha 0.025 per placement, the memory gate, the dispatch family and the memory-controller diagnostic. `tests/recalibrate_arms.rs` names 7/28 as the shipped arm at 12 unpinned.
- The recipe name, output directory and this registration path. The decoder pin is the checkout's own HEAD.

One attempt. An adoption or a VOID family stops the release for an agent; it is recorded, not re-run.

## Prediction, recorded before the data

At 12 threads unpinned, 8/32 comes out about 2% slower than 7/28 on Wikidata x4 and 10% to 16% slower on text, and does not adopt back. Every other count keeps its reference. The likeliest exceptions are the cells that already lean the same way: 7/28 at 8 threads (p 6.3e-03 in the last run, not rejected under Holm) and at 20.
