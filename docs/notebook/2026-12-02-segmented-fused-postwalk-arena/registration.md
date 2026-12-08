# Fused Segmented post-walk on the chunk arena: frozen registration (RULES C1a)

*2 December 2026, claim `segmented-fused-postwalk-powered`. Frozen before any timing of the head named below. The exploratory 12-round re-price in `../2026-12-02-segmented-fused-postwalk-reprice/` is not evidence for this rule and is not reused (nor are runs 46084269815, 46085315398 or 46111341668).*

## What is measured

- **Candidate:** branch `build/sfp-rebase-2341`, the fused post-walk (#1311's `df4f0bbd` diff, rebased as `36539bf2`) ported onto #2341's chunk arena (`dfe30d8e`, `perf(bwt): port the fused Segmented post-walk onto the chunk arena`). The measured head is that commit or a descendant that changes no file under `src/`, `Cargo.*` or `examples/ab.rs`.
- **Base:** master `6a73ae9697` (the candidate's merge base; it includes #2341).
- Both built with `cargo build --release --example ab` and the repository's toolchain; the base binary is copied twice to two distinct paths, `ab-base` and `ab-aa`.

## Primary instrument: text at 1 thread, powered

`ab gen DIR 4` corpora; `ab run OUT.jsonl --arms mibz2,mibz2@ab-base,mibz2@ab-aa --threads 1 --rounds 200 --settle 0.5 DIR/text.bz2`, run with the candidate's `ab` (so `mibz2` is the candidate). One machine, one run, nothing else timed on it during the run.

Why this is a better instrument rather than a retry of 46111341668: that run failed on precision alone (text 1T −3.7%, 95% CI −11.0..+4.1% at 10 rounds). The exploratory re-price measured the paired log-ratio sd on this class of machine (0.146 for an 88 ms decode); at 200 rounds the 95% half-width is about 2%, so a −4% effect would sit at z ≈ 3.9. The A/A arm measures the instrument's own bias on the same rounds.

**Statistic.** For each round r, `x_r = ln(wall(candidate) / wall(base))` and `a_r = ln(wall(aa) / wall(base))`. Report the geometric-mean ratio `exp(mean x)` with a two-sided 95% t-interval on `mean x` (df = rounds − 1), and the same for `a`.

**Validity (all required, else VOID, which is reported, not re-run to chase a result):** every child terminates successfully; every arm's output hash on every round equals the `libbzip2` reference hash for `text.bz2`; at least 190 complete rounds; the A/A interval contains 1.000.

**Decision on the primary cell.** PASS if the candidate/base 95% interval lies wholly below 1.000. Otherwise STOP for this instrument on this head (recorded in `frontier/dead-ends.tsv` with its scope), and any later attempt is a distinct, justified rescue, not a re-run.

## The claim's other clauses (CI paired bench on the PR head)

Judged on the PR's ordinary CI `Benchmark` run (head against its merge base), unchanged from the claim's `stop_test`: no Wikidata or text cell slower beyond noise (a wall-change interval wholly above 0); no secondary cell above +2% with its interval excluding no change; #1311's RSS clause (calibration census section 5: peak RSS within the calibrated bands). The primary text 1T clause is decided by the powered instrument above, not by CI's 10-round cell.

## Correctness and safety (before merge, not part of the timing rule)

Byte-exact parity with libbzip2 on the generated corpora at 1, 2 and 4 threads; Miri on the fused and room-walk tests; fuzz-smoke as `test.yml` runs it; the implementer's B5 argument updated for the arena port; and an independent B5 adversarial review of the exact head by an agent other than the implementers. Merge waits for the 0.5.24 release to publish (RELEASING §2a stabilisation).
