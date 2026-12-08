claim: segmented-fused-postwalk-powered
by: claude-code
outcome: partial
evidence: master ed9ce091; origin/build/segmented-fused-postwalk-powered 36539bf22bf57c0ca323f2a0eab2825ef946a40b; docs/notebook/2026-12-02-segmented-fused-postwalk-reprice/

**What was asked:** take the admitted claim: rebase #1311's fused post-walk, re-price 1T locally, freeze a powered rule, measure, B5.
**What I did:** admitted it (#2321), rebased df4f0bbd onto master (fmt, clippy and 312 tests pass) and preserved it on origin, and ran an exploratory 12-round local re-price. The 1T gain survives #1703 (text 1T ≈0.92x point; 2T 0.93x; 4T 0.82x; random neutral; hashes equal), and text 1T's noise means a powered interval needs about 200 paired rounds.
**What stopped me:** the work claim was refused on `src/bwt.rs`, held since 16:55Z by `segmented-scratch-rss-trim-rescue` (another session; lease to 00:55Z), which also changes Segmented. Not overridden; no unregistered measurement was taken as evidence.
**What's next:** after that hold ends, rebase onto its result, freeze the registration (the notebook's proposal or better), run Miri, fuzz-smoke and the parity sweep, open the PR, and hand it to an independent B5 reviewer.
**Caveats:** the re-price is a different machine from CI, 12 rounds, exploratory.
**Incidents:** none
**Utility:** 2 | the code is ready to measure once the file is free; the instrument's power is now known.
