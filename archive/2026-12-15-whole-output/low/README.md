# Worker-only 2/3 recovery and the shared source files

Original [#3402](https://github.com/lmmx/mibz2/pull/3402) at `1fbbc3f7443fe355d688919a9851aa0c7f681601`. The independent [C6 review](https://github.com/lmmx/mibz2/pull/3402#pullrequestreview-6343599991) preceded the statistical fix. The repair commit `2064b02e28f77849ba77de055808b9ec04f144b3` and [its handoff](https://github.com/lmmx/mibz2/blob/ea1c945dd969b1e87c656b7f4f38fa31b33e6ad6/frontier/deltas/2026-12-15-low-thread-worker-only-validity-repair.md) are retained under `ea1c945dd969b1e87c656b7f4f38fa31b33e6ad6`. The branch at preservation was `build/low-thread-worker-only-validity-repair`. The earlier STOP for a wider change still stands. No authority to repeat it.

The defect was demanding that every A/A interval cover exactly one. Across ten cells that could reject a null grid roughly 40% of the time under independence. The amendment uses the registered readability bands. A cell is unreadable only if its entire 95% A/A interval lies outside [0.98, 1.02], or [0.97, 1.03] for runs. It cannot provide a gain. An otherwise disqualifying loss in an unreadable cell yields INCONCLUSIVE unless a clear STOP already applies. Keep all original PASS bars. The amendment left the implementation, grid and budget alone. This is an unpinned streaming comparison of worker defaults. Check whole-output transfer separately before claiming progress on ×4.

```sh
git worktree add --detach "$tmp/low" ea1c945dd969b1e87c656b7f4f38fa31b33e6ad6
(
  cd "$tmp/low"
  git diff --stat 1fbbc3f7443fe355d688919a9851aa0c7f681601 HEAD
  git diff --exit-code 5bdfd87babae00d7a905b447e19fa95be3b11848 HEAD -- src Cargo.toml Cargo.lock
  python3 research/low-thread-worker-only-adopt/test_score.py
)
```

Re-read `ADOPTION.md` and confirm current test invocation. The 19 scorer tests passed previously. A temporary combined checkout with ARM changes also passed 258 library tests and five occupancy tests. That scratch merge is unavailable from the current shell. Rebuild from the exact source revisions instead of assuming those tests cover new inputs. The worker choice in `StreamDecoder::new` and its `new_lazy_as` mirror is disjoint from the five-thread cell. The trace correction in `src/open.rs` is already on master in #3468. Compare hunks and run the occupancy tests on the combined source. Do not apply the same fix twice.

## Ownership and sequencing

* At preservation [#3397](https://github.com/lmmx/mibz2/pull/3397) was open at `a04916d4bdf2a5cc4099c0e4b1022b6bad889f7b` and held an integration reservation on `aarch64-neon-pmull-kernels`. Its scope overlaps `src/lib.rs` and `src/parallel.rs`. Inspect current ownership and its existing [B5 review](https://github.com/lmmx/mibz2/pull/3397#pullrequestreview-6348124162). Resolve through normal integration recovery if necessary. Expiry alone does not transfer an integration hold.
* Native ARM checks, component timings and x86 code identity are separate from the x86 timing trade-off. The last x86 text/2 wall result was approximately +4.4% [0.3%, 8.6%], CPU +0.9% [−0.6%, 2.4%]. Check its exact evidence and existing release policy before disposition. Preserve the outstanding macOS CI disposition. Do not repeat measurements to turn that result green. No ARM speedup enters the i9 metric.
* Check whether the amended worker candidate already has an exact-head review, ready tag, queue or attempt. With ordinary ownership on `low-thread-open-unification`, bring the fix onto the current baseline if needed. A different decoder or build needs deliberate re-pinning and a fresh independent C6 check before measurement. The old tests and the old pin invariant cannot be attributed to a rebase.
* Existing statistical recipe `bench-low-thread-worker-only-i9` uses 4 × 6 paired rounds and a 1,200-second total measurement budget. There are no physical onebyte or pattern controls at three in that design. Its adoption gates remain separate. Leave release qualification and publication to their current owners.

The separate [#3479 low-worker study](https://github.com/lmmx/mibz2/pull/3479) used VM CPUs, a different allocator setting and a different placement architecture. Its three-worker arm did not clear the primary comparison with Open on reserved data. It leaves the amended #3402 screen and the i9 whole-output question open.
