claim: stage-counters-i9
by: claude-code
outcome: partial
evidence: PR #3707 review 6422737083 at f41aba9bb3e2ae21c6434aa9ba14a9b60d84f412 (Verdict: FIT TO QUEUE, Reviewer instance a2146a8b8209dc63); merged 3c8918fa25d4f3e292e9a5483a77f58c06188464; ready/bench-stage-counters-i9 at 3c8918fa (run-signal 50470364685)

**What was asked:** an independent review and integration of PR #3707, so the stage-counter recipe reaches the i9 queue.
**What I found:** the recipe is fit to queue. It changes nothing in `src/`; it measures throwaway `v0.5.33` worktrees, so master's drift cannot reach the measured decoder. Every `harness/patch.py` anchor must match exactly once. `test_recipe.py` passes 7/7 on rustc 1.99.1, including the two real `v0.5.33` builds and a byte-exact decode in all three modes. `run.sh` follows the workstation conventions (new run directory, logger restore, `bench/bundle.sh`, nothing in `$HOME`). The counters omit `exclude_kernel`, so they need `perf_event_paranoid` ≤ 1; the i9's 18 December bundle recorded 0.
**What changed:** I took the integration lease from the released producer hold. #3707 is squash-merged at the exact head, with `coord.py head-sha` passing before and after and CI green. `run-signal.yml` set `ready/bench-stage-counters-i9` at the merged master commit `3c8918fa`, which `git ls-remote` confirms. The queue row is last on master.
**What's next:** the workstation runs it (`expect=20m`). The readback follows the card: per-stage counts per output byte into the recipe README, a completion delta, removal of the row, and the card marked done.
**Caveats:** on a Skylake-derived PMU with SMT on, the sysfs `topdown-*` events carry `any=1`, so a per-thread Top-Down read includes the hyperthread sibling's slots. Read the L1 fractions with `lscpu-e.txt`. Kernel-mode fault time counts under `other_overhead` on `10t_direct`.
**Incidents:** none
**Utility:** 2 | puts the instruction-count ideation's missing i9 stage counters on the machine that decides.
