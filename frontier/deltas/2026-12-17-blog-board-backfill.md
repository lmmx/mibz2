claim: none
by: claude-code
outcome: done
evidence: frontier/ledger.tsv (17 rows, #2802-#3612); frontier/blog/in-memory-reader-one-block-at-a-time.toml, returning-the-whole-output.toml, output-tail-as-scratch.toml, open-kernel-at-low-thread-counts.toml, cooperative-lifecycle-live-demonstration.toml; bench/release-in-memory/*/cells.json; src/parallel.rs, src/placed/contiguous{,/budget}.rs

**What was asked:** owner direction, 17 December: bring the blog board up to date in one PR (ledger backfill from 0.5.24, coverage for every default change, cards a-c, resolve the open card, rank), board only.
**What I found:**
- `ledger.py --missing` needs full history; a shallow clone refuses. From `py-0.5.24` (the tag 0.5.24 actually carries) 17 software PRs had no row: the seven named plus #3366, #3253, #3252 and seven research-only feature-gated PRs. All now have rows with measured figures and machines; #3612 is recorded as merged but unreleased until 0.5.33.
- The in-memory reader journal's figures match the release cells exactly (0.5.32 x4 lent 6.609/6.571/6.577 GB/s at 12/16/20 threads against 5.601/5.603/5.587; x1 peak 5.651). Its "+18%" is a throughput ratio; the cells record -18.0% time. Missed by the journal: x1 at ten pinned threads is 1.3% slower (interval 0.7-1.9%).
- The pinned ten-thread cell cannot engage the pool: `pool_workers` also requires the whole machine (every CPU in the affinity), not only one CPU per core.
- The direct whole-output route caps its destination at 1 GiB and at 24x the compressed size, and falls back whole on refusal.
- A development run on released 0.5.31 code peaked at 107.5 MiB for the lent in-memory reader against 922 MiB for the whole-output call (x4, 10 unpinned threads, i9).
**What changed:** coverage, one line each:
- #3364 card a, rank 1, first to write: released, new public API, all evidence in hand.
- #3294, #3366, #3528, #3577, plus Python #3394, #3405: card b, rank 2. Same finding: producing fresh output dominates once decoding is fast. Write after 0.5.33; #3612 joins it once published.
- #3253: new card `output-tail-as-scratch`, rank 3. A distinct, transferable default-path mechanism.
- #3047, #3468, #3312/#3334/#3337: card c, rank 4, a dated update to the Open Returns post, which already explains why Open holds less. Candidate c split: its Python half moved to b. The four-thread retune appears only inside it.
- Open card `cooperative-lifecycle-live-demonstration`: folded, rank 5, as a dated update to the 3 December post. Standalone, it would be process narration plus a diagnostic negative result.
- No post: #3399 (2-5% gains from a representation change; release notes suffice); #3252 (packaging); #2663 (an output-queue speed-up already in the 0.5.24 notes, no standalone finding); #2703/#2709 and #2341/#2394 (cancelled pairs); the seven research-only rows (notebook material; #2835 and #3237 are ancestors of cards b and d).
- Out of window, not reopened: #1343, #1594, #1783.
**What's next:** take card a to outline. Card b waits for 0.5.33; card c is a small update anyone can take.
**Caveats:** cards a and b claim i9-only paths. Neither is measured off the i9.
**Incidents:** none
