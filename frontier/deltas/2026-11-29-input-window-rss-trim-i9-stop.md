claim: input-window-rss-trim
by: claude-code
outcome: dropped
evidence: origin/evidence 17dbd42c `input-window-rss-trim/run-20261129T212504Z.tar.gz`, sha256 e45a37fc34ce05cb8db9670b6e8c348911d40192d820d0f5557978a1e9f5fb3e (recomputed, matches); PR #1660 head 523525ab vs base 8904c6a9; bundle `registration.md` byte-identical to the PR's

**What was asked:** read #1660's returned C6 i9 bundle (P1 result-to-release readback) and score it against its frozen rule. I took the parked integration with `take-review`.
**What I found:** **STOP.** The bundle checks out: exact 4-file identity, distinct binaries, parity 36/36, 576 rows with no error. The PR's own scorer reproduces `outcome.txt` exactly.
- **Passed with margin:** wikidata peak RSS 0.491x at 1W (32.3 -> 15.9 MiB) and 0.607-0.670x at 6-12W. No primary cell is slower beyond noise (8W 0.982x, text/8 0.897x).
- **Failed:** one secondary cell, pattern/8, at 1.0912x [1.0690, 1.1138] wall. That fails clauses 4b and 5. It is not a RERUN, since 4a passed.
- **Cause, located after the data on the VM (diagnostic only):** the base frees one mmapped 4 MiB input chunk, which ratchets glibc's dynamic mmap threshold to 4 MiB and hides the per-block buffers' churn. The trim's 512 KiB chunks leave `syms` (1.80 MiB), block output (936 KiB) and `tt` (3.6 MB) above the threshold, so each is mmapped and unmapped once per block: 67/42 mmap/munmap a decode against 41/16. A fixed 4 MiB threshold restores 39/15 and the base's level of voluntary context switches (about 85 -> 35).
**What changed:**
- `frontier/dead-ends.tsv`: a row scoped to 523525ab as registered.
- `input-window-rss-trim` is `dropped`, with the STOP noted in its question.
- New idea claim `input-window-rss-trim-rescue`: keep the constants and recycle the per-block buffers at source. It needs a new registration with an mmap-count diagnostic clause and a C6 review.
- Carried onto master: the registration (`docs/journal/2026-11-29-input-window-rss-trim/`) and the gates-1-2 notebook, since #1660 closes unmerged. Readback: `docs/notebook/2026-11-29-input-window-rss-trim-i9-readback.md`.
- #1660 closed unmerged. Its branch and `ready/bench-input-window-rss-trim` stay (registration §5). The queue entry is left for the ready-tag hygiene pass, because it is evidenced and so not runnable supply.
**What's next:** the rescue taker starts from `origin/build/input-window-rss-trim-v2` (523525ab). The first step is `strace -k -e munmap` on `pattern` 4T, to find which drop sites miss the `free_syms`/`free_out` pools. #1594 (`syms` across `Item::End`) is the same lever for fixed-threshold allocators: compose with it or rebase onto it.
**Caveats:** the mechanism comes from a noisy 4-vCPU VM. Its syscall counts and context switches are clear, but its wall times cannot separate the arms. That the i9's +9% is all churn is likely, not shown. No new i9 time was spent.
**Incidents:** none
**Utility:** 3 | a binding verdict on a returned P1 bundle, plus the located cause, which turns a STOP into a concrete rescue that removes allocation churn the decoder had hidden.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** the munmap sizes naming the three buffers outright. **Friction:** `take-review` needs a repo-local git identity, which a fresh checkout lacks.
