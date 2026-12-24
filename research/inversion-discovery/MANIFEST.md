# Round manifest

Source pins: master 9792490c; hole pricer branch claude/exciting-shannon-0vsbqx e7c6cb45; corpus
SHA-256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915; Rust 1.99.1; Lean 4.37.1.

| round | mechanism | file | state | verdict | replay |
|---|---|---|---|---|---|
| R0 | shared captures + loader | tools/blocks.py | completed | exact (n, r, m match cost map) | README.md |
| R1 | foundation map (6 parts: open, stops, census-text, census-tour, literature, prices) | map/*.md | running | - | workflow wf_e449f4f1-b7f |
| R1 | sadic-grammar | rounds/R1/sadic-grammar.md | queued | - | wf_e449f4f1-b7f |
| R1 | cylinder-copies | rounds/R1/cylinder-copies.md | queued | - | wf_e449f4f1-b7f |
| R1 | phrase-end-ranks | rounds/R1/phrase-end-ranks.md | queued | - | wf_e449f4f1-b7f |
| R1 | visit-lower-bound | rounds/R1/visit-lower-bound.md | running | - | wf_e449f4f1-b7f |
| R1 | orbit-ruling-sets | rounds/R1/orbit-ruling-sets.md | queued | - | wf_e449f4f1-b7f |
| R1 | group-motion-lcp | rounds/R1/group-motion-lcp.md | queued | - | wf_e449f4f1-b7f |
| R1 | literal-streaks | rounds/R1/literal-streaks.md | queued | - | wf_e449f4f1-b7f |
| R1 | periodicity-cyclic | rounds/R1/periodicity-cyclic.md | running | - | wf_e449f4f1-b7f |
| R1 | lyndon-cycle-splitting | rounds/R1/lyndon-cycle-splitting.md | queued | - | wf_e449f4f1-b7f |
| R1 | kempa-lz | rounds/R1/kempa-lz.md | queued | - | wf_e449f4f1-b7f |
| R1 | cut-orbit-copy-lengths | rounds/R1/cut-orbit-copy-lengths.md | queued | - | wf_e449f4f1-b7f |
| R1 | oracle-price-list | rounds/R1/oracle-price-list.md | queued | - | wf_e449f4f1-b7f |
| R1 | compressed-permutation-ops | rounds/R1/compressed-permutation-ops.md | queued | - | wf_e449f4f1-b7f |
| R1 | principal derivations (row-space copy bound, pi_R piece count, LIMIT-knee premise) | principal/notes.md | running | - | read-only analysis |

Note: records are cut at 127 rows (src/runs.rs CAP = 127), not 255 as BRIEF.md s1 first said; thin/thick is
decided on the maximal run width (take_thick merges continuations), so counts above are unaffected.
