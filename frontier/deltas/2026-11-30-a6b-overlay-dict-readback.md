claim: a6b-overlay-dict-rescue
by: claude-code
outcome: done
evidence: origin/evidence 811ca233 `a6b-overlay-dict/run-20261130T150015Z.tar.gz`, SHA-256 b0de32300625332ae7ce6026d83dd073c947a21c26eec606b86011b9fdc6836a (matches its .sha256); PR #1795 at 2a9ba07bcb5a749719975983b3902b9df9e4f082 vs BASE 2a36ec3b (provenance.json); registration docs/journal/2026-11-30-a6b-overlay-dict-rescue/registration.md (byte-identical to the bundle's copy)

**What was asked:** read back the returned C6 i9 adoption bundle for #1795 (the combined A6b overlay/dictionary candidate) and apply its frozen rule.
**What I found:** a valid run, verdict **STOP** (`outcome.txt`, `summary.json`).
- VOID checks pass: strict i9 (20 CPUs, no quota), 12 paired rounds, no smoke or overrides; 38/38 parity rows exact, one SHA-256 per corpus; base carries no `overlay_aos` symbol, cand carries all five (`elim_aos::<131072,false>` 0 bounds checks).
- Rule 1 (speed) PASS: lazy wikidata/1 wall 0.9609 [0.9486, 0.9734]; mibz2 wikidata/6 0.9659 [0.9607, 0.9711]; /8 CPU 0.9709 [0.9584, 0.9835], wall 0.9790. Also /4 0.9667, /10 0.9818, lazy/8 0.9536.
- Rule 2 (calibrated RSS) PASS everywhere; worst GM 1.0053 (mibz2 wikidata/4, +240 KiB).
- Rule 3 (guards, wall GM ≤ 1.010) FAIL on three of twelve guard cells: runs/8 1.0102 [0.9887, 1.0321], pattern/1 1.0139 [0.9723, 1.0573], onebyte/8 1.0106 [0.9873, 1.0345]. Every CI straddles 1.
**Diagnosis (not a verdict):** the guards never run the changed code. `examples/census --features census` built at the PR head records **0** Open-kernel blocks on each of the six `ab gen` scale-4 guards (text, records, random, runs, pattern, onebyte); positive control, a synthetic Wikidata-like JSON file, 18/18. So the three excursions are layout or noise, and a flat 1.010 point bar over twelve unreached cells at n = 12 sits inside the i9 null. `mibz2/wikidata/1` (eager) at 1.0090 [1.0010, 1.0170] passed its 1.010 bar, but it is the one CI wholly above 1; the #1328 readback says eager 1W never enters OpenCells, so it may be layout too. Unchecked here.
**What changed:** scoped STOP row in `frontier/dead-ends.tsv`. The claim is done (STOP). #1795 closed unmerged (registration §5), its branch kept; the integration hold released with `cancel-review`. The registration and the producer's delta, which lived only on the PR branch, are copied to master unchanged. New idea claim `a6b-overlay-dict-route-scoped-rescue`.
**What's next:** do not re-run #1795's registration (C2). The rescue is the new claim: rebase onto master after `lane-walk-text-regression-repair` lands, archive a per-corpus Open-block census in the bundle, and treat zero-Open guard cells as layout sentinels (fail only on CI lower > 1.000 and GM > 1.020). Freeze before data, one independent C6 review. Releasing this hold frees `src/open.rs` for `lane-walk-text-regression-repair`, which blocks release 0.5.23 (P1).
**Caveats:** the census runs the lazy 1-worker driver; admission (`Cap::cap`) depends on the block, not the driver, so eager routing should match, but I did not instrument the eager path. The census used locally generated guards from the same `ab gen` at scale 4, not the i9's files.
**Incidents:** none
**Utility:** 3 | closes an exact-pin bundle, frees the P1 release path's blocked file, and turns a second registration-fragility STOP into a specific, pre-freezable fix for the next A6b run.
**Friction:** the brief's "take-review" remedy failed until a repository-local git identity was set; the error said so plainly.
