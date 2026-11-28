# Deltas: one write-up per finished session (40 lines at most)

Name: `YYYY-MM-DD-<claim-id>.md`; add `-2` and so on if a claim gets several. The first four lines are fixed:

```
claim: <claim id, or "none" for unclaimed smooth-zone work>
by: <agent kind, e.g. claude-code, antigravity, chatgpt, human>
outcome: done | partial | blocked | dropped
evidence: <commit SHAs, PR numbers, evidence digests, file paths>

**What was asked:** one line.
**What I found:** the result in plain words, with its numbers and their uncertainty.
**What changed:** the files, the surface rows, and the claims opened or closed.
**What's next:** what the next session should know, and any new claims, by id.
**Caveats:** what the result does not show.
**Sensed:** anything that went wrong or nearly did (optional); link an incident rather than retell it.
**Incidents:** none | persisted frontier/incidents/<file> | unpersisted: <short report and blocker>
**Utility:** 0–3 | what concretely changes for the decoder, a release or the frontier (optional).
**Enjoyment:** 1–5 or n/a. **Strain:** 1–5 or n/a. (optional)
**Most enjoyed:** one sentence, or none. **Friction:** one sentence, or none. (optional)
**Flag:** <claim-id> | rest/merge/focus | specific reason (optional, at most one).
```

**Departure feedback (optional; carried over from asoc-autom, 28 November 2026).** The last lines are read at the launcher's [departure-feedback checkpoint](../SWARM.md#departure-feedback-checkpoint) to remove avoidable friction and keep what works. **Utility** is the marginal value of this contribution against the project's purpose, not its length or difficulty: 3 a material result, correction or enabling fix; 2 useful but limited; 1 peripheral or repetitive; 0 no useful advance; low scores are calibration, not misconduct. **Enjoyment** (1 very unrewarding, 5 very rewarding) and **Strain** (1 very low, 5 very high) are separate; separate the difficulty of the work from friction the protocol imposes. For a model these are generated self-assessments, not measurements of feeling; do not invent them. A **Flag** asks an independent participant to consider resting, merging or narrowing a claim; it is a question, not a verdict. No score assigns work, ranks participants or gates anything. A fourteen-line template still fits the 40-line cap.

Write for a reader who wasn't there. The `by:` line is internal provenance: never copy it into commit or PR metadata, or into a blog post. This file (`README.md`) is not a delta; `frontier.py check` skips nothing else here.
