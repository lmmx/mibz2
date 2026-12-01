claim: scanner-post-a3-direct-u8-avx2
by: codex
outcome: done
evidence: cc2dfab6; ffac2b97; 02fe4c90; f97efb40; 4ccc15c4; fe95e11e; origin/evidence 395151e930

1 December 2026. Consolidation of `scanner-post-a3-direct-u8-avx2`, against master `cc2dfab6`. No implementation, timing run, adoption or gate change.
The bounded four-lane walk now ships in v0.5.23. The compact symbol handover still does not: `src/block.rs` exposes `Symbols::syms: Vec<u16>`, `src/stream.rs` takes that buffer in `Scanner::next`, `Shared::free_syms` holds `Vec<Vec<u16>>`, and `src/huff.rs::Patches::flush` widens its byte chunk. The existing `u8-syms-handover-build` is the remaining representation dependency under the scanner claim's frozen sequencing clause.

**Preserved implementation.** Fetched the two named branches directly from origin, without copying or applying their changes:
| Object | Commit | What it contains |
|---|---|---|
| Compact handover | `ffac2b97433ee264301b5fb4b92f7b41a9a9bde7` | `build/u8-syms-handover` |
| Composed baseline P0 | `02fe4c907696e805f0607dc877b5848f2fe39a07` | A3 plus compact handover |
| G1 | `f97efb40` | Direct writes, overlapped K=1 refill, inline SubLut, single-write table build |
| G3 | `4ccc15c4` | Hoisted pointer/refill variant |
| Preserved tip | `fe95e11e24a0d2305d1c503a98e782dbd97d3535` | Targeted Miri tests and i9 harness |

`git diff --name-only 02fe4c90 fe95e11e` has exactly four files: `src/block.rs`, `src/huff.rs`, `bench/scanner_post_a3_i9.py`, and `bench/test_scanner_post_a3_i9.py`. The two bench paths need ownership before the future port; a consolidation lease authorizes no such edits.

The harness still sets `BASE = 02fe4c90...`. Its required registration path `docs/journal/2026-11-28-scanner-post-a3/registration.md` is absent at the preserved tip; `run()` raises `InvalidRun` when it is absent in strict i9 mode (neither `--smoke` nor `--allow-any-host`). This is preserved preparation, not an executable frozen queue entry on the current default.

G1's safe decode body is not a wholly safe port: `f97efb40:src/block.rs` uses `spare_capacity_mut()` and a new `unsafe { syms.bytes.set_len(out_len) }` after successful decoding. Its adjacent proof promises initialization of every byte below `out_len` and a length below capacity. The port must preserve that argument and receive the existing B5 review; the G3 raw-pointer scope is additional. No safety defect is asserted here, and no old Miri verdict is changed.

## The saved primary cells are thread requests

`fe95e11e:bench/scanner_post_a3_i9.py` uses `mibz2` at counts 8 and 10. Its imported `run_ab_group` supplies `--threads` and `--pin`; it does not force a worker plan. Current `trim_cell` selects six and seven lazy workers for these pinned i9 plans.

- Evidence commit: `395151e930`, archive `release-scaling/run-20261201T101756Z.tar.gz`; SHA-256, matching its sidecar: `2205be53c6896081f97118a5b26848c2128c1c27dc63d5e361443703dddd4509`.
- Archived `commit.txt`: `76f3a3ae8208501a0b73db6a90f485efc3deaea6`. Archived `recorded/runs.jsonl` is byte-identical to the tracked release scaling file; SHA-256 `f71587d19dee449b81ebfe7040ee470b2b3fbececb8708ddd87fc2bd352c0362`.
- All 240 rows have successful termination and empty `err`.

| v0.5.23 `mibz2` request | Rounds | Affinity in every row | Numbered workers in every `observed_threads` |
|---|---:|---|---:|
| 8T | 10 | CPUs 0 through 7 | 6 |
| 10T | 10 | CPUs 0 through 9 | 7 |

Counts exclude the named reader and scanner. These rows decode 209,700,196 bytes, one Wikidata copy. Their thread CPU is reported in 0.01-second units; they do not establish the current x4 scanner/worker balance or predict the compact baseline. In particular, a previous eight-worker scanner-bound observation cannot be transferred merely by reading the recipe's count 8.

Keep the claim at `idea`, with its frozen gate and previous measurements unchanged. After the existing compact-handover dependency is accepted, price this follow-up on that actual baseline and its actual recipe plans, reusing the model-renewal and station evidence. Preserve conditional VM prices as priors. Do not silently replace the registered plans with forced workers.
