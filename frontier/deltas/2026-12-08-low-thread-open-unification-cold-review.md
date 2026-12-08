claim: low-thread-open-unification
by: claude-code
outcome: done
evidence: PR #2274 closed unmerged at 1e23cf87c49b2fbbca7cfd689a3504a6dc16e78b (branch build/low-thread-open-two-three kept); CI run 46912113883 job 143570259321 (bench, success, base 4506ffb5); continuation low-thread-open-unification--cold-review-worker-only done; master b00efa0a

**What was asked:** the claim's declared next step (continuation `cold-review-worker-only`): is a materially distinct controlled diagnostic of the 2/3-worker-only OpenCells candidate justified? Taken as a consolidation of this open claim, which had two utility-1 reports.
**What I found:** it already exists. The draft's own paired CI `bench` job finished green after the handoff and was never read. Every row shows steal 0.0%, with 10 paired rounds per cell at 1, 2 and 4 threads on all seven corpora. I re-scored it from the raw rows (geometric-mean ratio, ±2 SE). Wikidata at 2 threads: wall 0.894 [0.877, 0.911], CPU 0.891 [0.880, 0.903], median peak RSS 0.561. The report's 2-thread amplification is -11.5% (-13.0%, -10.0%). The routes left unchanged stay flat: Wikidata/1 1.007, Wikidata/4 0.990. No secondary 2-thread point is above 1.05: runs/2 1.037 [0.975, 1.103], onebyte/2 1.037 [0.967, 1.111], text/2 1.010, records/2 0.982, random/2 0.995, pattern/2 1.009. The local run's secondary failures came from a host with steal at a median of 7.7%, where unchanged sequential routes moved by ±60%. They do not reproduce on a quiet runner.
**What changed:** retained and narrowed in the question (stop test untouched). Draft #2274 is closed unmerged so the claim can be acquired again; its head stays on its branch. The card now records the CI re-score and the next step: a fresh C6 registration for the worker-only candidate on the i9 at k = 2, 3 under the 30 November proposed bars, with independent review, and then the queue. The continuation is closed with this disposition. No local variant or budget was spent.
**What's next:** the ordinary `claim` is refused until `pooled-division-equal-cores-i9` releases its hold, because the two share `src/lib.rs`. After that, write the registration (three threads were not measured in CI; the CI box has two cores). After an i9 PASS, reopen #2274 or open a fresh ready PR from the branch under the claim's own hold.
**Caveats:** the CI runner is a 2-core VM, not the i9. My re-score uses a normal approximation over 10 pairs, not the project's bootstrap. 3T and the i9's memory system are untested.
**Incidents:** none
**Utility:** 3 | turns a stalled claim with a misleading local failure into a justified target-machine test of an 11% wall and 44% RSS cut at 2 workers on the primary corpus.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** finding that the verdict the handoff asked for was already sitting in an unread green CI job.
**Addresses:** 2026-11-29-low-thread-open-unification-retain.md
**Retain obligations:** 97ba6ab5538a | a quiet-runner controlled diagnostic now justifies a target-machine registration; the next step is concrete and waits only on a path release.
