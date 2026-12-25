# 0.5.37 §5c sweep on the second retuned candidate, registered before data

Claim `release-0-5-37`. `bench-recalibrate-0537-retuned` at `6ea9d4e0` adopted lazy 6/24 over the shipped 7/28 in the pinned family at 10 threads (`frontier/deltas/2026-12-25-release-0537-second-sweep-adopts.md`). The retune ships in the same change as this registration, and its merge commit is the new 0.5.37 candidate.

The release chain refuses a sweep that adopted anything, and Deploy Release's verifier refuses one measured before a change to `src/parallel.rs` that is more than the recorded trim constants. This retune changes one such constant, and also the tests and comments in that file that state its value. This sweep measures the retuned candidate.

## Run

`bench-recalibrate-0537-r3` (`.just/bench.just`): `bench-recalibrate-0537-retuned`'s recipe with the shipped trim as the reference, which is what that design means. Only these change:

- **Pinned at 10 threads:** the reference is lazy 6/24 (`--ref-at mibz2-occ-6-24=8,10`), and lazy 7/28 is a candidate there, in place of 6/24's candidacy. The run lists 6/24 first, as the shipped trim. The family keeps its 14 cells.
- **Unchanged:** every other cell, arm, corpus, round count, placement, settle, guard, the Holm family at alpha 0.025 per placement, the memory gate, the dispatch family and the memory-controller diagnostic. `tests/recalibrate_arms.rs` names 6/24 as the shipped arm at 10 pinned.
- The recipe name, output directory and this registration path. The decoder pin is the checkout's own HEAD.

One attempt. An adoption or a VOID family stops the release for an agent; it is recorded, not re-run.

## Prediction, recorded before the data

At 10 threads pinned, 7/28 comes out level with 6/24 on Wikidata x4 (within 0.6%) and 6% to 10% slower on text, and does not adopt back. Every other count keeps its reference. Two cells could still adopt, because their true ratios look close to the rule's edge:

- **4/16 at 6 pinned threads.** It was 3.4% to 4.5% faster on Wikidata x4 in all seven sweeps since 21 December, and was refused each time for a loss on random (at most 0.8%), on text (at most 4.4%) or both.
- **7/28 at 8, 16 and 20 unpinned threads.** Text is 9% to 14% faster, but Wikidata x4 has not resolved under Holm.
