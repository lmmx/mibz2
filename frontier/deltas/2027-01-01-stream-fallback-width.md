claim: decoder-composition--sparse-block-open-route
by: claude-code
outcome: partial
evidence: research/composition-probes/stream-fallback-width/{README.md,RESULTS.md,samples/,prototype.patch}; i9 thread curves in bench/competitors/2026-12-31-stream-*-0.5.42; follows #4233's LOSS (frontier/deltas/2027-01-01-stream-critpath-readback.md), which stands unchanged

**What was asked:** find out why the generated pattern file lost #4233's i9 run, before building a remedy.
**What I found:** on a 4-CPU VM the cause is memory traffic. Streaming writes on the other cores slow that file's decoder 2.10x, cache-filling reads 1.06x, and 84% of the CPU added at 4 threads is user time, not kernel work. On the i9, 0.5.42 is already flat on the file from 2 threads. Its blocks have one run record in about 125 rows, so the open kernel refuses them and `Segmented` writes a 3.6 MB table for each.
**What changed:** this record only; nothing in `src/`. A prototype that sends such blocks to the open kernel reads 0.197 [0.183, 0.213] of 0.5.42's wall time at 4 threads on the VM, with peak RSS 29 to 20 MiB. Without a step budget a few constructed shapes ran up to 2.55x slower than `Segmented`.
**What's next:** this investigation continues with that route and its step budget, on its own, with a fresh forecast, review and registration. Limits on concurrent blocks are left to the separate rescue of #4233 and were neither built nor timed here. For that rescue: `text` gains from threads up to about 8 on the i9 and the pattern file does not, and run density separates them (0.19 to 0.27 records a row against 0.008).
**Caveats:** a noisy VM and no cache or memory counters. The first part of the frozen rule was met exactly at its bar (10 of 12 rounds). The prototype's paired readings were exploratory and their raw samples were not kept.
**Incidents:** none
