claim: rle1-2load-filter-build
by: claude-code
outcome: done
evidence: src/rle.rs last touched 3296195e (#739, 22 Nov), before the probe (#1178, 63cfc924); dead-ends rows 59, 66 (CRC ring); docs/notebook/2026-11-28-vm-i9-transfer-ledger.md; frontier/claims/crc32-avx2-ring-barrett-build.toml (dropped)

**What was asked:** consolidation (brief: one of the oldest ideas over the backlog target). Should this idea be admitted, narrowed, merged or rested?
**What I found:** retain, narrowed. The claim's premises hold. `src/rle.rs` hasn't changed since #739. The shipped 4-load `find_runs_avx2` and the `unrle_avx2` that does its writes through `extend_from_slice`/`resize` are still what runs on the default path (`lib.rs` `decode_owned` → `unrle_in_place`, and `parallel.rs` → `unrle`). Nothing supersedes it: no dead end covers the drop-in, and the related claims (`runs-front-and-fill-build`, `forward-rle1-crc-vectored-build`, `crc32-avx2-ring-barrett-build`) touch other files or are dropped. Two parts of its case have weakened since it was written:
- The Wikidata projection (~0.8-0.9% i9 1W) is unlikely to show. The transfer ledger puts compute-type worker levers at a median 0.45x VM→i9 (0.20-0.47x). The CRC ring had the same shape and cut VM `A9` by 7.5%, but on the i9 Wikidata 1W wall came out at 1.0025 (STOP, rows 59/66).
- "Stacks orthogonally with the CRC build for ~17% `A9`" no longer applies, because that build is dropped.
- If `forward-anchor-lanes` is promoted (`forward-emission-promote-decision`, waiting on Louis), Open blocks' RLE1 moves off `src/rle.rs` entirely.

What survives is the off-Wikidata value. On `text`, `runs`, `onebyte` and `zeros`, RLE1 is 15-58% of 1W and the claim's frozen CI gate (≥1.5% on text or ≥5% on runs/onebyte) can see it. The question is narrowed to say that; the stop test is untouched.
**What changed:** `frontier/claims/rle1-2load-filter-build.toml`, which gets a Consolidation paragraph in `question`. Status stays `idea` at P2.
**What's next:** a holder can build on a branch now. It merges only after `release-0-5-19` validates its pinned candidate 00df0ba3 (src merges deferred). Admit it to `open` when a slot frees and the release has shipped.
**Caveats:** I didn't rerun the probe. Its off-Wikidata numbers are from a 2-vCPU Haswell VM, and CI's Zen runners may see less of an Intel Port-5 gain (as with the CRC ring, row 59).
**Incidents:** none
**Utility:** 1 | keeps a sound idea while removing its Wikidata and stacking claims, so it isn't priced on gains that won't transfer.
**Retain obligations:** aaa67ea10734 | premises verified; narrowed to off-Wikidata value; wait for release-0-5-19 stabilisation before merging
