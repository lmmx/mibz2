claim: release-0-5-24-a6a
by: claude-code
outcome: partial
evidence: `cargo package` on this branch (base b29a2686); closed-unmerged #2713 (3b683679); owner decision 2026-12-13 "release completion as one campaign"

**What happened:** #2713's packaging exclude (`frontier/`, `research/`, with `research/composition-probes/cycle-tape-emitter-i9/src/` re-included because `examples/ab.rs` reaches it by `#[path]`) is recovered onto current `master`, as the owner authorised. #2713's other change, `bench/moonshot/Cargo.lock` at 0.5.24, is already on `master`. Two peers who checked the package independently found that it still shipped repository tooling: the agent instruction files, `.claude/`, `tests/*.py`, `uv.lock` and `zensical.toml`. Their verified variant (`fix/crate-package-recovery` at `0693c927`) excludes those too, and this branch adopts its `exclude` list unchanged.

Verified on this branch with cargo 1.99.1:

| | files | uncompressed | `.crate` |
|---|---:|---:|---:|
| `master` b29a2686 as is | 6,263 | 104.2 MiB | 71,106,435 B (67.8 MiB) |
| with #2713's exclude | 223 | 9.7 MiB | 2,206,623 B (2.1 MiB) |
| with the tooling also excluded (this PR) | 197 | 8.6 MiB | 1,927,077 B (1.8 MiB) |

The package has grown about fivefold since the 14.2 MB the 0.5.24 publish was refused at, so no release can publish the crate without this exclude. The packaged list keeps `src/` (58 files), `tests/` (45, the Rust tests and their fixtures), `examples/` (79), `benches/`, `Cargo.lock`, the README, the licences and the four `cycle-tape-emitter-i9` sources. No other `research/` or `frontier/` file is packaged, and no repository tooling. `cargo package` verification compiled the unpacked crate. `cargo test --all-targets --no-run` built every lib, test, example and bench target from the unpacked `.crate`, and `cargo test --lib --tests` passed there: 25 suites, 312 passed, 0 failed. Both checks were rerun on the final list.

**Release consequence:** none for the gate. `Cargo.toml` is performance-relevant to `release_preflight.py`, and `master` has also gained `src/` commits since `fad4dc5a`. The crate is completed by the next ordinary release from `master`, with §3.2, §5c and §3.5 at its pinned candidate against `v0.5.23` (`76f3a3ae`). There is no `v0.5.24` tag, only `py-0.5.24`.

**Next:** integrate this, then open the gated follow-up release on this card.
