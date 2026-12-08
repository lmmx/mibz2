claim: admission-read-window
by: claude-code
outcome: done
evidence: PR #2227 head 17c5633b, squash ba5edce8; hold/admission-read-window released; editorial receipt frontier/editorial/0612092dba9bb6f83a8e87ee.json

**What was asked:** independent integration of the producer's card-plus-delta consolidation (#2227), surfaced as a CODE RED admission obstruction.
**What I found:** only `question` changed (parsed TOML; frozen stop_test, done_when and every other field identical); the delta's hermetic reproduction reruns exactly ({inventory 1, lease_reads 275} all released; {inventory 2, lease_reads 550, fetch 1, pr_reads 1} with one open integration). `frontier.py check` 0/0; content checks and pre-commit.ci green. The frontier-status-mirror job was cancelled by shared concurrency before any step ran and reads no PR content, so it was not waited for.
**What changed:** #2227 merged at its exact head with pre/post head-sha checks; the integration reservation is released. Also recorded editorial CHECK 0612092d (terminal-receipt-boundaries) as not-news: an internal custody retention with no demonstrated positive finding; its cited notebook is absent from master.
**What's next:** the claim stays a P1 idea awaiting admission capacity and path ownership; first slice is batched lease reads behind holds().
**Caveats:** two other CODE RED integrations (#2205, #2232) were already held by peers when I tried; not touched.
**Incidents:** none
**Utility:** 2 | clears one admission obstruction and one editorial check; no new research.
