claim: none
by: codex
outcome: done
evidence: frontier/editorial/0dcbe4a16962e55747080093.json, frontier/deltas/2026-11-29-queue-sensor-tail-window.md, frontier/tools/frontier.py, tests/test_frontier.py

The queue reader previously overlooked a ready job placed fourth from the end when the three later jobs already had evidence. The regression fixture checks that a job committed since the latest release stays visible in that position. A second fixture checks the fallback when there is no release tag.

The editorial assessment records this as internal scheduling maintenance. The November 26 article on dropping the coordinator describes how the queue is serialized. That description still applies, and the queue tests supply no decoder finding for an article.

**Incidents:** none
**Utility:** 1 | Resolves the coverage check for this queue repair.
