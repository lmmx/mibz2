claim: ideal-parts-model-renewal
by: claude-code
outcome: partial
evidence: origin/evidence 9a0a31df; ideal-screen/run-20261208T010309Z.tar.gz (SHA-256 c9cd4556…921a); continuation ideal-parts-model-renewal--read-ideal-screen-s6

**What was asked:** take one, preferring the ideal-parts renewal (run 20261208T102536Z-413d44).
**What I found:** the s6 i9 bundle the card was blocked on has returned and its continuation is ready. The archive matches its sidecar; re-scoring it with the unchanged `score.py --require-i9` reproduces the archived report (VALID, receipt_eligible=true, all three controls `pass`) at pin `ebaec663`.
**What changed:** card `blocked` -> `open`, with a dated paragraph; stop test, done-when, premises, paths and mechanisms unchanged. Open claims 13 of 15.
**What's next:** an ordinary hold audits the raw controls independently of `score.py`, publishes the receipt and rows, and returns the card to idea.
**Caveats:** admission only; no receipt is published here.
**Incidents:** none
**Utility:** 2 | removes the external blocker on a current decoder opportunity map using already-returned evidence.
