# 0.5.35 §5c sweep on the retuned candidate, registered before data

Claim `release-0-5-35`. `bench-recalibrate-0535` at 7dd82f53 (the candidate be447b48's worker-cost inputs) adopted lazy 6/24 over the shipped 8/32 in the unpinned family at 10 threads (`frontier/deltas/2026-12-22-release-0535-sweep-adopts.md`). The retune shipped in #3873 (C6 review: no objection), so master `b100254e` is the 0.5.35 candidate.

Both the release chain (`release_chain.sweep_evidence`) and Deploy Release's verifier (`release_preflight._check_recalibration_5c`) require a sweep whose measured commit has the candidate's worker-cost inputs, and #3873 changed `src/parallel.rs` beyond the trim constants their exemption covers. This sweep measures the retuned candidate.

## Run

`bench-recalibrate-0535-retuned` (`.just/bench.just`): `bench-recalibrate-0535`'s recipe (registration `2026-12-21-recalibration-0535-registration.md`, 0.5.34's frozen design) with the shipped trim as the reference, which is what that design means. Only these change:

- **Unpinned at 10 threads:** the reference is lazy 6/24 (`--ref-at mibz2-occ-6-24=6,10`), and lazy 8/32 is a candidate there (`--cand mibz2-occ-8-32 --judge-at mibz2-occ-8-32=10`), in place of 6/24's candidacy. The 10-thread unpinned run lists 6/24 first, as the shipped trim, and its memory-controller spec takes 6/24 as the reference with 7/28, 8/32 and 9/36 beside it.
- **Unchanged:** every other cell, arm, corpus, round count, placement, settle, guard, the Holm family at alpha 0.025 per placement, the memory gate and the dispatch family. 8/32 stays the reference at 8, 12, 16 and 20 threads unpinned. `tests/recalibrate_arms.rs` already names 6/24 as the shipped arm at 10 unpinned (#3873).
- The recipe name, output directory and this registration path. The decoder pin is the checkout's own HEAD; its input digest is recorded, not frozen in advance.

## Prediction, recorded before the data

The same machine measured 6/24 at 0.9841 [0.9795, 0.9888] of 8/32's wall at 10 threads unpinned, on the same decoder. Here 8/32 should come out about 1.6% slower than 6/24 and not adopt. Every other family should repeat the 7dd82f53 run's "the reference stays". An adoption anywhere stops the release chain for an agent, and it is recorded, not re-run.
