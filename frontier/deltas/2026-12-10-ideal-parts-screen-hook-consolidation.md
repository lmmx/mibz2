claim: ideal-parts-model-renewal
by: codex
outcome: done
evidence: master cae52bc5cc3cff0d8d35d90b2b90c19ef5249499; carry bdd9a45592972a8ab0465342adc2519ba5fc3b86; 69151503ba041c8a426008c93a5cc8ddbb189133 (#2844); frontier/model/receipt.json; research/ideal-screen/Cargo.toml; research/ideal-screen/real-control/Cargo.toml

**What was asked:** make one evidence-based consolidation decision while the ideal-parts model is stale, preserving active research and frozen results.

**Decision:** retain at idea and narrow the immediate question to the changed screen instrumentation. Do not infer that another full matrix is necessary merely from age or fingerprint drift, and do not carry the last matrix merely because the changes are labelled research-only.

**What I found:** the latest validated receipt measures `ebaec663` under s6 and carries only to `bdd9a455` (`5d1dc99e`). Current master `cae52bc5` has fingerprint `f6d81fc5a9d3aed26e3b7896aafd900156d9670e01c51bc541352e4406487084`. The previous carry review excluded `pooled-division` code and an example declaration from both timed binaries. That reasoning does not cover #2844:

- `src/open.rs`, `Kernel::construct_capped`, now calls `construction::keep_interval(records, n, p)` under `ideal-construction`, after resizing the output and before the ordinary first pass.
- `src/ideal/construction.rs` stores the callback in `KEEP_INTERVAL: RwLock<Option<KeepIntervalFn>>`, initially `None`. `keep_interval` acquires a read guard before testing that option. The no-rule case preserves the construction result; it still introduces a source-level synchronization operation.
- `research/ideal-screen/Cargo.toml` enables `ideal-construction`. Its driver sets construction to `Mode::Real` for arms without C, so their real Open construction reaches this hook. The screen does not install a keep-interval callback.
- For a stored C-replay hit, `src/open.rs` returns from `with_built` before `construct_and_record` and `construct_capped`. The new operation therefore is not common to every arm. Replay misses remain subject to the existing coverage checks.
- `research/ideal-screen/real-control/Cargo.toml` enables no oracle features, so the separate real-default control excludes this hook. Its existing comparison with the screen's `none` arm is relevant to perturbation; byte parity alone cannot price the change.

This identifies a real source-level difference in the measured build, not a measured slowdown. LTO/codegen effects, lock cost under eight workers, and the effect on paired contrasts are unmeasured here. It does not invalidate the pinned s6 bundle or establish that the shipped default got slower.

**Other intervening source changes:** `git diff bdd9a455..cae52bc5 -- src Cargo.toml Cargo.lock build.rs` also shows #2835's `pooled-division` module/helpers and example declaration (`src/placed.rs`, `src/pooled.rs`, `src/lib.rs`, `src/rle.rs`, `Cargo.toml`). The screen manifests do not enable that feature. This observation is not a new whole-build carry certification; a prospective carry must inspect the complete chosen-pin input diff and controls. `bench/ideal_screen.py` still freezes the original s6 fingerprint `98f3f37a...`, so running it at current master requires a separately reviewed registration rather than a blind tag move.

**What changed:** a dated narrowing in the claim's question only, plus this append-only delta. The claim stays `idea`; the stop test, done-when, paths, mechanisms, receipt, normalized rows and all previous verdicts remain unchanged.

**What's next:** an ordinarily admitted participant with Rust checks the hook's screened-build reachability and perturbation against s6. Either show an exact-pin non-material carry under MODEL.md, or exclude the probe hook from the screened build with the appropriate regression checks, or register a bounded renewal with it explicitly accounted for. Preserve the existing oracle, paired and cache controls in every route. Do not add text/E/triple coverage solely to solve this narrower uncertainty. No benchmark, ready signal, queue entry or spend was made by this decision.

**Validation:** traced both feature manifests, the timed real-construction and successful C-replay paths, and the callback's default initialization; confirmed the screen driver has no `set_keep_interval` call; recomputed the current performance fingerprint with the repository helper. No Rust build or physical measurement was available in this session. Frontier validation and the immutable-field comparison are recorded in the PR.

**Incidents:** none
**Utility:** 2 | replaces generic stale-model pressure with a specific asymmetric instrumentation dependency, preventing an unsupported carry or unnecessary wider matrix.
**Retain obligations:** d56593e9c62c | narrow to the screened keep-interval hook and its asymmetric perturbation before carry or renewal; preserve wider-cell triggers.
