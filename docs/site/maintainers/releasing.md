---
description: "How mibz2 is released to crates.io and PyPI at one version: Deploy Release, Tag Release and Release Notes."
---

# Releasing

The crate and the Python package are released at one version, from one commit.

## Before publishing

- **Release readiness and stable candidate inputs:** once accepted default-path changes
  land on `master`, bringing that release through validation and publication takes top
  priority rather than waiting for optional future optimisations. During final worker-count
  recalibration and pre-release validation of a pinned candidate, unrelated merges that
  change performance-relevant inputs (the decoder, dispatch, scheduling, memory traffic,
  Python delivery, or build and packaging flags) wait on their branches until publication so
  the validated candidate does not go stale, while reviews, documentation, and other
  non-invalidating changes continue in parallel. If a necessary repair or retune changes
  performance-relevant inputs, the candidate pin is updated and re-validated before
  publication.
- **Physical many-core pre-release regression gate:** whenever a release batch can change
  default-path performance (or when uncertain), the pinned release candidate must pass a
  fail-closed paired regression gate on the physical 10-core/20-thread workstation against
  the current published release before any version bump or tag. A 1–4-thread CI bench alone
  cannot establish safety across many cores. The gate pins both builds to full commit SHAs
  with the release build configuration, exercises the scaling thread grid across all 20
  logical CPUs (including 8 and 10) on both primary corpora (`wikidata` and `text`) with
  applicable secondary and memory guards, and verifies byte parity and the archived bundle
  digest.
    - **Pass rule (fail-closed):** valid, current evidence with no statistically significant
      primary wall-time regression at any judged thread count (candidate/base 95% interval
      wholly above 1) and secondary/memory trade-offs within policy; a speed gain is not
      required for an otherwise worthwhile release. Invalid, missing, or stale evidence blocks
      publication, and `master` is re-checked at dispatch so only verified non-performance
      metadata changes may reuse a validated result. Docs-only or demonstrably non-performance
      changes are exempt, with the reason recorded.
    - **Regression recovery:** if a regression is found, publication is blocked until the
      offending change is repaired or reverted and the resulting candidate passes validation.
      When shipping a fix for a known regression, the candidate must also demonstrate recovery
      against the last known good release in the affected cells, not only improvement over the
      regressed tag.

## Deploy Release

Run the **Deploy Release** workflow (`deploy.yml`) on master with the full qualified
candidate SHA and a bump (patch, minor or major). All applicable pre-release checks,
including the physical many-core regression gate, must have passed. The workflow verifies
the candidate and calls `just release` in a detached worktree, which:

1. bumps the version in `pyproject.toml` (`uv version --bump`) and sets the crate's in
   `Cargo.toml` to match;
2. writes the crate's changelog with release-plz;
3. commits `chore(release): bump 🐍 -> vX.Y.Z` and tags `py-X.Y.Z`;
4. pushes the tag and its commit. Deploy Release starts **CI** on that tag and integrates
   the version commit into master separately. If dispatch fails, run **CI** on the existing tag.

CI on a `py-*` tag builds the wheels and the sdist and publishes them to PyPI, and
publishes the crate to crates.io with release-plz (which tags `mibz2-vX.Y.Z` and makes the
GitHub release). Both use Trusted Publishing, in the `pypi` and `crates-io` environments.

## Out-of-band cases

- **Tag Release** (`tag.yml`): tags an existing commit `py-<version>` at the version its
  `pyproject.toml` and `Cargo.toml` already hold (no bump), and starts CI on the tag. Each
  registry is skipped where it already has the version.
- **Release Notes** (`release-notes.yml`): makes a version's GitHub release (`v<version>`)
  at a given commit if it does not exist, or updates its notes, from that version's
  section of `CHANGELOG.md`.
- **A wheel job that never got a runner** (0.1.6: both macOS jobs were cancelled after
  15 minutes waiting, so Release was skipped and PyPI had nothing while crates.io had the
  crate): re-run the failed jobs on the tag's own CI run. Release then uploads with
  `--skip-existing`. Don't bump, re-tag or republish. CI reports a runner that never came
  the same way as a failed build ("cancelled"/"failure"), so check whether the job's steps
  ran at all before treating it as a build failure.

## Post-release scaling and settle timing

Once the new tag exists, queue the workstation release-scaling run (`bench-release-scaling`)
comparing the new release against the previous tag to update the Benchmarks
[Release history](../benchmarks/history.md) page. This post-tag run records what shipped; it does
not replace the mandatory pre-release regression gate.

- **Settle timing (`--settle 2`):** any workstation comparison that idles between samples
  uses a 2-second settle (`--settle 2`), never `0.2` seconds. A `0.2 s` gap drops Intel HWP
  into a clock ramp-up hysteresis window that slows consecutive pinned samples, whereas a
  `2 s` gap resets cleanly (and back-to-back `--settle 0` release-scaling runs avoid the
  hysteresis gap).
- **Reading mode shifts:** because the workstation runs in distinct clock/CPI operating
  modes, any pooled release-scaling ratio that moves is read alongside its within-mode and
  mode-occupancy breakdown (`python3 bench/clock_modes.py analyze runs.jsonl --threads <T>`)
  so mode-occupancy shifts are not mistaken for decoder changes.

## Release notes: the evidence

Every version's section of `CHANGELOG.md` is the GitHub release's notes, so it carries the
release's evidence. release-plz writes a one-line entry per commit (and only for commits
that touch the crate's files). After the release, rewrite the section by hand:

1. **Dispatch the tag-to-tag bench.** Run **Benchmark** (`bench.yml`) from the Actions tab
   with *Use workflow from* the new tag and `base` the previous tag:

    ```sh
    gh workflow run bench.yml --ref vX.Y.Z -f base=vX.Y.W
    ```

    It is a paired A/B like a pull request's (the base's own harness binary as the arm
    `mibz2@base/ab`, the order alternating round to round), on one runner. Its figures are
    the run's summary and its artifact (`bench-pr-<sha>`: `result.json`, `comment.md`,
    `runs.jsonl`, `stages.jsonl`); nothing is recorded. The base needs `examples/ab.rs`,
    and the stage table needs `examples/phases.rs` (v0.1.2 on); v0.1.3 and v0.1.4 have run
    as bases this way. The comment's "the merge base with master" means the base given.

2. **Write the entry** to the template below, from that run alone, in a pull request.
   Never add up or chain the pull requests' figures: they were measured against other
   bases, often on other runner CPUs. A section holds no line starting `## [` (Release
   Notes ends the section there), so its headings are `###` and below.

3. **Re-run Release Notes** (`release-notes.yml`) once the pull request is merged, with the
   version and its release commit, so the GitHub release takes the section from master.

### The template

```markdown
## [X.Y.Z](https://github.com/lmmx/mibz2/compare/vX.Y.W...vX.Y.Z) - YYYY-MM-DD

One or two sentences: what changed for a user, and the release's own Wikidata figure at
1 thread and at the runner's cores, from the tag-to-tag run.

### Measured: vX.Y.Z against vX.Y.W

| corpus | threads | wall, vX.Y.W → vX.Y.Z (median) | wall change (95% interval) | peak RSS | same bytes |
|---|--:|--:|--:|--:|---|

Peak RSS, same bytes, and the stage table's rows for any stage a change moved (with the
total), as bullets.

<details><summary>Reproducing this run</summary>

The rerun command and the artifact's name; both tags' full SHAs; the runner's CPU, cores,
clock, kernel and image; rustc; the bench version, rounds and threads; the corpora's bytes
and full SHA-256s (`result.json`'s `corpora`).

</details>

### <!-- 3 -->Performance (one heading per group: Features, Bug Fixes, ...)

- **The change, in a few words** ([#N](https://github.com/lmmx/mibz2/pull/N))
  - *Mechanism:* one or two sentences.
  - *Measured, in its pull request:* its own paired figures, with the runner CPU.
  - *Trade-offs:* what got slower or bigger, and why it was kept.
  - *Evidence:* the bench comment, its runs, the journal entry.

### Downstream: wikidata-pq (if it exists; marked measured or modelled)
```

- **Decoder figures and downstream figures stay apart.** wikidata-pq's figures go under
  their own heading, each marked *measured* (a run, linked) or *modelled* (what the model
  assumes).
- **Measurement-only and docs-only changes** get one line each: what they add, and that
  the decoder's figures did not change.
- **Rejected experiments** go in the journal (`docs/journal/`), not the changelog.
