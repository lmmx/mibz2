claim: permutation-product-discovery
by: claude-code
outcome: done
evidence: research/permutation-product-probes/derived-move-branchless/ (registration 6d1905af, code f9badf24/8ba4fb7b); frontier/atlas/products/2026-12-06-derived-move-branchless.md

**What was asked:** whether a move structure over the derived run-coded column closes the warm gap of `derived_select_rle_u8` to packed edges within the 0.75× byte gate.
**What I found:** a d=1 balanced move structure whose record carries destination band and both bounds (branchless, one dependent load) beats the incumbent warm 0.85–0.91× and cold 0.93–0.96× at 0.701× packed-edge bytes (packed 64-bit record), but stays 1.22–1.37× packed edges warm: gap narrowed, not closed (G2 pass, G1 fail). Balancing costs 1.33 r_D bands. Branchy fast-forward at the same bytes is 1.6–1.8× slower (35.5% of steps fast-forward); the classical looped move structure is 6×. Source-coordinate bounds: ~5% further, inconclusive under the frozen 0.95 rule.
**What changed:** new probe crate, append-only record, raw data, product receipt; no src/, bench or catalogue change.
**What's next:** the residual is post-load ALU; a terminating ff≤1 balancing within the byte gate, or pricing balancing inside the paid v4e constructor, are the distinct follow-ups.
**Caveats:** 4-vCPU container, not the 2-vCPU VM or the i9; prebuilt consumer only, balancing untimed; incumbent gap here is larger (1.42–1.50×) than on the earlier hardware.
**Sensed:** lbzip2 unavailable for the corpus build's secondary check; shimmed with bzip2 -dc, hash verified.
**Incidents:** none
**Utility:** 2 | a smaller-and-faster-than-incumbent derived-column representation and a clean branch-vs-branchless mechanism separation.
