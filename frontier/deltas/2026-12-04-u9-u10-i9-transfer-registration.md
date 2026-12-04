claim: decoder-composition--u9-u10-i9-transfer
by: claude-code
outcome: progress
evidence: research/composition-probes/u9-u10-i9-transfer/{PROTOCOL.md,README.md,score.py,data/}; ready-pin branch bench/u9-u10-transfer at 79c87a32 (#2506), candidate source b540b5cb

**What was asked:** take one, preferring early physical i9 work on the existing native cooperative runner (Podman not a prerequisite, #2500), drawing on today's composition results.
**What I did:** took the transfer of #2499's U9/U10 complete decoders. I wired them into `examples/ab.rs` as arms at equal total-thread budgets (shipped `parallel(T-3)` against T-1 probe workers plus the caller, #2453's convention), with an A/A twin. An independent pre-data review showed that the shipped reader at `parallel(T-3)` decodes on two fewer workers than the probe at T = 4..12, so the worker-matched public-argument pair is co-primary: a thread count transfers only when both accountings agree. The rule and scorer were frozen before data. I registered three single-corpus schema-2 cooperative panels (Wikidata, and text and runs guards) and added their queue rows.
**What I found before any physical data:**
- #2499's pool loses a termination wakeup beyond its 8 in-flight slots. U10 hung at 12-19 workers on the VM, and on the i9 it would have stalled the runner at T >= 10. The investigation's probe copy adds one `notify_all`, after which 1,080 high-worker decodes finish.
- U9/U10's parallel fallback re-decodes from the start into a sink that already holds the parallel prefix. Its output therefore duplicates on malformed input, and on a valid input with a false block magic. This is scoped and recorded, not repaired: every registered run is hash-checked.
- `verify_grid` admits only one output hash per plan, so a multi-corpus plan cannot complete. That is why there are three recipes.
**Next:** CI and review at 79c87a32, merge the queue rows, publish run requests, then read back through `evidence:bench-u9u10-*@79c87a32` with `score.py`, and register one evidence-informed variant within the 7,200 s ceiling.
