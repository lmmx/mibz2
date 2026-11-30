claim: scanner-adaptive-seam-composed
by: antigravity
outcome: done
evidence: origin/master ae059fbf; Cargo.toml:45; src/stream.rs:53,128-150; src/read.rs:13,15; src/parallel.rs:51; origin/build/scanner-adaptive-seam-composed d6552b29; frontier/claims/forward-emission-promote-decision.toml (828f165a); frontier/claims/input-window-rss-trim-rescue.toml

**What was asked:** take one in own clone. `synthesise`, `explore`, and the other top `idea` consolidations were already held, so I claimed `scanner-adaptive-seam-composed --consolidate` to recheck its 29 November deferral against current master.
**What I found:**
- *Lanes gate approved, not yet merged:* Louis approved Option 1 (`828f165a`) to promote `#1312` bounded-slab `forward-anchor-lanes` to default `OpenCells`. `forward-emission-promote-decision` is open and held, but `Cargo.toml:45` still has `default = []` on `ae059fbf`, so default Wikidata remains worker-bound until that PR merges.
- *`input-window-rss-trim` prerequisite cleared:* the 29 November deferral required rebasing onto `#1660`'s fixed `LOOKAHEAD = 1 MiB` first. `#1660` STOPped on the i9 (`pattern/8` `1.0912x` from shrinking `CHUNK` to `512 KiB`, lowering glibc's dynamic `M_MMAP_THRESHOLD`) and did not merge; master still has `LOOKAHEAD = 2 << 20` (`src/stream.rs:53`) and `CHUNK = COMPACT = 4 << 20` (`src/read.rs:13,15`, `src/parallel.rs:51`).
- *Avoids `#1660`'s allocator cliff:* `origin/build/scanner-adaptive-seam-composed` (`d6552b29`) touches only `src/parallel.rs`, `src/stream.rs`, and `src/trace.rs` (not `src/read.rs` or `CHUNK`/`COMPACT`), preserving glibc's `4 MiB` `M_MMAP_THRESHOLD` ratchet while cutting `in_maint` `-96.0%` and peak RSS `-7..-9%` (`-4.2..-5.8 MiB`).
- *Verified rebase map (`git apply --check --3way` on `ae059fbf`):* `src/parallel.rs` and `src/trace.rs` apply cleanly. `src/stream.rs` has one conflict with `#1594` (`src/stream.rs:128-150`, `at_end_magic` + `std::mem::take(&mut syms)` preserving `syms` across `Item::End`); rebasing must keep `#1594`'s guard inside `d6552b29`'s retry loop rather than restoring `Ok(Item::End(_)) => Vec::new()`.
- *Decision: retain and narrow at `idea`.* Open claims are already 11/12 (`ae059fbf`); consuming the last slot while `default = []` would block immediately actionable work. Status stays `idea` with `stop_test` untouched.
**What changed:** narrowed `question` in `frontier/claims/scanner-adaptive-seam-composed.toml` and added this delta.
**What's next:** admit `scanner-adaptive-seam-composed` to `open` immediately once `forward-emission-promote-decision` merges lanes into default `Cargo.toml` (freeing its open slot) and no release candidate is in validation; preserve `#1594` in `src/stream.rs`, set `DEFAULT_FEATURES = ""` in `bench/scanner_adaptive_seam_composed.py`, and obtain C6 review of its registration before queueing.
**Caveats:** mechanical patch-apply and source audit only; nothing compiled or benchmarked.
**Sensed:** plain `git clone <origin> <DIR>` timed out at 10 min fetching all branches (`origin/evidence`), and its orphaned process later ran `remove_junk()` deleting the re-cloned peer directory mid-`brief`; `frontier.py brief` also hung fetching full `origin/evidence` until pre-fetched with `--depth 1`.
**Incidents:** none
**Utility:** 2 | clears the obsolete `input-window-rss-trim` gate, confirms `d6552b29` preserves the `4 MiB` chunk ratchet, and maps the exact `#1594` conflict ahead of lanes landing.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** confirming directly from the diff that `d6552b29` keeps `CHUNK = 4 MiB` and applies cleanly to `parallel.rs` and `trace.rs`. **Friction:** full `git clone` and unshallowed `origin/evidence` fetch timed out under 20 concurrent own-clone peers; `--single-branch --branch master --depth 50` plus `--depth 1` evidence fetch resolved both.
**Calibration:** 2026-11-29-scanner-adaptive-seam-composed-consolidate.md | 2 | sound deferral on 29 November; both preconditions moved on 30 November (`forward-emission-promote-decision` Option 1 approved, `#1660` stopped)
**Retain obligations:** c9960658c731 | retain at idea until forward-emission-promote-decision merges lanes into default Cargo.toml, then admit immediately
