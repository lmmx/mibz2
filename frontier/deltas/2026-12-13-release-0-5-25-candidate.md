claim: release-0-5-24-a6a
by: claude-code
outcome: partial
evidence: #3252 merged 628eb52d; Test 49157509187, Fingerprint 49157516156, Miri 49157518537 on release/0-5-25-candidate (628eb52d); Test 49157511508 on bench/recalibrate-0525 (cec88ab8); Benchmark 49157513975 (master 628eb52d against 76f3a3ae)

**What happened:** #3252 merged at `628eb52d`, putting the crate packaging exclude on master: 197 files, 1.8 MiB, every target building from the unpacked crate. The owner granted no §3.5 exception, so crates.io (still 0.5.23) is completed by the ordinary release 0.5.25, gated in full against v0.5.23 (`76f3a3ae`). There is no `v0.5.24` tag.

**Candidate:** master `628eb52d564be004a290eeb3f18bcb03bbd6649f`. Its `src/` differs from 0.5.24's gated `fad4dc5a` only by feature-gated research (`out-scratch-flat`, `compact-flat`, `pooled-division`, `ideal-construction`) and one `#[inline]` default-path wrapper (`induced_shipped`) that calls the unchanged `induced`. `src/parallel.rs`, which holds the trims, is unchanged. The paths are worker-cost to `release_preflight.py`, so §5c and §3.5 both run at this pin.

**Gates in flight:**
- §3.1: Test, Fingerprint and Miri dispatched on `release/0-5-25-candidate` at the exact pin. Push runs on master are cancelled by later pushes, as for 0.5.24. Test was also dispatched on the recipe branch.
- §3.2: Benchmark dispatched on master `628eb52d` with `base=76f3a3ae`.
- §3.3: since v0.5.23, `Cargo.toml` adds `pooled-division` (#2668), `compact-flat` (#3207) and `out-scratch-flat` (#3237). Each retention note names its removal condition, and each investigation is live. Nothing is marked to go.
- §3.4/§2c: the early physical evidence is `fad4dc5a`'s VALID PASS against v0.5.23, whose default decoder this candidate shares apart from the wrapper above. The recalibration and preflight at the pin decide.
- §5c: `bench-recalibrate-0525` on `bench/recalibrate-0525` (`cec88ab8` = pin + recipe; its `src/`, `Cargo.*` and `.github/ci_scope.py` are the pin's). This is the 0.5.24 design re-pinned, with the registration frozen before the data. The registration records how the existing rules apply if the pinned-4 lazy retune, which the 7 December gate rejected, adopts again.
- §3.5: `bench-release-preflight` at the pin against v0.5.23.

The queue rows replace the read 0.5.24 rows. Ready tags are set once this PR and the dispatched checks are green.

**Stale-path window (recorded on the card too):** until Deploy Release, any master merge touching `src/`, `Cargo.*`, `build.rs`, `python/`, `pyproject.toml`, `uv.lock`, `rust-toolchain*`, `.cargo/`, `.just/`, `Justfile` or non-check `.github/` workflows stales the evidence. That includes feature-gated research. The osf-production-port holder has said it will not merge such paths before Deploy Release.

**Next:** set `ready/bench-recalibrate-0525` at `cec88ab8` and `ready/bench-release-preflight` at `628eb52d`. Read both bundles back. On no adoption and a VALID PASS, record the receipt, run `release_preflight.py verify`, and dispatch Deploy Release (`bump = patch`). Then verify crates.io, PyPI and docs.rs.
